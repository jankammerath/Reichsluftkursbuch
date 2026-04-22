package schedule

import (
	"os"
	"testing"
	"time"
)

func TestCalculateRoutes(t *testing.T) {
	err := os.Chdir("..")
	if err != nil {
		t.Skip("skipping test in subfolder")
	}
	defer os.Chdir("schedule")

	fs, err := NewFlightSchedule()
	if err != nil {
		t.Fatalf("failed to create flight schedule: %v", err)
	}

	fs.CalculateRoutes()

	if len(fs.routes) == 0 {
		t.Fatalf("expected routes to be calculated, got none")
	}

	for origin, destinations := range fs.routes {
		for _, dest := range destinations {
			t.Logf("Route: %s -> %s", origin, dest)
		}
	}
}

func TestGetConnection(t *testing.T) {
	err := os.Chdir("..")
	if err != nil {
		t.Skip("skipping test in subfolder")
	}
	defer os.Chdir("schedule")

	fs, err := NewFlightSchedule()
	if err != nil {
		t.Fatalf("failed to create flight schedule: %v", err)
	}

	depTime, _ := time.Parse("2006-01-02", "1936-11-16")

	flights, err := fs.GetConnection("EDDI", "EGCR", depTime.Unix())
	if err != nil {
		t.Fatalf("failed to get connection: %v", err)
	}

	if len(flights) == 0 {
		t.Fatalf("expected flights, got none")
	}

	for _, f := range flights {
		t.Logf("%s%s: %s -> %s", f.carrierCode, f.flightNumber, f.origin.Icao, f.destination.Icao)
	}
}
