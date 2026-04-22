package schedule

import (
	"bufio"
	"fmt"
	"os"
	"path/filepath"
	"strconv"
	"strings"
	"time"
)

type Flight struct {
	carrierCode   string
	flightNumber  string
	origin        *Airport
	destination   *Airport
	departureTime int64
	arrivalTime   int64
}

func getUtcOffset(airport *Airport, unixTime int64) int64 {
	for _, tz := range airport.TimeZones {
		if unixTime >= tz.ValidFrom && unixTime <= tz.ValidTo {
			return tz.UtcOffset
		}
	}
	return 0
}

func LoadFlights(airports []Airport) ([]Flight, error) {
	airportMap := make(map[string]*Airport)
	for i := range airports {
		airportMap[airports[i].Icao] = &airports[i]
	}

	var allFlights []Flight
	files, err := filepath.Glob("data/routes/*.tsv")
	if err != nil {
		return nil, fmt.Errorf("failed to find route files: %w", err)
	}

	for _, file := range files {
		baseName := filepath.Base(file)
		parts := strings.Split(baseName, "_")
		if len(parts) < 2 {
			continue
		}
		carrier := parts[0]

		f, err := os.Open(file)
		if err != nil {
			return nil, fmt.Errorf("failed to open file %s: %w", file, err)
		}

		scanner := bufio.NewScanner(f)
		isHeader := true
		for scanner.Scan() {
			line := strings.TrimSpace(scanner.Text())
			if isHeader {
				isHeader = false
				continue
			}
			if len(line) == 0 {
				continue
			}

			cols := strings.Split(line, "\t")
			// number origin destination departs arrives validFrom validTo 7 days
			if len(cols) < 14 {
				// Handle multiple consecutive spaces instead of tabs sometimes found in tsv files
				cols = strings.Fields(line)
				if len(cols) < 14 {
					continue
				}
			}

			originIcao, destIcao := cols[1], cols[2]
			origin, originOk := airportMap[originIcao]
			dest, destOk := airportMap[destIcao]

			if !originOk || !destOk {
				continue
			}

			validFrom, err := time.Parse("2006-01-02", cols[5])
			if err != nil {
				continue
			}
			validTo, err := time.Parse("2006-01-02", cols[6])
			if err != nil {
				continue
			}

			// Read active days: Mon=7, Tue=8...
			activeDays := make(map[time.Weekday]bool)
			if cols[7] == "1" {
				activeDays[time.Monday] = true
			}
			if cols[8] == "1" {
				activeDays[time.Tuesday] = true
			}
			if cols[9] == "1" {
				activeDays[time.Wednesday] = true
			}
			if cols[10] == "1" {
				activeDays[time.Thursday] = true
			}
			if cols[11] == "1" {
				activeDays[time.Friday] = true
			}
			if cols[12] == "1" {
				activeDays[time.Saturday] = true
			}
			if cols[13] == "1" {
				activeDays[time.Sunday] = true
			}

			depHH, _ := strconv.Atoi(cols[3][:2])
			depMM, _ := strconv.Atoi(cols[3][2:4])
			arrHH, _ := strconv.Atoi(cols[4][:2])
			arrMM, _ := strconv.Atoi(cols[4][2:4])

			for d := validFrom; !d.After(validTo); d = d.AddDate(0, 0, 1) {
				if activeDays[d.Weekday()] {
					// Base local times in seconds since epoch for that date
					baseLocal := d.Unix()

					depLocal := baseLocal + int64(depHH*3600+depMM*60)
					depUTC := depLocal - getUtcOffset(origin, depLocal)

					arrLocal := baseLocal + int64(arrHH*3600+arrMM*60)
					// Handle next-day arrivals
					if arrLocal < depLocal {
						arrLocal += 86400
					}
					arrUTC := arrLocal - getUtcOffset(dest, arrLocal)

					allFlights = append(allFlights, Flight{
						carrierCode:   carrier,
						flightNumber:  cols[0],
						origin:        origin,
						destination:   dest,
						departureTime: depUTC,
						arrivalTime:   arrUTC,
					})
				}
			}
		}
		f.Close()
	}

	return allFlights, nil
}
