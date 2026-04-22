package schedule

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

func (fs *FlightSchedule) CalculateRoutes() {

}

func (fs *FlightSchedule) GetFlightCount() int64 {
	return int64(len(fs.flights))
}
