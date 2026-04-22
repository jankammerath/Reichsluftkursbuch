package schedule

type AirfieldTimezone struct {
	validFrom int64
	validTo   int64
	utcOffset int64
}

type Airfield struct {
	name        string             `json:"name"`
	airportName string             `json:"airportName"`
	lat         float64            `json:"lat"`
	lon         float64            `json:"lon"`
	icao        string             `json:"icao"`
	iata        string             `json:"iata"`
	country     string             `json:"country"`
	timeZones   []AirfieldTimezone `json:"timeZones"`
}

func getAirfields() []Airfield {
	return []Airfield{}
}
