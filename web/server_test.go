package web_test

import (
	"encoding/json"
	"flightplan/schedule"
	"flightplan/web"
	"net/http"
	"net/http/httptest"
	"os"
	"strings"
	"testing"
)

func setupTestServer(t *testing.T) *web.Server {
	t.Helper()
	fsys := os.DirFS("..")
	fs, err := schedule.NewFlightScheduleFromFS(fsys)
	if err != nil {
		t.Fatalf("failed to load schedule: %v", err)
	}
	srv, err := web.NewServer(fs, fsys)
	if err != nil {
		t.Fatalf("failed to create server: %v", err)
	}
	return srv
}

func TestWebEndpointsAndAllSeasons(t *testing.T) {
	srv := setupTestServer(t)
	router := srv.Router()

	// 1. Index page
	w := httptest.NewRecorder()
	req := httptest.NewRequest(http.MethodGet, "/", nil)
	router.ServeHTTP(w, req)
	if w.Code != http.StatusOK {
		t.Fatalf("GET / returned %d", w.Code)
	}
	body := w.Body.String()
	if !strings.Contains(body, "Reichsluftkursbuch") || !strings.Contains(body, "/static/htmx.min.js") {
		t.Fatalf("GET / missing expected title or htmx script")
	}

	// 2. Embedded static assets
	for _, asset := range []string{"/static/htmx.min.js", "/static/style.css"} {
		w := httptest.NewRecorder()
		router.ServeHTTP(w, httptest.NewRequest(http.MethodGet, asset, nil))
		if w.Code != http.StatusOK || w.Body.Len() < 100 {
			t.Fatalf("GET %s failed: code=%d len=%d", asset, w.Code, w.Body.Len())
		}
	}

	// 3. HTMX Search across all 3 timetable seasons
	cases := []struct {
		name     string
		url      string
		expected []string
	}{
		{
			name:     "Winter 1935/36 Berlin->London",
			url:      "/search?from=EDDI&to=EGCR&date=1935-11-18&maxStops=3",
			expected: []string{"EDDI", "EGCR", "RM", "<svg"},
		},
		{
			name:     "Summer 1936 Berlin->Stockholm",
			url:      "/search?from=EDDI&to=ESSB&date=1936-08-05&maxStops=2",
			expected: []string{"Stockholm", "ESSB", "RM 125", "<svg"},
		},
		{
			name:     "Summer 1936 Hamburg->Borkum island service",
			url:      "/search?from=EDDH&to=EDWR&date=1936-07-15&maxStops=3",
			expected: []string{"Hamburg", "Borkum", "RM"},
		},
		{
			name:     "Winter 1936/37 Berlin->Rom with return date",
			url:      "/search?from=EDDI&to=LIRU&date=1936-11-16&returnDate=1936-11-20&maxStops=2",
			expected: []string{"Rom", "RM 130", "Durchgangstarif", "Rückflug"},
		},
	}

	for _, tc := range cases {
		t.Run(tc.name, func(t *testing.T) {
			w := httptest.NewRecorder()
			req := httptest.NewRequest(http.MethodGet, tc.url, nil)
			req.Header.Set("HX-Request", "true")
			router.ServeHTTP(w, req)
			if w.Code != http.StatusOK {
				t.Fatalf("GET %s returned %d: %s", tc.url, w.Code, w.Body.String())
			}
			resp := w.Body.String()
			if strings.Contains(resp, "<!DOCTYPE html>") {
				t.Fatalf("HTMX partial should not include full HTML document")
			}
			for _, exp := range tc.expected {
				if !strings.Contains(resp, exp) {
					t.Errorf("GET %s response missing %q", tc.url, exp)
				}
			}
		})
	}

	// 4. Departures board
	w = httptest.NewRecorder()
	router.ServeHTTP(w, httptest.NewRequest(http.MethodGet, "/departures?airport=EDDI&date=1936-08-05", nil))
	if w.Code != http.StatusOK || !strings.Contains(w.Body.String(), "Tempelhof") {
		t.Fatalf("GET /departures failed: code=%d", w.Code)
	}

	// 5. Airports directory with search filter
	w = httptest.NewRecorder()
	router.ServeHTTP(w, httptest.NewRequest(http.MethodGet, "/airports?q=Borkum", nil))
	if w.Code != http.StatusOK || !strings.Contains(w.Body.String(), "EDWR") {
		t.Fatalf("GET /airports?q=Borkum failed: code=%d", w.Code)
	}

	// 6. JSON API & Health
	w = httptest.NewRecorder()
	router.ServeHTTP(w, httptest.NewRequest(http.MethodGet, "/api/search?from=EDDI&to=LIRU&date=1936-11-16", nil))
	if w.Code != http.StatusOK {
		t.Fatalf("GET /api/search failed: code=%d", w.Code)
	}
	var apiResp map[string]any
	if err := json.Unmarshal(w.Body.Bytes(), &apiResp); err != nil {
		t.Fatalf("invalid JSON from /api/search: %v", err)
	}
	if count, ok := apiResp["count"].(float64); !ok || count < 1 {
		t.Fatalf("expected >=1 itineraries from /api/search, got %v", apiResp["count"])
	}
}
