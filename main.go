package main

import (
	"embed"
	"flag"
	"flightplan/schedule"
	"flightplan/web"
	"log"
	"os"
	"strings"

	"github.com/gin-gonic/gin"
)

//go:embed data/airports.json data/timezones.tsv data/routes/*.tsv data/prices/*.tsv web/templates/*.html web/static/*
var embeddedFS embed.FS

func main() {
	defaultAddr := ":8080"
	if port := os.Getenv("PORT"); port != "" {
		defaultAddr = ":" + port
	}

	addr := flag.String("addr", defaultAddr, "HTTP listen address (e.g. :8080)")
	debug := flag.Bool("debug", false, "Enable Gin debug mode")
	flag.Parse()

	if !*debug {
		gin.SetMode(gin.ReleaseMode)
	}

	flightSchedule, err := schedule.NewFlightScheduleFromFS(embeddedFS)
	if err != nil {
		log.Fatalf("failed to load embedded flight schedule: %v", err)
	}

	stats := flightSchedule.GetStats()
	log.Printf("Reichsluftkursbuch loaded: %d airports (%d active), %d flights, %d fare rules (%s to %s)",
		stats.AirportCount, stats.ActiveAirportCount, stats.FlightCount, stats.PriceRuleCount,
		stats.EarliestDate, stats.LatestDate)

	srv, err := web.NewServer(flightSchedule, embeddedFS)
	if err != nil {
		log.Fatalf("failed to initialize web server: %v", err)
	}

	displayAddr := *addr
	if strings.HasPrefix(displayAddr, ":") {
		displayAddr = "localhost" + displayAddr
	}
	log.Printf("Starting Reichsluftkursbuch web server on http://%s", displayAddr)
	if err := srv.Router().Run(*addr); err != nil {
		log.Fatalf("server error: %v", err)
	}
}
