package schedule

import (
	"bufio"
	"encoding/json"
	"fmt"
	"os"
	"strconv"
	"strings"
	"time"
)

type AirfieldTimezone struct {
	ValidFrom int64 `json:"validFrom"`
	ValidTo   int64 `json:"validTo"`
	UtcOffset int64 `json:"utcOffset"`
}

type Airfield struct {
	Name        string             `json:"name"`
	AltNames    []string           `json:"altNames,omitempty"`
	AirportName string             `json:"airportName"`
	Lat         float64            `json:"lat"`
	Lon         float64            `json:"lon"`
	Icao        string             `json:"icao"`
	Iata        string             `json:"iata"`
	Country     string             `json:"country"`
	TimeZones   []AirfieldTimezone `json:"timeZones"`
}

func LoadAirfields(airportsFile string, timezonesFile string) ([]Airfield, error) {
	data, err := os.ReadFile(airportsFile)
	if err != nil {
		return nil, fmt.Errorf("failed to read airports file: %w", err)
	}

	var airfields []Airfield
	if err := json.Unmarshal(data, &airfields); err != nil {
		return nil, fmt.Errorf("failed to unmarshal airports: %w", err)
	}

	airfieldMap := make(map[string]*Airfield)
	for i := range airfields {
		airfieldMap[airfields[i].Icao] = &airfields[i]
	}

	file, err := os.Open(timezonesFile)
	if err != nil {
		return nil, fmt.Errorf("failed to open timezones file: %w", err)
	}
	defer file.Close()

	scanner := bufio.NewScanner(file)
	isHeader := true
	for scanner.Scan() {
		line := scanner.Text()
		if isHeader {
			isHeader = false
			continue
		}

		parts := strings.Split(line, "\t")
		if len(parts) >= 4 {
			icao := parts[0]
			validFrom, _ := time.Parse("2006-01-02", parts[1])
			validTo, _ := time.Parse("2006-01-02", parts[2])

			offsetStr := parts[3]
			if strings.HasPrefix(offsetStr, "+") {
				offsetStr = strings.TrimPrefix(offsetStr, "+")
			}
			utcOffset, _ := strconv.ParseInt(offsetStr, 10, 64)

			if af, exists := airfieldMap[icao]; exists {
				af.TimeZones = append(af.TimeZones, AirfieldTimezone{
					ValidFrom: validFrom.Unix(),
					ValidTo:   validTo.Unix(),
					UtcOffset: utcOffset,
				})
			}
		}
	}

	if err := scanner.Err(); err != nil {
		return nil, fmt.Errorf("failed to read timezones file: %w", err)
	}

	return airfields, nil
}
