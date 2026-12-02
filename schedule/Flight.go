package schedule

import (
	"bufio"
	"fmt"
	"io/fs"
	"os"
	"path"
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

func (f *Flight) CarrierCode() string  { return f.carrierCode }
func (f *Flight) FlightNumber() string { return f.flightNumber }
func (f *Flight) DisplayCode() string {
	return strings.ToUpper(f.carrierCode) + " " + f.flightNumber
}
func (f *Flight) Origin() *Airport      { return f.origin }
func (f *Flight) Destination() *Airport { return f.destination }
func (f *Flight) DepartureTime() int64  { return f.departureTime }
func (f *Flight) ArrivalTime() int64    { return f.arrivalTime }

func (f *Flight) DepartureLocalTime() time.Time {
	off := getUtcOffset(f.origin, f.departureTime)
	return time.Unix(f.departureTime+off, 0).UTC()
}

func (f *Flight) ArrivalLocalTime() time.Time {
	off := getUtcOffset(f.destination, f.arrivalTime)
	return time.Unix(f.arrivalTime+off, 0).UTC()
}

func (f *Flight) DurationMinutes() int {
	return int((f.arrivalTime - f.departureTime) / 60)
}

func (f *Flight) DistanceKm() float64 {
	return DistanceKm(f.origin, f.destination)
}

func getUtcOffset(airport *Airport, unixTime int64) int64 {
	if airport == nil {
		return 0
	}
	return airport.GetUtcOffset(unixTime)
}

func LoadFlights(airports []Airport) ([]Flight, error) {
	return LoadFlightsFromFS(os.DirFS("."), airports)
}

func LoadFlightsFromFS(fsys fs.FS, airports []Airport) ([]Flight, error) {
	airportMap := make(map[string]*Airport, len(airports))
	for i := range airports {
		airportMap[airports[i].Icao] = &airports[i]
	}

	var allFlights []Flight
	files, err := fs.Glob(fsys, "data/routes/*.tsv")
	if err != nil {
		return nil, fmt.Errorf("failed to find route files: %w", err)
	}

	for _, file := range files {
		baseName := path.Base(file)
		parts := strings.Split(baseName, "_")
		if len(parts) < 2 {
			continue
		}
		carrier := parts[0]

		f, err := fsys.Open(file)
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
			if len(cols) < 14 {
				cols = strings.Fields(line)
				if len(cols) < 14 {
					continue
				}
			}

			originIcao, destIcao := strings.TrimSpace(cols[1]), strings.TrimSpace(cols[2])
			origin, originOk := airportMap[originIcao]
			dest, destOk := airportMap[destIcao]
			if !originOk || !destOk {
				continue
			}

			validFrom, err := time.Parse("2006-01-02", strings.TrimSpace(cols[5]))
			if err != nil {
				continue
			}
			validTo, err := time.Parse("2006-01-02", strings.TrimSpace(cols[6]))
			if err != nil {
				continue
			}

			activeDays := [7]bool{}
			activeDays[time.Monday] = strings.TrimSpace(cols[7]) == "1"
			activeDays[time.Tuesday] = strings.TrimSpace(cols[8]) == "1"
			activeDays[time.Wednesday] = strings.TrimSpace(cols[9]) == "1"
			activeDays[time.Thursday] = strings.TrimSpace(cols[10]) == "1"
			activeDays[time.Friday] = strings.TrimSpace(cols[11]) == "1"
			activeDays[time.Saturday] = strings.TrimSpace(cols[12]) == "1"
			activeDays[time.Sunday] = strings.TrimSpace(cols[13]) == "1"

			depStr := strings.TrimSpace(cols[3])
			arrStr := strings.TrimSpace(cols[4])
			if len(depStr) < 4 || len(arrStr) < 4 {
				continue
			}
			depHH, _ := strconv.Atoi(depStr[:2])
			depMM, _ := strconv.Atoi(depStr[2:4])
			arrHH, _ := strconv.Atoi(arrStr[:2])
			arrMM, _ := strconv.Atoi(arrStr[2:4])
			flightNum := strings.TrimSpace(cols[0])

			for d := validFrom; !d.After(validTo); d = d.AddDate(0, 0, 1) {
				if activeDays[d.Weekday()] {
					baseLocal := d.Unix()

					depLocal := baseLocal + int64(depHH*3600+depMM*60)
					depUTC := depLocal - getUtcOffset(origin, depLocal)

					arrLocal := baseLocal + int64(arrHH*3600+arrMM*60)
					arrUTC := arrLocal - getUtcOffset(dest, arrLocal)
					// Handle true next-day arrivals (compare in UTC so westbound timezone crossings don't falsely add 24h)
					if arrUTC <= depUTC {
						arrLocal += 86400
						arrUTC = arrLocal - getUtcOffset(dest, arrLocal)
					}

					allFlights = append(allFlights, Flight{
						carrierCode:   carrier,
						flightNumber:  flightNum,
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
