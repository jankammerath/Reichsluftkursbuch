package schedule

import (
	"fmt"
	"math"
	"sync"
)

const MAX_CONNECTING_MINUTES = 1440
const MIN_CONNECTING_MINUTES = 10

type FlightSchedule struct {
	airports []Airport
	flights  []Flight
	routes   map[string][]string
}

func NewFlightSchedule() (*FlightSchedule, error) {
	airports, err := LoadAirports("data/airports.json", "data/timezones.tsv")
	if err != nil {
		return nil, err
	}
	flights, err := LoadFlights(airports)
	if err != nil {
		return nil, err
	}
	result := &FlightSchedule{
		airports: airports,
		flights:  flights,
		routes:   make(map[string][]string),
	}

	result.CalculateRoutes()

	return result, nil
}

func (fs *FlightSchedule) GetRouteCount() int64 {
	var count int64
	for _, destinations := range fs.routes {
		count += int64(len(destinations))
	}
	return count
}

func (fs *FlightSchedule) GetEarliestDepartureTime() int64 {
	if len(fs.flights) == 0 {
		return 0
	}
	earliest := fs.flights[0].departureTime
	for _, f := range fs.flights {
		if f.departureTime < earliest {
			earliest = f.departureTime
		}
	}
	return earliest
}

func (fs *FlightSchedule) GetLatestDepartureTime() int64 {
	if len(fs.flights) == 0 {
		return 0
	}
	latest := fs.flights[0].departureTime
	for _, f := range fs.flights {
		if f.departureTime > latest {
			latest = f.departureTime
		}
	}
	return latest
}

func (fs *FlightSchedule) CalculateRoutes() {
	type targetPair struct {
		o Airport
		d Airport
	}

	jobs := make(chan targetPair, len(fs.airports)*len(fs.airports))

	for _, o := range fs.airports {
		for _, d := range fs.airports {
			if o.Icao != d.Icao {
				jobs <- targetPair{o: o, d: d}
			}
		}
	}
	close(jobs)

	earliest := fs.GetEarliestDepartureTime()
	latest := fs.GetLatestDepartureTime()

	var wg sync.WaitGroup
	var mu sync.Mutex

	for i := 0; i < 16; i++ {
		wg.Add(1)
		go func() {
			defer wg.Done()
			for pair := range jobs {
				o, d := pair.o, pair.d
				fmt.Println("Searching route ", o.Icao, "-", d.Icao, "...")

				if !fs.hasAirportFlights(o.Icao) || !fs.hasAirportFlights(d.Icao) {
					continue
				}

				// iterate from earliest to latest departure time and find the first valid connection
				for t := earliest; t <= latest; t += 86400 {
					if _, err := fs.GetConnection(o.Icao, d.Icao, t); err == nil {
						mu.Lock()
						fs.routes[o.Icao] = append(fs.routes[o.Icao], d.Icao)
						mu.Unlock()

						fmt.Println("Found route:", o.Icao, "-", d.Icao)
						break
					}
				}
			}
		}()
	}

	wg.Wait()
}

func (fs *FlightSchedule) hasAirportFlights(icao string) bool {
	for _, f := range fs.flights {
		if (f.origin != nil && f.origin.Icao == icao) || (f.destination != nil && f.destination.Icao == icao) {
			return true
		}
	}
	return false
}

// GetConnection finds the fastest flight path from originIcao to destinationIcao
// departing at or after the given departureTime.
func (fs *FlightSchedule) GetConnection(originIcao string, destinationIcao string, departureTime int64) ([]Flight, error) {
	if originIcao == destinationIcao {
		return nil, fmt.Errorf("origin and destination cannot be the same")
	}

	if !fs.hasAirportFlights(originIcao) || !fs.hasAirportFlights(destinationIcao) {
		return nil, fmt.Errorf("no flights found for origin or destination")
	}

	// Build an adjacency list to quickly look up departing flights by origin ICAO.
	// (In a production system, this index should be built once in NewFlightSchedule).
	flightsFrom := make(map[string][]Flight)
	for _, f := range fs.flights {
		if f.origin != nil && f.destination != nil {
			flightsFrom[f.origin.Icao] = append(flightsFrom[f.origin.Icao], f)
		}
	}

	// State represents a node in our BFS queue
	type State struct {
		airport string
		time    int64
		path    []Flight
	}

	queue := []State{
		{airport: originIcao, time: departureTime, path: make([]Flight, 0)},
	}

	var bestPath []Flight
	bestFinalArrival := int64(math.MaxInt64)

	// Limit connections to avoid combinatorial explosion (4 legs = up to 3 layovers)
	maxLegs := 4

	for len(queue) > 0 {
		curr := queue[0]
		queue = queue[1:]

		// If we've reached the destination, check if this path arrives earlier than our best known path
		if curr.airport == destinationIcao {
			if curr.time < bestFinalArrival {
				bestFinalArrival = curr.time
				bestPath = curr.path
			}
			continue
		}

		// Stop expanding this path if it exceeds our leg limit
		if len(curr.path) >= maxLegs {
			continue
		}

		// Evaluate all outgoing flights from the current airport
		for _, f := range flightsFrom[curr.airport] {
			// Optimization: Skip paths that already arrive later than our successful best path
			if f.arrivalTime >= bestFinalArrival {
				continue
			}

			isValid := false
			if len(curr.path) == 0 {
				// First flight: just needs to depart at or after our initial requested departure time
				if f.departureTime >= curr.time {
					isValid = true
				}
			} else {
				// Connecting flight: must fall within our MIN and MAX layover constraints.
				// Assuming standard Unix timestamps (seconds), so we multiply minutes by 60.
				minWaitSecs := int64(MIN_CONNECTING_MINUTES * 60)
				maxWaitSecs := int64(MAX_CONNECTING_MINUTES * 60)

				waitTime := f.departureTime - curr.time

				if waitTime >= minWaitSecs && waitTime <= maxWaitSecs {
					isValid = true
				}
			}

			if isValid {
				// Create a new path slice to prevent mutating the shared underlying array
				newPath := make([]Flight, len(curr.path), len(curr.path)+1)
				copy(newPath, curr.path)
				newPath = append(newPath, f)

				queue = append(queue, State{
					airport: f.destination.Icao,
					time:    f.arrivalTime,
					path:    newPath,
				})
			}
		}
	}

	if bestPath != nil {
		return bestPath, nil
	}

	return nil, fmt.Errorf("no connection found from %s to %s", originIcao, destinationIcao)
}

func (fs *FlightSchedule) GetFlightCount() int64 {
	return int64(len(fs.flights))
}
