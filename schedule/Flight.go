package schedule

type Flight struct {
	carrierCode   string
	flightNumber  string
	origin        string
	destination   string
	departureTime int64
	arrivalTime   int64
}
