package schedule

import (
	"fmt"
	"io/fs"
	"math"
	"os"
	"sort"
	"strings"
	"time"
)

const MAX_CONNECTING_MINUTES = 1440
const MIN_CONNECTING_MINUTES = 10

type FlightSchedule struct {
	airports    []Airport
	airportMap  map[string]*Airport
	flights     []Flight
	routes      map[string][]string
	flightsFrom map[string][]*Flight
	flightsTo   map[string][]*Flight
	prices      []FareRule
	priceIndex  map[string][]FareRule
	activeAir   map[string]bool
}

type Layover struct {
	Airport         *Airport
	DurationMinutes int
}

type Itinerary struct {
	Flights              []*Flight
	Layovers             []Layover
	TotalDurationMinutes int
	TotalDistanceKm      float64
	Stops                int
	Fare                 FareQuote
	NextDayArrival       bool
}

type SearchRequest struct {
	OriginIcao string
	DestIcao   string
	Date       time.Time
	MaxStops   int
	SortBy     string // "arrival", "duration", "price", "stops"
}

type ScheduleStats struct {
	AirportCount       int
	ActiveAirportCount int
	FlightCount        int64
	RouteCount         int64
	PriceRuleCount     int
	EarliestDate       string
	LatestDate         string
}

func NewFlightSchedule() (*FlightSchedule, error) {
	return NewFlightScheduleFromFS(os.DirFS("."))
}

func NewFlightScheduleFromFS(fsys fs.FS) (*FlightSchedule, error) {
	airports, err := LoadAirportsFromFS(fsys, "data/airports.json", "data/timezones.tsv")
	if err != nil {
		return nil, err
	}
	flights, err := LoadFlightsFromFS(fsys, airports)
	if err != nil {
		return nil, err
	}
	prices, err := LoadPricesFromFS(fsys)
	if err != nil {
		return nil, err
	}

	result := &FlightSchedule{
		airports:    airports,
		airportMap:  make(map[string]*Airport, len(airports)),
		flights:     flights,
		routes:      make(map[string][]string),
		flightsFrom: make(map[string][]*Flight),
		flightsTo:   make(map[string][]*Flight),
		prices:      prices,
		priceIndex:  make(map[string][]FareRule),
		activeAir:   make(map[string]bool),
	}

	for i := range result.airports {
		a := &result.airports[i]
		result.airportMap[a.Icao] = a
	}

	for i := range result.flights {
		f := &result.flights[i]
		if f.origin != nil && f.destination != nil {
			result.flightsFrom[f.origin.Icao] = append(result.flightsFrom[f.origin.Icao], f)
			result.flightsTo[f.destination.Icao] = append(result.flightsTo[f.destination.Icao], f)
			result.activeAir[f.origin.Icao] = true
			result.activeAir[f.destination.Icao] = true
		}
	}

	for icao := range result.flightsFrom {
		list := result.flightsFrom[icao]
		sort.Slice(list, func(i, j int) bool {
			return list[i].departureTime < list[j].departureTime
		})
	}
	for icao := range result.flightsTo {
		list := result.flightsTo[icao]
		sort.Slice(list, func(i, j int) bool {
			return list[i].arrivalTime < list[j].arrivalTime
		})
	}

	for _, r := range prices {
		key := pairKey(r.OriginIcao, r.DestIcao)
		result.priceIndex[key] = append(result.priceIndex[key], r)
	}

	result.CalculateRoutes()

	return result, nil
}

func (fs *FlightSchedule) GetAirports() []Airport {
	return fs.airports
}

func (fs *FlightSchedule) GetActiveAirports() []Airport {
	res := make([]Airport, 0, len(fs.activeAir))
	for _, a := range fs.airports {
		if fs.activeAir[a.Icao] {
			res = append(res, a)
		}
	}
	return res
}

func (fs *FlightSchedule) GetAirport(icao string) *Airport {
	return fs.airportMap[strings.ToUpper(strings.TrimSpace(icao))]
}

func (fs *FlightSchedule) GetStats() ScheduleStats {
	earliest := fs.GetEarliestDepartureTime()
	latest := fs.GetLatestDepartureTime()
	return ScheduleStats{
		AirportCount:       len(fs.airports),
		ActiveAirportCount: len(fs.activeAir),
		FlightCount:        fs.GetFlightCount(),
		RouteCount:         fs.GetRouteCount(),
		PriceRuleCount:     len(fs.prices),
		EarliestDate:       time.Unix(earliest, 0).UTC().Format("2006-01-02"),
		LatestDate:         time.Unix(latest, 0).UTC().Format("2006-01-02"),
	}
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
	for _, o := range fs.airports {
		fs.routes[o.Icao] = make([]string, 0)
		if !fs.activeAir[o.Icao] {
			continue
		}
		for _, d := range fs.airports {
			if o.Icao != d.Icao && fs.activeAir[d.Icao] {
				fs.routes[o.Icao] = append(fs.routes[o.Icao], d.Icao)
			}
		}
	}
}

func (fs *FlightSchedule) hasAirportFlights(icao string) bool {
	return fs.activeAir[icao]
}

// flightsInWindow returns flights departing from icao with departureTime in [minTime, maxTime] using binary search.
func (fs *FlightSchedule) flightsInWindow(icao string, minTime, maxTime int64) []*Flight {
	list := fs.flightsFrom[icao]
	if len(list) == 0 {
		return nil
	}
	start := sort.Search(len(list), func(i int) bool {
		return list[i].departureTime >= minTime
	})
	if start >= len(list) {
		return nil
	}
	end := start
	for end < len(list) && list[end].departureTime <= maxTime {
		end++
	}
	return list[start:end]
}

// GetConnection finds the fastest flight path from originIcao to destinationIcao
// departing at or after the given departureTime.
func (fs *FlightSchedule) GetConnection(originIcao string, destinationIcao string, departureTime int64) ([]*Flight, error) {
	if originIcao == destinationIcao {
		return nil, fmt.Errorf("origin and destination cannot be the same")
	}

	if !fs.hasAirportFlights(originIcao) || !fs.hasAirportFlights(destinationIcao) {
		return nil, fmt.Errorf("no flights found for origin or destination")
	}

	type State struct {
		airport string
		time    int64
		path    []*Flight
	}

	queue := []State{
		{airport: originIcao, time: departureTime, path: make([]*Flight, 0)},
	}

	var bestPath []*Flight
	bestFinalArrival := int64(math.MaxInt64)
	maxLegs := 4
	minWaitSecs := int64(MIN_CONNECTING_MINUTES * 60)
	maxWaitSecs := int64(MAX_CONNECTING_MINUTES * 60)
	// Search window of 7 days for first leg
	firstLegMax := departureTime + 7*86400

	for len(queue) > 0 {
		curr := queue[0]
		queue = queue[1:]

		if curr.airport == destinationIcao {
			if curr.time < bestFinalArrival {
				bestFinalArrival = curr.time
				bestPath = curr.path
			}
			continue
		}

		if len(curr.path) >= maxLegs {
			continue
		}

		var candidates []*Flight
		if len(curr.path) == 0 {
			upper := firstLegMax
			if bestFinalArrival < upper {
				upper = bestFinalArrival
			}
			candidates = fs.flightsInWindow(curr.airport, curr.time, upper)
		} else {
			upper := curr.time + maxWaitSecs
			if bestFinalArrival < upper {
				upper = bestFinalArrival
			}
			candidates = fs.flightsInWindow(curr.airport, curr.time+minWaitSecs, upper)
		}

		for _, f := range candidates {
			if f.arrivalTime >= bestFinalArrival {
				continue
			}

			// Avoid cycles
			visited := false
			if f.destination.Icao == originIcao {
				visited = true
			} else {
				for _, prev := range curr.path {
					if prev.destination.Icao == f.destination.Icao {
						visited = true
						break
					}
				}
			}
			if visited {
				continue
			}

			newPath := make([]*Flight, len(curr.path), len(curr.path)+1)
			copy(newPath, curr.path)
			newPath = append(newPath, f)

			queue = append(queue, State{
				airport: f.destination.Icao,
				time:    f.arrivalTime,
				path:    newPath,
			})
		}
	}

	if bestPath != nil {
		return bestPath, nil
	}

	return nil, fmt.Errorf("no connection found from %s to %s", originIcao, destinationIcao)
}

// SearchConnections finds ranked flight itineraries departing on req.Date (origin local date).
func (fs *FlightSchedule) SearchConnections(req SearchRequest) ([]Itinerary, error) {
	origin := fs.GetAirport(req.OriginIcao)
	dest := fs.GetAirport(req.DestIcao)
	if origin == nil || dest == nil {
		return nil, fmt.Errorf("unknown origin or destination airport")
	}
	if origin.Icao == dest.Icao {
		return nil, fmt.Errorf("origin and destination must be different")
	}
	if !fs.activeAir[origin.Icao] || !fs.activeAir[dest.Icao] {
		return nil, fmt.Errorf("no scheduled flights for selected airport")
	}

	maxStops := req.MaxStops
	if maxStops < 0 {
		maxStops = 0
	}
	if maxStops > 3 {
		maxStops = 3
	}
	maxLegs := maxStops + 1

	// Origin local day boundaries in UTC
	dayStartLocal := time.Date(req.Date.Year(), req.Date.Month(), req.Date.Day(), 0, 0, 0, 0, time.UTC).Unix()
	originOff := origin.GetUtcOffset(dayStartLocal + 43200)
	dayStartUTC := dayStartLocal - originOff
	dayEndUTC := dayStartUTC + 86399

	// For same-day practical connections, cap layover at 10 hours (600 min), or 24h for multi-day routes (like Berlin->Athens)
	minWaitSecs := int64(MIN_CONNECTING_MINUTES * 60)
	maxWaitSecs := int64(MAX_CONNECTING_MINUTES * 60)
	maxTotalTripSecs := int64(36 * 3600)

	type State struct {
		airport   string
		time      int64
		firstDep  int64
		path      []*Flight
		visited   uint64 // bitmask or fallback check
	}

	var foundPaths [][]*Flight
	// Track best arrival per (firstFlightPointer, airport, legCount) to prune suboptimal intermediate states
	bestAtNode := make(map[string]int64)

	firstLegs := fs.flightsInWindow(origin.Icao, dayStartUTC, dayEndUTC)
	queue := make([]State, 0, len(firstLegs)*4)

	for _, f := range firstLegs {
		if f.destination.Icao == dest.Icao {
			foundPaths = append(foundPaths, []*Flight{f})
			continue
		}
		if maxLegs > 1 {
			queue = append(queue, State{
				airport:  f.destination.Icao,
				time:     f.arrivalTime,
				firstDep: f.departureTime,
				path:     []*Flight{f},
			})
		}
	}

	const maxExpanded = 12000
	expanded := 0

	for len(queue) > 0 && expanded < maxExpanded {
		curr := queue[0]
		queue = queue[1:]
		expanded++

		if len(curr.path) >= maxLegs {
			continue
		}

		// Prune if another path from the same first flight already reached this airport earlier with <= legs
		nodeKey := fmt.Sprintf("%p|%s|%d", curr.path[0], curr.airport, len(curr.path))
		if prevArr, ok := bestAtNode[nodeKey]; ok && curr.time > prevArr {
			continue
		}
		bestAtNode[nodeKey] = curr.time

		upper := curr.time + maxWaitSecs
		if curr.firstDep+maxTotalTripSecs < upper {
			upper = curr.firstDep + maxTotalTripSecs
		}
		candidates := fs.flightsInWindow(curr.airport, curr.time+minWaitSecs, upper)

		// Track already-seen next destinations per flight number/arrival to avoid blowup
		for _, f := range candidates {
			if f.arrivalTime-curr.firstDep > maxTotalTripSecs {
				continue
			}

			// Avoid cycles
			cycle := f.destination.Icao == origin.Icao
			if !cycle {
				for _, prev := range curr.path {
					if prev.destination.Icao == f.destination.Icao {
						cycle = true
						break
					}
				}
			}
			if cycle {
				continue
			}

			newPath := make([]*Flight, len(curr.path), len(curr.path)+1)
			copy(newPath, curr.path)
			newPath = append(newPath, f)

			if f.destination.Icao == dest.Icao {
				foundPaths = append(foundPaths, newPath)
				continue
			}

			if len(newPath) < maxLegs {
				queue = append(queue, State{
					airport:  f.destination.Icao,
					time:     f.arrivalTime,
					firstDep: curr.firstDep,
					path:     newPath,
				})
			}
		}
	}

	// Build itineraries
	rawItins := make([]Itinerary, 0, len(foundPaths))
	for _, p := range foundPaths {
		rawItins = append(rawItins, fs.buildItinerary(p))
	}

	// Deduplicate: for the exact same (departureTime, arrivalTime) keep the one with fewest stops (then lowest fare)
	sort.Slice(rawItins, func(i, j int) bool {
		a, b := rawItins[i], rawItins[j]
		if a.Flights[0].departureTime != b.Flights[0].departureTime {
			return a.Flights[0].departureTime < b.Flights[0].departureTime
		}
		if a.Flights[len(a.Flights)-1].arrivalTime != b.Flights[len(b.Flights)-1].arrivalTime {
			return a.Flights[len(a.Flights)-1].arrivalTime < b.Flights[len(b.Flights)-1].arrivalTime
		}
		if a.Stops != b.Stops {
			return a.Stops < b.Stops
		}
		return a.Fare.TotalPrice < b.Fare.TotalPrice
	})

	// Prune strictly dominated itineraries:
	// Keep an itinerary unless another departs >= and arrives <= with <= stops and <= price (or same dep/arr with fewer stops).
	filtered := make([]Itinerary, 0, len(rawItins))
	for _, cand := range rawItins {
		cDep := cand.Flights[0].departureTime
		cArr := cand.Flights[len(cand.Flights)-1].arrivalTime
		dominated := false
		for _, kept := range filtered {
			kDep := kept.Flights[0].departureTime
			kArr := kept.Flights[len(kept.Flights)-1].arrivalTime
			if kDep == cDep && kArr == cArr {
				dominated = true
				break
			}
			// If kept departs later or same AND arrives earlier or same AND has <= stops, cand is strictly worse
			if kDep >= cDep && kArr <= cArr && kept.Stops <= cand.Stops {
				dominated = true
				break
			}
		}
		if !dominated {
			filtered = append(filtered, cand)
		}
	}

	// Sort according to user preference
	switch req.SortBy {
	case "duration":
		sort.Slice(filtered, func(i, j int) bool {
			if filtered[i].TotalDurationMinutes != filtered[j].TotalDurationMinutes {
				return filtered[i].TotalDurationMinutes < filtered[j].TotalDurationMinutes
			}
			return filtered[i].Flights[0].departureTime < filtered[j].Flights[0].departureTime
		})
	case "price":
		sort.Slice(filtered, func(i, j int) bool {
			ai, aj := filtered[i].Fare, filtered[j].Fare
			if ai.Complete != aj.Complete {
				return ai.Complete
			}
			if ai.TotalPrice != aj.TotalPrice {
				return ai.TotalPrice < aj.TotalPrice
			}
			return filtered[i].TotalDurationMinutes < filtered[j].TotalDurationMinutes
		})
	case "stops":
		sort.Slice(filtered, func(i, j int) bool {
			if filtered[i].Stops != filtered[j].Stops {
				return filtered[i].Stops < filtered[j].Stops
			}
			return filtered[i].TotalDurationMinutes < filtered[j].TotalDurationMinutes
		})
	default: // "arrival"
		sort.Slice(filtered, func(i, j int) bool {
			aArr := filtered[i].Flights[len(filtered[i].Flights)-1].arrivalTime
			bArr := filtered[j].Flights[len(filtered[j].Flights)-1].arrivalTime
			if aArr != bArr {
				return aArr < bArr
			}
			return filtered[i].TotalDurationMinutes < filtered[j].TotalDurationMinutes
		})
	}

	if len(filtered) > 25 {
		filtered = filtered[:25]
	}

	return filtered, nil
}

func (fs *FlightSchedule) buildItinerary(legs []*Flight) Itinerary {
	first := legs[0]
	last := legs[len(legs)-1]
	layovers := make([]Layover, 0, len(legs)-1)
	totalDist := 0.0
	for i, f := range legs {
		totalDist += f.DistanceKm()
		if i > 0 {
			prev := legs[i-1]
			layovers = append(layovers, Layover{
				Airport:         f.origin,
				DurationMinutes: int((f.departureTime - prev.arrivalTime) / 60),
			})
		}
	}
	depLocal := first.DepartureLocalTime()
	arrLocal := last.ArrivalLocalTime()
	nextDay := arrLocal.Format("2006-01-02") != depLocal.Format("2006-01-02")

	return Itinerary{
		Flights:              legs,
		Layovers:             layovers,
		TotalDurationMinutes: int((last.arrivalTime - first.departureTime) / 60),
		TotalDistanceKm:      math.Round(totalDist),
		Stops:                len(legs) - 1,
		Fare:                 fs.PriceItinerary(legs),
		NextDayArrival:       nextDay,
	}
}

func (fs *FlightSchedule) GetDeparturesOnDate(icao string, date time.Time) []*Flight {
	airport := fs.GetAirport(icao)
	if airport == nil {
		return nil
	}
	dayStartLocal := time.Date(date.Year(), date.Month(), date.Day(), 0, 0, 0, 0, time.UTC).Unix()
	off := airport.GetUtcOffset(dayStartLocal + 43200)
	return fs.flightsInWindow(airport.Icao, dayStartLocal-off, dayStartLocal-off+86399)
}

func (fs *FlightSchedule) GetArrivalsOnDate(icao string, date time.Time) []*Flight {
	airport := fs.GetAirport(icao)
	if airport == nil {
		return nil
	}
	list := fs.flightsTo[airport.Icao]
	if len(list) == 0 {
		return nil
	}
	dayStartLocal := time.Date(date.Year(), date.Month(), date.Day(), 0, 0, 0, 0, time.UTC).Unix()
	off := airport.GetUtcOffset(dayStartLocal + 43200)
	minUTC := dayStartLocal - off
	maxUTC := minUTC + 86399

	start := sort.Search(len(list), func(i int) bool {
		return list[i].arrivalTime >= minUTC
	})
	if start >= len(list) {
		return nil
	}
	end := start
	for end < len(list) && list[end].arrivalTime <= maxUTC {
		end++
	}
	return list[start:end]
}

func (fs *FlightSchedule) GetFlightCount() int64 {
	return int64(len(fs.flights))
}
