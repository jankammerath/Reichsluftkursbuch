package schedule

type FlightSchedule struct {
	airports []Airport
	flights  []Flight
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
	return &FlightSchedule{
		airports: airports,
		flights:  flights,
	}, nil
}

func (fs *FlightSchedule) GetFlightCount() int64 {
	return int64(len(fs.flights))
}
