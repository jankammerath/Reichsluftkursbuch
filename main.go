package main

import (
	"fmt"
	"log"

	"flightplan/schedule"
)

func main() {
	airfields, err := schedule.LoadAirfields("data/airports.json", "data/timezones.tsv")
	if err != nil {
		log.Fatalf("failed to parse airfields: %v", err)
	}

	for _, af := range airfields {
		fmt.Printf("Airfield %s (%s) [%s / %s]\n", af.Name, af.AirportName, af.Iata, af.Icao)
		if len(af.TimeZones) > 0 {
			for _, tz := range af.TimeZones {
				fmt.Printf("  TZ: Offset %d from %d to %d\n", tz.UtcOffset, tz.ValidFrom, tz.ValidTo)
			}
		}
	}
}
