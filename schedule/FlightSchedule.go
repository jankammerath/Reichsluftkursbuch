package schedule

import (
	"strings"
)

const MAX_CONNECTING_MINUTES = 1440
const MIN_CONNECTING_MINUTES = 10

type FlightSchedule struct {
	airports []Airport
	flights  []Flight
	routes   map[string]string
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
		routes:   make(map[string]string),
	}

	// calculate all possible routes and store them in the routes map
	result.CalculateRoutes()

	return result, nil
}

func (fs *FlightSchedule) GetRouteCount() int {
	return len(fs.routes)
}

func (fs *FlightSchedule) CalculateRoutes() {
	flightsFrom := make(map[string][]Flight)
	for _, f := range fs.flights {
		flightsFrom[f.origin.Icao] = append(flightsFrom[f.origin.Icao], f)
	}

	type RouteState struct {
		currentFlight Flight
		path          string
		originIcao    string
	}

	for _, startFlight := range fs.flights {
		routeKey := startFlight.origin.Icao + "-" + startFlight.destination.Icao
		// Store direct flights
		if _, exists := fs.routes[routeKey]; !exists {
			fs.routes[routeKey] = startFlight.carrierCode + startFlight.flightNumber
		}

		q := []RouteState{{
			currentFlight: startFlight,
			path:          startFlight.carrierCode + startFlight.flightNumber,
			originIcao:    startFlight.origin.Icao,
		}}

		for len(q) > 0 {
			state := q[0]
			q = q[1:]

			// Cap search depth to a reasonable limit, e.g., 8 legs, to prevent state explosion
			if strings.Count(state.path, "->") >= 8 {
				continue
			}

			nextFlights := flightsFrom[state.currentFlight.destination.Icao]
			for _, nextFlight := range nextFlights {
				connTime := (nextFlight.departureTime - state.currentFlight.arrivalTime) / 60

				if connTime >= MIN_CONNECTING_MINUTES && connTime <= MAX_CONNECTING_MINUTES {
					newPath := state.path + " -> " + nextFlight.carrierCode + nextFlight.flightNumber
					newKey := state.originIcao + "-" + nextFlight.destination.Icao

					// Store first valid route found for a destination
					if _, exists := fs.routes[newKey]; !exists {
						fs.routes[newKey] = newPath
					}

					q = append(q, RouteState{
						currentFlight: nextFlight,
						path:          newPath,
						originIcao:    state.originIcao,
					})
				}
			}
		}
	}
}

func (fs *FlightSchedule) GetFlightCount() int64 {
	return int64(len(fs.flights))
}
