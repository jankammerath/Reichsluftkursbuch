package main

import (
	"flightplan/schedule"
	"log"
)

func main() {
	flightSchedule, err := schedule.NewFlightSchedule()
	if err != nil {
		log.Fatalf("failed to create flight schedule: %v", err)
	}

	println("Schedule loaded successfully with", flightSchedule.GetFlightCount(), "flights and", flightSchedule.GetRouteCount(), "routes.")
}
