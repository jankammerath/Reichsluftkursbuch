package schedule

import (
	"bufio"
	"fmt"
	"io/fs"
	"math"
	"os"
	"strconv"
	"strings"
	"time"
)

type FareRule struct {
	OriginIcao   string
	DestIcao     string
	Price        float64
	Currency     string
	ValidFrom    int64
	ValidTo      int64
	IsConnecting bool
}

type LegPrice struct {
	OriginIcao   string
	DestIcao     string
	Price        float64
	Currency     string
	IsConnecting bool
	Available    bool
}

type FareQuote struct {
	TotalPrice     float64
	ReturnPrice    float64
	Currency       string
	IsThroughFare  bool
	Complete       bool
	MinFareApplied bool
	LegPrices      []LegPrice
}

func LoadPrices() ([]FareRule, error) {
	return LoadPricesFromFS(os.DirFS("."))
}

func LoadPricesFromFS(fsys fs.FS) ([]FareRule, error) {
	files, err := fs.Glob(fsys, "data/prices/*.tsv")
	if err != nil {
		return nil, fmt.Errorf("failed to find price files: %w", err)
	}

	var rules []FareRule
	for _, file := range files {
		f, err := fsys.Open(file)
		if err != nil {
			return nil, fmt.Errorf("failed to open price file %s: %w", file, err)
		}

		scanner := bufio.NewScanner(f)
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

			cols := strings.Split(line, "\t")
			if len(cols) < 6 {
				cols = strings.Fields(line)
				if len(cols) < 6 {
					continue
				}
			}

			routeParts := strings.Split(strings.TrimSpace(cols[0]), "-")
			if len(routeParts) != 2 {
				continue
			}

			price, err := strconv.ParseFloat(strings.TrimSpace(cols[1]), 64)
			if err != nil {
				continue
			}
			currency := strings.TrimSpace(cols[2])
			validFrom, err1 := time.Parse("2006-01-02", strings.TrimSpace(cols[3]))
			validTo, err2 := time.Parse("2006-01-02", strings.TrimSpace(cols[4]))
			if err1 != nil || err2 != nil {
				continue
			}
			isConnecting := strings.EqualFold(strings.TrimSpace(cols[5]), "Y")

			rules = append(rules, FareRule{
				OriginIcao:   strings.TrimSpace(routeParts[0]),
				DestIcao:     strings.TrimSpace(routeParts[1]),
				Price:        price,
				Currency:     currency,
				ValidFrom:    validFrom.Unix(),
				ValidTo:      validTo.Unix() + 86399,
				IsConnecting: isConnecting,
			})
		}
		f.Close()
	}

	return rules, nil
}

func pairKey(a, b string) string {
	if a < b {
		return a + "-" + b
	}
	return b + "-" + a
}

func (fs *FlightSchedule) lookupFare(origin, dest string, unixTime int64, preferConnecting bool) (FareRule, bool) {
	candidates := fs.priceIndex[pairKey(origin, dest)]
	if len(candidates) == 0 {
		return FareRule{}, false
	}

	var bestStandard *FareRule
	var bestConnecting *FareRule

	for i := range candidates {
		r := &candidates[i]
		if unixTime < r.ValidFrom || unixTime > r.ValidTo {
			continue
		}
		// Prefer exact directional match if multiple exist
		exactDir := r.OriginIcao == origin && r.DestIcao == dest
		if r.IsConnecting {
			if bestConnecting == nil || (exactDir && !(bestConnecting.OriginIcao == origin && bestConnecting.DestIcao == dest)) {
				bestConnecting = r
			}
		} else {
			if bestStandard == nil || (exactDir && !(bestStandard.OriginIcao == origin && bestStandard.DestIcao == dest)) {
				bestStandard = r
			}
		}
	}

	if preferConnecting && bestConnecting != nil {
		return *bestConnecting, true
	}
	if bestStandard != nil {
		return *bestStandard, true
	}
	if bestConnecting != nil {
		return *bestConnecting, true
	}
	return FareRule{}, false
}

// PriceItinerary calculates the historical Deutsche Lufthansa RM fare for a 1..N leg itinerary.
func (fs *FlightSchedule) PriceItinerary(flights []*Flight) FareQuote {
	if len(flights) == 0 {
		return FareQuote{}
	}

	depTime := flights[0].departureTime
	origin := flights[0].origin.Icao
	dest := flights[len(flights)-1].destination.Icao
	isMultiLeg := len(flights) > 1

	quote := FareQuote{
		Currency:  "RM",
		LegPrices: make([]LegPrice, len(flights)),
	}

	// Calculate individual leg prices for breakdown
	legSum := 0.0
	allLegsPriced := true
	for i, f := range flights {
		rule, ok := fs.lookupFare(f.origin.Icao, f.destination.Icao, f.departureTime, isMultiLeg)
		if ok {
			quote.LegPrices[i] = LegPrice{
				OriginIcao:   f.origin.Icao,
				DestIcao:     f.destination.Icao,
				Price:        rule.Price,
				Currency:     rule.Currency,
				IsConnecting: rule.IsConnecting,
				Available:    true,
			}
			legSum += rule.Price
		} else {
			quote.LegPrices[i] = LegPrice{
				OriginIcao: f.origin.Icao,
				DestIcao:   f.destination.Icao,
				Available:  false,
			}
			allLegsPriced = false
		}
	}

	// Check for published through-fare between overall origin and destination
	if through, ok := fs.lookupFare(origin, dest, depTime, false); ok {
		quote.TotalPrice = through.Price
		quote.Currency = through.Currency
		quote.IsThroughFare = isMultiLeg
		quote.Complete = true
		// 20% return flight discount: outbound (100%) + return (80%) = 180%
		quote.ReturnPrice = math.Round(quote.TotalPrice*1.8*100) / 100
		return quote
	}

	// Otherwise use leg sum
	if allLegsPriced {
		if isMultiLeg && legSum < 12.0 {
			// Historical DLH timetable rule: "Mindestsatz für mehrere Teilstrecken RM 12.—"
			legSum = 12.0
			quote.MinFareApplied = true
		}
		quote.TotalPrice = math.Round(legSum*100) / 100
		quote.Complete = true
		quote.ReturnPrice = math.Round(quote.TotalPrice*1.8*100) / 100
	} else if legSum > 0 {
		quote.TotalPrice = math.Round(legSum*100) / 100
		quote.Complete = false
	}

	return quote
}
