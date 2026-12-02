# Reichsluftkursbuch

**Live App: [https://jankammerath.github.io/Reichsluftkursbuch/](https://jankammerath.github.io/Reichsluftkursbuch/)**

Interactive flight search, airport timetable board, and historical Reichsmark (RM) fare calculator for Deutsche Lufthansa and LZ 129 Hindenburg (Deutsche Zeppelin-Reederei) flights between **1935-10-06** and **1937-05-03**. The term *Reichsluftkursbuch* describes the official German aviation timetable issued for scheduled routes and fares.

Built as a 100% static website powered by a zero-dependency **Rust WebAssembly** engine (`~95 KB` gzipped) with all timetable, airport, timezone, and fare data embedded directly in the `.wasm` module — no backend server required.

## Features

- **3 Historical Timetable Seasons + LZ 129 Hindenburg**: Winter 1935/36, Summer 1936 (Olympics), Winter 1936/37, and the 1936–1937 Hindenburg transatlantic airship schedule (**93,177** flights across **76** airports and **409** RM fare rules).
- **Multi-Leg Connection Search**: Finds direct and connecting itineraries (up to 9 stops) with historical 1935–1937 local timezones (including Amsterdam Time `UTC+0:20` and 1936 Summer Time), great-circle distances, and inline SVG route maps.
- **Historical RM Fare Pricing**: Calculates published through-fares (*Durchgangstarife*), discounted connecting leg fares, the RM 12.– multi-leg minimum, and the 20% return-flight discount (*Rückflug-Ermäßigung*).
- **Airport Departures & Arrivals Board**: View all scheduled departures and arrivals for any airport on any date.
- **Bilingual UI (EN / DE)**: Defaults to English and automatically switches to German when the browser locale is German (`de`, `de-DE`, `de-AT`, `de-CH`, etc.), with a manual toggle in the navigation bar.

## Screenshots

### Flight Search & Route Map
![Flight Search](screenshots/flights.png)

### Airport Departures & Arrivals Board
![Departures Board](screenshots/departures.png)

### Historic Airport Directory
![Airport Directory](screenshots/airports.png)

## Development & Local Preview

### Prerequisites
- Rust toolchain (`stable`) with the `wasm32-unknown-unknown` target:
  ```bash
  rustup target add wasm32-unknown-unknown
  ```

### Build & Test
```bash
# Run unit tests
cargo test

# Build release WebAssembly module into site/
./build-static.sh

# Preview locally
python3 -m http.server -d site 8080
```

Push to `main` to automatically test, build, and deploy `site/` to GitHub Pages via [`.github/workflows/deploy.yml`](.github/workflows/deploy.yml).

## Sources

- [Winter Flightplan 1935-1936](https://www.timetableimages.com/ttimages/dlh350.htm)
- [Summer Flightplan 1936 (Olympics)](https://www.timetableimages.com/ttimages/complete/dlh36.htm)
- [Winter Flightplan 1936-1937](https://www.timetableimages.com/ttimages/dlh3610.htm)
- [Hindenburg Flight Schedule 1936–1937](https://www.airships.net/hindenburg/flight-schedule/)

## License

- **Source Code** (`src/`, `site/`, `.github/`): Licensed under the **GNU General Public License v3.0 (GPL-3.0)** — see [LICENSE](LICENSE). You are free to use, study, share, and modify the software for educational or other purposes, provided derivative works remain open source under GPL-3.0 and preserve attribution and notices.
- **Curated Historical Data** (`data/`): Licensed under **Creative Commons Attribution-NonCommercial-ShareAlike 4.0 International (CC BY-NC-SA 4.0)** — free for educational, historical, and non-commercial reuse with attribution; commercial use is not permitted.
- **Archival Scans** (`raw-sources/`): Historical timetable scans from third-party archives (see Sources) included for historical verification and reference only.

## Disclaimer

This is digital restoration of historic aviation information without any political affiliation. The data and this application are for educational and historic research purposes. This project is not affiliated with any company that operates today.
