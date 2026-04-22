package schedule

type FlightSchedule struct {
	airfields []Airfield
	flights   []Flight
}

func NewFlightSchedule() (*FlightSchedule, error) {
	airfields, err := LoadAirfields("data/airports.json", "data/timezones.tsv")
	if err != nil {
		return nil, err
	}
	return &FlightSchedule{
		airfields: airfields,
	}, nil
}

func (fs *FlightSchedule) GetFlightCount() int64 {
	return int64(len(fs.flights))
}
