package schedule

import (
	"bufio"
	"encoding/json"
	"fmt"
	"io/fs"
	"math"
	"os"
	"strconv"
	"strings"
	"time"
)

type AirportTimezone struct {
	ValidFrom int64 `json:"validFrom"`
	ValidTo   int64 `json:"validTo"`
	UtcOffset int64 `json:"utcOffset"`
}

type Airport struct {
	Name        string            `json:"name"`
	AltNames    []string          `json:"altNames,omitempty"`
	AirportName string            `json:"airportName"`
	Lat         float64           `json:"lat"`
	Lon         float64           `json:"lon"`
	Icao        string            `json:"icao"`
	Iata        string            `json:"iata"`
	Country     string            `json:"country"`
	TimeZones   []AirportTimezone `json:"timeZones"`
}

func (a *Airport) DisplayName() string {
	name := a.Name
	if len(a.AltNames) > 0 {
		name = name + "/" + strings.Join(a.AltNames, "/")
	}
	if a.AirportName != "" && a.AirportName != a.Name {
		return fmt.Sprintf("%s (%s)", name, a.AirportName)
	}
	return name
}

func (a *Airport) ShortName() string {
	if len(a.AltNames) > 0 {
		return a.Name + "/" + strings.Join(a.AltNames, "/")
	}
	return a.Name
}

func (a *Airport) GetUtcOffset(unixTime int64) int64 {
	for _, tz := range a.TimeZones {
		if unixTime >= tz.ValidFrom && unixTime <= tz.ValidTo {
			return tz.UtcOffset
		}
	}
	return 0
}

func (a *Airport) FormatUtcOffset(unixTime int64) string {
	off := a.GetUtcOffset(unixTime)
	sign := "+"
	if off < 0 {
		sign = "-"
		off = -off
	}
	hours := off / 3600
	mins := (off % 3600) / 60
	secs := off % 60
	if secs >= 30 {
		mins++
		if mins == 60 {
			hours++
			mins = 0
		}
	}
	if mins == 0 {
		return fmt.Sprintf("UTC%s%d", sign, hours)
	}
	return fmt.Sprintf("UTC%s%d:%02d", sign, hours, mins)
}

func DistanceKm(a, b *Airport) float64 {
	if a == nil || b == nil {
		return 0
	}
	const earthRadiusKm = 6371.0
	lat1 := a.Lat * math.Pi / 180.0
	lat2 := b.Lat * math.Pi / 180.0
	dLat := (b.Lat - a.Lat) * math.Pi / 180.0
	dLon := (b.Lon - a.Lon) * math.Pi / 180.0

	h := math.Sin(dLat/2)*math.Sin(dLat/2) +
		math.Cos(lat1)*math.Cos(lat2)*math.Sin(dLon/2)*math.Sin(dLon/2)
	c := 2 * math.Atan2(math.Sqrt(h), math.Sqrt(1-h))
	return earthRadiusKm * c
}

func LoadAirports(airportsFile string, timezonesFile string) ([]Airport, error) {
	return LoadAirportsFromFS(os.DirFS("."), airportsFile, timezonesFile)
}

func LoadAirportsFromFS(fsys fs.FS, airportsFile string, timezonesFile string) ([]Airport, error) {
	data, err := fs.ReadFile(fsys, airportsFile)
	if err != nil {
		return nil, fmt.Errorf("failed to read airports file: %w", err)
	}

	var airfields []Airport
	if err := json.Unmarshal(data, &airfields); err != nil {
		return nil, fmt.Errorf("failed to unmarshal airports: %w", err)
	}

	airfieldMap := make(map[string]*Airport, len(airfields))
	for i := range airfields {
		airfieldMap[airfields[i].Icao] = &airfields[i]
	}

	file, err := fsys.Open(timezonesFile)
	if err != nil {
		return nil, fmt.Errorf("failed to open timezones file: %w", err)
	}
	defer file.Close()

	scanner := bufio.NewScanner(file)
	isHeader := true
	for scanner.Scan() {
		line := strings.TrimSpace(scanner.Text())
		if isHeader {
			isHeader = false
			continue
		}
		if line == "" {
			continue
		}

		parts := strings.Split(line, "\t")
		if len(parts) < 4 {
			parts = strings.Fields(line)
		}
		if len(parts) >= 4 {
			icao := strings.TrimSpace(parts[0])
			validFrom, err1 := time.Parse("2006-01-02", strings.TrimSpace(parts[1]))
			validTo, err2 := time.Parse("2006-01-02", strings.TrimSpace(parts[2]))
			if err1 != nil || err2 != nil {
				continue
			}

			offsetStr := strings.TrimPrefix(strings.TrimSpace(parts[3]), "+")
			utcOffset, err3 := strconv.ParseInt(offsetStr, 10, 64)
			if err3 != nil {
				continue
			}

			if af, exists := airfieldMap[icao]; exists {
				af.TimeZones = append(af.TimeZones, AirportTimezone{
					ValidFrom: validFrom.Unix(),
					ValidTo:   validTo.Unix() + 86399,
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
