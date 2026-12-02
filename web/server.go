package web

import (
	"fmt"
	"html/template"
	"io/fs"
	"math"
	"net/http"
	"strconv"
	"strings"
	"time"

	"flightplan/schedule"
	"github.com/gin-gonic/gin"
)

type Server struct {
	schedule *schedule.FlightSchedule
	router   *gin.Engine
}

type LegView struct {
	Code              string
	OriginName        string
	OriginDisplay     string
	OriginIcao        string
	OriginTz          string
	DestName          string
	DestDisplay       string
	DestIcao          string
	DestTz            string
	DepTime           string
	ArrTime           string
	DurationMinutes   int
	DistanceKm        float64
	PriceAvailable    bool
	Price             float64
	IsConnectingPrice bool
	HasLayoverAfter   bool
	LayoverMinutes    int
	IsLast            bool
}

type ItineraryView struct {
	OriginName           string
	OriginIcao           string
	OriginTz             string
	DestName             string
	DestIcao             string
	DestTz               string
	DepTime              string
	ArrTime              string
	NextDayArrival       bool
	TotalDurationMinutes int
	TotalDistanceKm      float64
	Stops                int
	StopNames            string
	FlightCodes          []string
	TotalPrice           float64
	ReturnPrice          float64
	FareComplete         bool
	IsThroughFare        bool
	MinFareApplied       bool
	Legs                 []LegView
	RouteSVG             template.HTML
}

type SearchResultsView struct {
	Error              string
	Origin             *schedule.Airport
	Dest               *schedule.Airport
	Date               string
	DateDisplay        string
	SeasonLabel        string
	PrevDate           string
	NextDate           string
	NearestDate        string
	ReturnDate         string
	ReturnDateDisplay  string
	MaxStops           int
	Sort               string
	Outbound           []ItineraryView
	Return             []ItineraryView
	BestRoundTrip      bool
	BestRoundTripPrice float64
	BestRoundTripFull  float64
}

type IndexView struct {
	Stats          schedule.ScheduleStats
	ActiveAirports []schedule.Airport
	From           string
	To             string
	Date           string
	DefaultDate    string
	ReturnDate     string
	MaxStops       int
	Sort           string
	InitialResults *SearchResultsView
}

type BoardFlightView struct {
	Code            string
	OriginName      string
	OriginIcao      string
	DestName        string
	DestIcao        string
	DepTime         string
	ArrTime         string
	DurationMinutes int
	DistanceKm      float64
}

type DeparturesView struct {
	Stats           schedule.ScheduleStats
	ActiveAirports  []schedule.Airport
	SelectedAirport *schedule.Airport
	Date            string
	DateDisplay     string
	LocalTz         string
	Departures      []BoardFlightView
	Arrivals        []BoardFlightView
}

type AirportRowView struct {
	Name        string
	AltNames    string
	AirportName string
	Icao        string
	Iata        string
	Country     string
	Lat         float64
	Lon         float64
	WinterTz    string
	SummerTz    string
}

type AirportsView struct {
	Query    string
	Airports []AirportRowView
}

func NewServer(fsSchedule *schedule.FlightSchedule, webFS fs.FS) (*Server, error) {
	gin.SetMode(gin.ReleaseMode)
	r := gin.New()
	r.Use(gin.Recovery())

	funcMap := template.FuncMap{
		"formatDuration": formatDuration,
		"formatRM":       formatRM,
		"formatInt":      formatInt,
	}

	tmpl, err := template.New("").Funcs(funcMap).ParseFS(webFS, "web/templates/*.html")
	if err != nil {
		return nil, fmt.Errorf("failed to parse templates: %w", err)
	}
	r.SetHTMLTemplate(tmpl)

	staticSub, err := fs.Sub(webFS, "web/static")
	if err != nil {
		return nil, fmt.Errorf("failed to load static fs: %w", err)
	}
	r.StaticFS("/static", http.FS(staticSub))

	s := &Server{
		schedule: fsSchedule,
		router:   r,
	}

	r.GET("/", s.handleIndex)
	r.GET("/search", s.handleSearch)
	r.GET("/departures", s.handleDepartures)
	r.GET("/airports", s.handleAirports)

	// JSON API endpoints
	r.GET("/api/airports", s.handleAPIAirports)
	r.GET("/api/search", s.handleAPISearch)
	r.GET("/api/departures", s.handleAPIDepartures)

	return s, nil
}

func (s *Server) Router() *gin.Engine {
	return s.router
}

func (s *Server) Run(addr string) error {
	return s.router.Run(addr)
}

func (s *Server) handleIndex(c *gin.Context) {
	stats := s.schedule.GetStats()
	from := strings.ToUpper(strings.TrimSpace(c.DefaultQuery("from", "EDDI")))
	to := strings.ToUpper(strings.TrimSpace(c.DefaultQuery("to", "EGCR")))
	dateStr := strings.TrimSpace(c.DefaultQuery("date", "1936-08-05"))
	returnDateStr := strings.TrimSpace(c.Query("returnDate"))
	maxStops, _ := strconv.Atoi(c.DefaultQuery("maxStops", "2"))
	sortBy := c.DefaultQuery("sort", "arrival")

	view := IndexView{
		Stats:          stats,
		ActiveAirports: s.schedule.GetActiveAirports(),
		From:           from,
		To:             to,
		Date:           dateStr,
		DefaultDate:    "1936-08-05",
		ReturnDate:     returnDateStr,
		MaxStops:       maxStops,
		Sort:           sortBy,
	}

	// If query params were explicitly passed in URL (deep link / browser refresh after hx-push-url), render results immediately
	if c.Query("from") != "" && c.Query("to") != "" && c.Query("date") != "" {
		res := s.executeSearch(from, to, dateStr, returnDateStr, maxStops, sortBy)
		view.InitialResults = &res
	}

	c.HTML(http.StatusOK, "index.html", view)
}

func (s *Server) handleSearch(c *gin.Context) {
	from := strings.ToUpper(strings.TrimSpace(c.Query("from")))
	to := strings.ToUpper(strings.TrimSpace(c.Query("to")))
	dateStr := strings.TrimSpace(c.Query("date"))
	returnDateStr := strings.TrimSpace(c.Query("returnDate"))
	maxStops, _ := strconv.Atoi(c.DefaultQuery("maxStops", "2"))
	sortBy := c.DefaultQuery("sort", "arrival")

	res := s.executeSearch(from, to, dateStr, returnDateStr, maxStops, sortBy)

	// If not an HTMX request (e.g. direct navigation to /search?...), render full page
	if c.GetHeader("HX-Request") != "true" {
		stats := s.schedule.GetStats()
		c.HTML(http.StatusOK, "index.html", IndexView{
			Stats:          stats,
			ActiveAirports: s.schedule.GetActiveAirports(),
			From:           from,
			To:             to,
			Date:           dateStr,
			DefaultDate:    "1936-08-05",
			ReturnDate:     returnDateStr,
			MaxStops:       maxStops,
			Sort:           sortBy,
			InitialResults: &res,
		})
		return
	}

	c.HTML(http.StatusOK, "search_results.html", res)
}

func (s *Server) executeSearch(from, to, dateStr, returnDateStr string, maxStops int, sortBy string) SearchResultsView {
	res := SearchResultsView{
		Date:       dateStr,
		ReturnDate: returnDateStr,
		MaxStops:   maxStops,
		Sort:       sortBy,
	}

	origin := s.schedule.GetAirport(from)
	dest := s.schedule.GetAirport(to)
	if origin == nil || dest == nil {
		res.Error = "Bitte wählen Sie gültige Abflug- und Zielflughäfen."
		return res
	}
	if origin.Icao == dest.Icao {
		res.Error = "Abflug- und Zielflughafen dürfen nicht identisch sein."
		return res
	}
	res.Origin = origin
	res.Dest = dest

	date, err := time.Parse("2006-01-02", dateStr)
	if err != nil {
		res.Error = "Ungültiges Datum. Bitte verwenden Sie das Format JJJJ-MM-TT."
		return res
	}
	res.DateDisplay = formatGermanDate(date)
	res.SeasonLabel = seasonLabel(date)

	stats := s.schedule.GetStats()
	if prev := date.AddDate(0, 0, -1).Format("2006-01-02"); prev >= stats.EarliestDate {
		res.PrevDate = prev
	}
	if next := date.AddDate(0, 0, 1).Format("2006-01-02"); next <= stats.LatestDate {
		res.NextDate = next
	}

	outboundItins, err := s.schedule.SearchConnections(schedule.SearchRequest{
		OriginIcao: origin.Icao,
		DestIcao:   dest.Icao,
		Date:       date,
		MaxStops:   maxStops,
		SortBy:     sortBy,
	})
	if err != nil {
		res.Error = err.Error()
		return res
	}

	res.Outbound = make([]ItineraryView, 0, len(outboundItins))
	for _, it := range outboundItins {
		res.Outbound = append(res.Outbound, buildItineraryView(it))
	}

	// If no flights found on this day, look ahead up to 7 days for the nearest operating day
	if len(res.Outbound) == 0 {
		for offset := 1; offset <= 7; offset++ {
			cand := date.AddDate(0, 0, offset)
			if cand.Format("2006-01-02") > stats.LatestDate {
				break
			}
			alt, _ := s.schedule.SearchConnections(schedule.SearchRequest{
				OriginIcao: origin.Icao,
				DestIcao:   dest.Icao,
				Date:       cand,
				MaxStops:   maxStops,
				SortBy:     sortBy,
			})
			if len(alt) > 0 {
				res.NearestDate = cand.Format("2006-01-02")
				break
			}
		}
	}

	if returnDateStr != "" {
		retDate, err := time.Parse("2006-01-02", returnDateStr)
		if err == nil {
			res.ReturnDateDisplay = formatGermanDate(retDate)
			retItins, _ := s.schedule.SearchConnections(schedule.SearchRequest{
				OriginIcao: dest.Icao,
				DestIcao:   origin.Icao,
				Date:       retDate,
				MaxStops:   maxStops,
				SortBy:     sortBy,
			})
			res.Return = make([]ItineraryView, 0, len(retItins))
			for _, it := range retItins {
				res.Return = append(res.Return, buildItineraryView(it))
			}

			// Compute cheapest complete round-trip combination with 20% return discount
			bestOut := math.MaxFloat64
			for _, it := range res.Outbound {
				if it.FareComplete && it.TotalPrice < bestOut {
					bestOut = it.TotalPrice
				}
			}
			bestRet := math.MaxFloat64
			for _, it := range res.Return {
				if it.FareComplete && it.TotalPrice < bestRet {
					bestRet = it.TotalPrice
				}
			}
			if bestOut < math.MaxFloat64 && bestRet < math.MaxFloat64 {
				res.BestRoundTrip = true
				res.BestRoundTripFull = bestOut + bestRet
				res.BestRoundTripPrice = math.Round((bestOut+bestRet*0.8)*100) / 100
			}
		}
	}

	return res
}

func (s *Server) handleDepartures(c *gin.Context) {
	icao := strings.ToUpper(strings.TrimSpace(c.DefaultQuery("airport", "EDDI")))
	dateStr := strings.TrimSpace(c.DefaultQuery("date", "1936-08-05"))

	airport := s.schedule.GetAirport(icao)
	if airport == nil {
		airport = s.schedule.GetAirport("EDDI")
	}
	date, err := time.Parse("2006-01-02", dateStr)
	if err != nil {
		date, _ = time.Parse("2006-01-02", "1936-08-05")
		dateStr = "1936-08-05"
	}

	deps := s.schedule.GetDeparturesOnDate(airport.Icao, date)
	arrs := s.schedule.GetArrivalsOnDate(airport.Icao, date)

	depViews := make([]BoardFlightView, 0, len(deps))
	for _, f := range deps {
		depViews = append(depViews, BoardFlightView{
			Code:            f.DisplayCode(),
			OriginName:      f.Origin().ShortName(),
			OriginIcao:      f.Origin().Icao,
			DestName:        f.Destination().ShortName(),
			DestIcao:        f.Destination().Icao,
			DepTime:         f.DepartureLocalTime().Format("15:04"),
			ArrTime:         f.ArrivalLocalTime().Format("15:04"),
			DurationMinutes: f.DurationMinutes(),
			DistanceKm:      math.Round(f.DistanceKm()),
		})
	}

	arrViews := make([]BoardFlightView, 0, len(arrs))
	for _, f := range arrs {
		arrViews = append(arrViews, BoardFlightView{
			Code:            f.DisplayCode(),
			OriginName:      f.Origin().ShortName(),
			OriginIcao:      f.Origin().Icao,
			DestName:        f.Destination().ShortName(),
			DestIcao:        f.Destination().Icao,
			DepTime:         f.DepartureLocalTime().Format("15:04"),
			ArrTime:         f.ArrivalLocalTime().Format("15:04"),
			DurationMinutes: f.DurationMinutes(),
			DistanceKm:      math.Round(f.DistanceKm()),
		})
	}

	noonUnix := time.Date(date.Year(), date.Month(), date.Day(), 12, 0, 0, 0, time.UTC).Unix()
	c.HTML(http.StatusOK, "departures.html", DeparturesView{
		Stats:           s.schedule.GetStats(),
		ActiveAirports:  s.schedule.GetActiveAirports(),
		SelectedAirport: airport,
		Date:            dateStr,
		DateDisplay:     formatGermanDate(date),
		LocalTz:         airport.FormatUtcOffset(noonUnix),
		Departures:      depViews,
		Arrivals:        arrViews,
	})
}

func (s *Server) handleAirports(c *gin.Context) {
	q := strings.TrimSpace(c.Query("q"))
	qLower := strings.ToLower(q)

	winterProbe, _ := time.Parse("2006-01-02", "1936-11-16")
	summerProbe, _ := time.Parse("2006-01-02", "1936-08-05")

	all := s.schedule.GetAirports()
	rows := make([]AirportRowView, 0, len(all))
	for i := range all {
		a := &all[i]
		if qLower != "" {
			hay := strings.ToLower(a.Name + " " + strings.Join(a.AltNames, " ") + " " + a.AirportName + " " + a.Icao + " " + a.Iata + " " + a.Country)
			if !strings.Contains(hay, qLower) {
				continue
			}
		}
		rows = append(rows, AirportRowView{
			Name:        a.Name,
			AltNames:    strings.Join(a.AltNames, ", "),
			AirportName: a.AirportName,
			Icao:        a.Icao,
			Iata:        a.Iata,
			Country:     a.Country,
			Lat:         a.Lat,
			Lon:         a.Lon,
			WinterTz:    a.FormatUtcOffset(winterProbe.Unix() + 43200),
			SummerTz:    a.FormatUtcOffset(summerProbe.Unix() + 43200),
		})
	}

	c.HTML(http.StatusOK, "airports.html", AirportsView{
		Query:    q,
		Airports: rows,
	})
}

func (s *Server) handleAPIAirports(c *gin.Context) {
	c.JSON(http.StatusOK, s.schedule.GetAirports())
}

func (s *Server) handleAPISearch(c *gin.Context) {
	from := strings.ToUpper(strings.TrimSpace(c.Query("from")))
	to := strings.ToUpper(strings.TrimSpace(c.Query("to")))
	dateStr := strings.TrimSpace(c.DefaultQuery("date", "1936-08-05"))
	maxStops, _ := strconv.Atoi(c.DefaultQuery("maxStops", "2"))
	sortBy := c.DefaultQuery("sort", "arrival")

	date, err := time.Parse("2006-01-02", dateStr)
	if err != nil {
		c.JSON(http.StatusBadRequest, gin.H{"error": "invalid date format, expected YYYY-MM-DD"})
		return
	}

	itins, err := s.schedule.SearchConnections(schedule.SearchRequest{
		OriginIcao: from,
		DestIcao:   to,
		Date:       date,
		MaxStops:   maxStops,
		SortBy:     sortBy,
	})
	if err != nil {
		c.JSON(http.StatusBadRequest, gin.H{"error": err.Error()})
		return
	}

	views := make([]ItineraryView, 0, len(itins))
	for _, it := range itins {
		v := buildItineraryView(it)
		v.RouteSVG = "" // omit SVG from JSON payload
		views = append(views, v)
	}
	c.JSON(http.StatusOK, gin.H{
		"from":        from,
		"to":          to,
		"date":        dateStr,
		"count":       len(views),
		"itineraries": views,
	})
}

func (s *Server) handleAPIDepartures(c *gin.Context) {
	icao := strings.ToUpper(strings.TrimSpace(c.DefaultQuery("airport", "EDDI")))
	dateStr := strings.TrimSpace(c.DefaultQuery("date", "1936-08-05"))
	date, err := time.Parse("2006-01-02", dateStr)
	if err != nil {
		c.JSON(http.StatusBadRequest, gin.H{"error": "invalid date format"})
		return
	}
	deps := s.schedule.GetDeparturesOnDate(icao, date)
	out := make([]BoardFlightView, 0, len(deps))
	for _, f := range deps {
		out = append(out, BoardFlightView{
			Code:            f.DisplayCode(),
			OriginName:      f.Origin().ShortName(),
			OriginIcao:      f.Origin().Icao,
			DestName:        f.Destination().ShortName(),
			DestIcao:        f.Destination().Icao,
			DepTime:         f.DepartureLocalTime().Format("15:04"),
			ArrTime:         f.ArrivalLocalTime().Format("15:04"),
			DurationMinutes: f.DurationMinutes(),
			DistanceKm:      math.Round(f.DistanceKm()),
		})
	}
	c.JSON(http.StatusOK, gin.H{"airport": icao, "date": dateStr, "departures": out})
}

func buildItineraryView(it schedule.Itinerary) ItineraryView {
	first := it.Flights[0]
	last := it.Flights[len(it.Flights)-1]

	stopNames := make([]string, 0, len(it.Layovers))
	for _, l := range it.Layovers {
		stopNames = append(stopNames, l.Airport.ShortName())
	}

	codesSeen := make(map[string]bool)
	codes := make([]string, 0, len(it.Flights))
	for _, f := range it.Flights {
		c := f.DisplayCode()
		if !codesSeen[c] {
			codesSeen[c] = true
			codes = append(codes, c)
		}
	}

	legs := make([]LegView, len(it.Flights))
	for i, f := range it.Flights {
		lv := LegView{
			Code:            f.DisplayCode(),
			OriginName:      f.Origin().ShortName(),
			OriginDisplay:   f.Origin().DisplayName(),
			OriginIcao:      f.Origin().Icao,
			OriginTz:        f.Origin().FormatUtcOffset(f.DepartureTime()),
			DestName:        f.Destination().ShortName(),
			DestDisplay:     f.Destination().DisplayName(),
			DestIcao:        f.Destination().Icao,
			DestTz:          f.Destination().FormatUtcOffset(f.ArrivalTime()),
			DepTime:         f.DepartureLocalTime().Format("15:04"),
			ArrTime:         f.ArrivalLocalTime().Format("15:04"),
			DurationMinutes: f.DurationMinutes(),
			DistanceKm:      math.Round(f.DistanceKm()),
			IsLast:          i == len(it.Flights)-1,
		}
		if i < len(it.Fare.LegPrices) {
			lp := it.Fare.LegPrices[i]
			lv.PriceAvailable = lp.Available
			lv.Price = lp.Price
			lv.IsConnectingPrice = lp.IsConnecting
		}
		if i < len(it.Layovers) {
			lv.HasLayoverAfter = true
			lv.LayoverMinutes = it.Layovers[i].DurationMinutes
		}
		legs[i] = lv
	}

	return ItineraryView{
		OriginName:           first.Origin().ShortName(),
		OriginIcao:           first.Origin().Icao,
		OriginTz:             first.Origin().FormatUtcOffset(first.DepartureTime()),
		DestName:             last.Destination().ShortName(),
		DestIcao:             last.Destination().Icao,
		DestTz:               last.Destination().FormatUtcOffset(last.ArrivalTime()),
		DepTime:              first.DepartureLocalTime().Format("15:04"),
		ArrTime:              last.ArrivalLocalTime().Format("15:04"),
		NextDayArrival:       it.NextDayArrival,
		TotalDurationMinutes: it.TotalDurationMinutes,
		TotalDistanceKm:      it.TotalDistanceKm,
		Stops:                it.Stops,
		StopNames:            strings.Join(stopNames, ", "),
		FlightCodes:          codes,
		TotalPrice:           it.Fare.TotalPrice,
		ReturnPrice:          it.Fare.ReturnPrice,
		FareComplete:         it.Fare.Complete,
		IsThroughFare:        it.Fare.IsThroughFare,
		MinFareApplied:       it.Fare.MinFareApplied,
		Legs:                 legs,
		RouteSVG:             renderRouteSVG(it.Flights),
	}
}

func renderRouteSVG(flights []*schedule.Flight) template.HTML {
	if len(flights) == 0 {
		return ""
	}
	points := make([]*schedule.Airport, 0, len(flights)+1)
	points = append(points, flights[0].Origin())
	for _, f := range flights {
		points = append(points, f.Destination())
	}

	minLat, maxLat := points[0].Lat, points[0].Lat
	minLon, maxLon := points[0].Lon, points[0].Lon
	for _, p := range points[1:] {
		if p.Lat < minLat {
			minLat = p.Lat
		}
		if p.Lat > maxLat {
			maxLat = p.Lat
		}
		if p.Lon < minLon {
			minLon = p.Lon
		}
		if p.Lon > maxLon {
			maxLon = p.Lon
		}
	}

	// Pad bounding box so short routes still look balanced
	dLat := math.Max(maxLat-minLat, 2.5)
	dLon := math.Max(maxLon-minLon, 4.0)
	midLat := (minLat + maxLat) / 2
	midLon := (minLon + maxLon) / 2
	// Account for longitude compression at European latitudes (~50°N)
	cosLat := math.Cos(midLat * math.Pi / 180.0)
	spanLat := dLat * 1.45
	spanLon := dLon * 1.45
	// Match 270x170 aspect ratio
	const w, h = 270.0, 170.0
	aspect := w / h
	if (spanLon*cosLat)/spanLat < aspect {
		spanLon = (spanLat * aspect) / cosLat
	} else {
		spanLat = (spanLon * cosLat) / aspect
	}

	proj := func(lat, lon float64) (float64, float64) {
		x := ((lon - (midLon - spanLon/2)) / spanLon) * w
		y := (1.0 - (lat-(midLat-spanLat/2))/spanLat) * h
		return x, y
	}

	var b strings.Builder
	b.WriteString(`<svg viewBox="0 0 270 170" xmlns="http://www.w3.org/2000/svg" role="img" aria-label="Streckenkarte">`)
	b.WriteString(`<rect width="270" height="170" rx="4" fill="#ebe2ce"/>`)

	// Subtle coordinate grid
	for _, g := range []float64{45, 90, 135, 180, 225} {
		fmt.Fprintf(&b, `<line x1="%.0f" y1="0" x2="%.0f" y2="170" stroke="#dfd3ba" stroke-width="1"/>`, g, g)
	}
	for _, g := range []float64{34, 68, 102, 136} {
		fmt.Fprintf(&b, `<line x1="0" y1="%.0f" x2="270" y2="%.0f" stroke="#dfd3ba" stroke-width="1"/>`, g, g)
	}

	// Draw legs
	for i := 0; i < len(points)-1; i++ {
		x1, y1 := proj(points[i].Lat, points[i].Lon)
		x2, y2 := proj(points[i+1].Lat, points[i+1].Lon)
		fmt.Fprintf(&b, `<line x1="%.1f" y1="%.1f" x2="%.1f" y2="%.1f" stroke="#a82828" stroke-width="2.4" stroke-linecap="round"/>`, x1, y1, x2, y2)
	}

	// Draw airport markers and labels
	for i, p := range points {
		x, y := proj(p.Lat, p.Lon)
		fill := "#c68b28"
		r := 4.0
		if i == 0 || i == len(points)-1 {
			fill = "#14273d"
			r = 5.0
		}
		fmt.Fprintf(&b, `<circle cx="%.1f" cy="%.1f" r="%.1f" fill="%s" stroke="#fffdf8" stroke-width="1.5"/>`, x, y, r, fill)

		anchor := "middle"
		dx := 0.0
		if x < 45 {
			anchor = "start"
			dx = 6
		} else if x > 225 {
			anchor = "end"
			dx = -6
		}
		dy := -9.0
		if y < 22 {
			dy = 15.0
		}
		fmt.Fprintf(&b, `<text x="%.1f" y="%.1f" text-anchor="%s" font-size="10" font-weight="700" fill="#14273d" font-family="sans-serif">%s</text>`,
			x+dx, y+dy, anchor, template.HTMLEscapeString(p.Name))
	}

	b.WriteString(`</svg>`)
	return template.HTML(b.String())
}

func formatDuration(mins int) string {
	if mins < 60 {
		return fmt.Sprintf("%d min", mins)
	}
	return fmt.Sprintf("%dh %02dm", mins/60, mins%60)
}

func formatRM(price float64) string {
	if price == math.Trunc(price) {
		return fmt.Sprintf("RM %.0f.–", price)
	}
	return strings.ReplaceAll(fmt.Sprintf("RM %.2f", price), ".", ",")
}

func formatInt(n int64) string {
	s := strconv.FormatInt(n, 10)
	if len(s) <= 3 {
		return s
	}
	var out []byte
	rem := len(s) % 3
	if rem > 0 {
		out = append(out, s[:rem]...)
	}
	for i := rem; i < len(s); i += 3 {
		if len(out) > 0 {
			out = append(out, '.')
		}
		out = append(out, s[i:i+3]...)
	}
	return string(out)
}

func formatGermanDate(t time.Time) string {
	weekdays := [...]string{"So", "Mo", "Di", "Mi", "Do", "Fr", "Sa"}
	months := [...]string{"", "Januar", "Februar", "März", "April", "Mai", "Juni", "Juli", "August", "September", "Oktober", "November", "Dezember"}
	return fmt.Sprintf("%s, %d. %s %d", weekdays[t.Weekday()], t.Day(), months[t.Month()], t.Year())
}

func seasonLabel(t time.Time) string {
	s := t.Format("2006-01-02")
	switch {
	case s <= "1936-04-04":
		return "Winterflugplan 1935/36"
	case s >= "1936-04-19" && s <= "1936-10-03":
		return "Sommerflugplan 1936 (Olympia)"
	case s >= "1936-10-04":
		return "Winterflugplan 1936/37"
	default:
		return "Übergangszeitraum"
	}
}
