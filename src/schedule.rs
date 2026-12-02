use std::collections::{HashMap, VecDeque};

use crate::date::{days_to_unix, format_date, parse_date, unix_to_local_days, weekday_mon0};

const AIRPORTS_JSON: &str = include_str!("../data/airports.json");
const TIMEZONES_TSV: &str = include_str!("../data/timezones.tsv");
const ROUTES_W35: &str = include_str!("../data/routes/dlh_winter-1935.tsv");
const ROUTES_S36: &str = include_str!("../data/routes/dlh_summer-1936.tsv");
const ROUTES_W36: &str = include_str!("../data/routes/dlh_winter-1936.tsv");
const ROUTES_HINDENBURG: &str = include_str!("../data/routes/dzr_hindenburg-1936-1937.tsv");
const PRICES_W35: &str = include_str!("../data/prices/dlh_winter-1935.tsv");
const PRICES_S36: &str = include_str!("../data/prices/dlh_summer-1936.tsv");
const PRICES_W36: &str = include_str!("../data/prices/dlh_winter-1936.tsv");
const PRICES_HINDENBURG: &str = include_str!("../data/prices/dzr_hindenburg-1936-1937.tsv");

pub const MIN_CONNECTING_SECS: i64 = 10 * 60;
pub const MAX_CONNECTING_SECS: i64 = 1440 * 60;
const MAX_TOTAL_TRIP_SECS: i64 = 168 * 3600;

#[derive(Clone, Debug)]
pub struct AirportTimezone {
    pub valid_from: i64,
    pub valid_to: i64,
    pub utc_offset: i64,
}

#[derive(Clone, Debug)]
pub struct Airport {
    pub name: String,
    pub alt_names: Vec<String>,
    pub airport_name: String,
    pub lat: f64,
    pub lon: f64,
    pub icao: String,
    pub iata: String,
    pub country: String,
    pub time_zones: Vec<AirportTimezone>,
}

impl Airport {
    pub fn short_name(&self) -> String {
        if self.alt_names.is_empty() {
            self.name.clone()
        } else {
            format!("{}/{}", self.name, self.alt_names.join("/"))
        }
    }

    pub fn display_name(&self) -> String {
        let short = self.short_name();
        if !self.airport_name.is_empty() && self.airport_name != self.name {
            format!("{} ({})", short, self.airport_name)
        } else {
            short
        }
    }

    pub fn utc_offset(&self, unix_time: i64) -> i64 {
        for tz in &self.time_zones {
            if unix_time >= tz.valid_from && unix_time <= tz.valid_to {
                return tz.utc_offset;
            }
        }
        0
    }

    pub fn format_utc_offset(&self, unix_time: i64) -> String {
        let mut off = self.utc_offset(unix_time);
        let sign = if off < 0 {
            off = -off;
            "-"
        } else {
            "+"
        };
        let mut hours = off / 3600;
        let mut mins = (off % 3600) / 60;
        let secs = off % 60;
        if secs >= 30 {
            mins += 1;
            if mins == 60 {
                hours += 1;
                mins = 0;
            }
        }
        if mins == 0 {
            format!("UTC{}{}", sign, hours)
        } else {
            format!("UTC{}{}:{:02}", sign, hours, mins)
        }
    }
}

pub fn distance_km(a: &Airport, b: &Airport) -> f64 {
    const EARTH_RADIUS_KM: f64 = 6371.0;
    let lat1 = a.lat.to_radians();
    let lat2 = b.lat.to_radians();
    let d_lat = (b.lat - a.lat).to_radians();
    let d_lon = (b.lon - a.lon).to_radians();
    let h = (d_lat / 2.0).sin().powi(2) + lat1.cos() * lat2.cos() * (d_lon / 2.0).sin().powi(2);
    let c = 2.0 * h.sqrt().atan2((1.0 - h).sqrt());
    EARTH_RADIUS_KM * c
}

#[derive(Clone, Debug)]
pub struct RouteRule {
    pub carrier: &'static str,
    pub flight_number: String,
    pub origin_idx: usize,
    pub dest_idx: usize,
    pub dep_secs: i64,
    pub arr_secs: i64,
    pub duration_mins: Option<i64>,
    pub valid_from: i32,
    pub valid_to: i32,
    pub active_days: [bool; 7],
}

#[derive(Clone, Debug)]
pub struct Flight {
    pub carrier: &'static str,
    pub flight_number: String,
    pub origin_idx: usize,
    pub dest_idx: usize,
    pub dep_utc: i64,
    pub arr_utc: i64,
}

impl Flight {
    pub fn display_code(&self) -> String {
        format!("{} {}", self.carrier, self.flight_number)
    }

    pub fn duration_minutes(&self) -> i64 {
        (self.arr_utc - self.dep_utc) / 60
    }
}

#[derive(Clone, Debug)]
pub struct FareRule {
    pub origin_icao: String,
    pub dest_icao: String,
    pub price: f64,
    pub currency: String,
    pub valid_from: i64,
    pub valid_to: i64,
    pub is_connecting: bool,
}

#[derive(Clone, Debug)]
pub struct LegPrice {
    pub price: f64,
    pub is_connecting: bool,
    pub available: bool,
}

#[derive(Clone, Debug)]
pub struct FareQuote {
    pub total_price: f64,
    pub return_price: f64,
    pub is_through_fare: bool,
    pub complete: bool,
    pub min_fare_applied: bool,
    pub leg_prices: Vec<LegPrice>,
}

#[derive(Clone, Debug)]
pub struct Layover {
    pub airport_idx: usize,
    pub duration_minutes: i64,
}

#[derive(Clone, Debug)]
pub struct Itinerary {
    pub flights: Vec<Flight>,
    pub layovers: Vec<Layover>,
    pub total_duration_minutes: i64,
    pub total_distance_km: f64,
    pub stops: usize,
    pub fare: FareQuote,
    pub arrival_day_offset: i32,
}

#[derive(Clone, Debug)]
pub struct ScheduleStats {
    pub airport_count: usize,
    pub active_airport_count: usize,
    pub flight_count: usize,
    pub price_rule_count: usize,
    pub earliest_days: i32,
    pub latest_days: i32,
    pub earliest_date: String,
    pub latest_date: String,
}

pub struct FlightSchedule {
    pub airports: Vec<Airport>,
    pub airport_index: HashMap<String, usize>,
    pub active_airports: Vec<bool>,
    pub rules_from: Vec<Vec<RouteRule>>,
    pub rules_to: Vec<Vec<RouteRule>>,
    pub price_index: HashMap<String, Vec<FareRule>>,
    pub stats: ScheduleStats,
}

fn pair_key(a: &str, b: &str) -> String {
    if a < b {
        format!("{}-{}", a, b)
    } else {
        format!("{}-{}", b, a)
    }
}

impl FlightSchedule {
    pub fn load_embedded() -> Self {
        let mut airports = parse_airports_json(AIRPORTS_JSON);
        let mut airport_index = HashMap::with_capacity(airports.len());
        for (i, a) in airports.iter().enumerate() {
            airport_index.insert(a.icao.clone(), i);
        }

        // Load timezones
        for (idx, line) in TIMEZONES_TSV.lines().enumerate() {
            let line = line.trim();
            if idx == 0 || line.is_empty() {
                continue;
            }
            let cols: Vec<&str> = if line.contains('\t') {
                line.split('\t').collect()
            } else {
                line.split_whitespace().collect()
            };
            if cols.len() < 4 {
                continue;
            }
            if let (Some(&ai), Some(vf), Some(vt), Ok(off)) = (
                airport_index.get(cols[0].trim()),
                parse_date(cols[1]),
                parse_date(cols[2]),
                cols[3].trim().trim_start_matches('+').parse::<i64>(),
            ) {
                airports[ai].time_zones.push(AirportTimezone {
                    valid_from: days_to_unix(vf),
                    valid_to: days_to_unix(vt) + 86399,
                    utc_offset: off,
                });
            }
        }

        let n = airports.len();
        let mut rules_from: Vec<Vec<RouteRule>> = vec![Vec::new(); n];
        let mut rules_to: Vec<Vec<RouteRule>> = vec![Vec::new(); n];
        let mut active_airports = vec![false; n];
        let mut total_flights: usize = 0;
        let mut earliest_days = i32::MAX;
        let mut latest_days = i32::MIN;

        for (carrier, raw) in [
            ("DLH", ROUTES_W35),
            ("DLH", ROUTES_S36),
            ("DLH", ROUTES_W36),
            ("DZR", ROUTES_HINDENBURG),
        ] {
            for (idx, line) in raw.lines().enumerate() {
                let line = line.trim();
                if idx == 0 || line.is_empty() {
                    continue;
                }
                let cols: Vec<&str> = if line.contains('\t') {
                    line.split('\t').collect()
                } else {
                    line.split_whitespace().collect()
                };
                if cols.len() < 14 {
                    continue;
                }
                let Some(&o_idx) = airport_index.get(cols[1].trim()) else {
                    continue;
                };
                let Some(&d_idx) = airport_index.get(cols[2].trim()) else {
                    continue;
                };
                let (Some(vf), Some(vt)) = (parse_date(cols[5]), parse_date(cols[6])) else {
                    continue;
                };
                let dep_str = cols[3].trim();
                let arr_str = cols[4].trim();
                if dep_str.len() < 4 || arr_str.len() < 4 {
                    continue;
                }
                let dep_hh: i64 = dep_str[..2].parse().unwrap_or(0);
                let dep_mm: i64 = dep_str[2..4].parse().unwrap_or(0);
                let arr_hh: i64 = arr_str[..2].parse().unwrap_or(0);
                let arr_mm: i64 = arr_str[2..4].parse().unwrap_or(0);
                let duration_mins = cols.get(14).and_then(|s| s.trim().parse::<i64>().ok());

                let mut active_days = [false; 7];
                for wd in 0..7 {
                    active_days[wd] = cols[7 + wd].trim() == "1";
                }

                // Count operating flights for stats
                let mut count_for_rule = 0usize;
                for day in vf..=vt {
                    if active_days[weekday_mon0(day)] {
                        count_for_rule += 1;
                        if day < earliest_days {
                            earliest_days = day;
                        }
                        if day > latest_days {
                            latest_days = day;
                        }
                    }
                }
                if count_for_rule == 0 {
                    continue;
                }
                total_flights += count_for_rule;
                active_airports[o_idx] = true;
                active_airports[d_idx] = true;

                let rule = RouteRule {
                    carrier,
                    flight_number: cols[0].trim().to_string(),
                    origin_idx: o_idx,
                    dest_idx: d_idx,
                    dep_secs: dep_hh * 3600 + dep_mm * 60,
                    arr_secs: arr_hh * 3600 + arr_mm * 60,
                    duration_mins,
                    valid_from: vf,
                    valid_to: vt,
                    active_days,
                };
                rules_from[o_idx].push(rule.clone());
                rules_to[d_idx].push(rule);
            }
        }

        // Load prices
        let mut price_index: HashMap<String, Vec<FareRule>> = HashMap::new();
        let mut price_rule_count = 0usize;
        for raw in [PRICES_W35, PRICES_S36, PRICES_W36, PRICES_HINDENBURG] {
            for (idx, line) in raw.lines().enumerate() {
                let line = line.trim();
                if idx == 0 || line.is_empty() {
                    continue;
                }
                let cols: Vec<&str> = if line.contains('\t') {
                    line.split('\t').collect()
                } else {
                    line.split_whitespace().collect()
                };
                if cols.len() < 6 {
                    continue;
                }
                let mut rp = cols[0].trim().split('-');
                let (Some(o), Some(d), None) = (rp.next(), rp.next(), rp.next()) else {
                    continue;
                };
                let Ok(price) = cols[1].trim().parse::<f64>() else {
                    continue;
                };
                let (Some(vf), Some(vt)) = (parse_date(cols[3]), parse_date(cols[4])) else {
                    continue;
                };
                let rule = FareRule {
                    origin_icao: o.trim().to_string(),
                    dest_icao: d.trim().to_string(),
                    price,
                    currency: cols[2].trim().to_string(),
                    valid_from: days_to_unix(vf),
                    valid_to: days_to_unix(vt) + 86399,
                    is_connecting: cols[5].trim().eq_ignore_ascii_case("Y"),
                };
                price_index
                    .entry(pair_key(&rule.origin_icao, &rule.dest_icao))
                    .or_default()
                    .push(rule);
                price_rule_count += 1;
            }
        }

        let active_airport_count = active_airports.iter().filter(|&&b| b).count();
        let stats = ScheduleStats {
            airport_count: airports.len(),
            active_airport_count,
            flight_count: total_flights,
            price_rule_count,
            earliest_days,
            latest_days,
            earliest_date: format_date(earliest_days),
            latest_date: format_date(latest_days),
        };

        Self {
            airports,
            airport_index,
            active_airports,
            rules_from,
            rules_to,
            price_index,
            stats,
        }
    }

    pub fn get_airport_idx(&self, icao: &str) -> Option<usize> {
        self.airport_index.get(&icao.trim().to_uppercase()).copied()
    }

    fn instantiate_rule_on_day(&self, rule: &RouteRule, day: i32) -> Option<Flight> {
        if day < rule.valid_from || day > rule.valid_to {
            return None;
        }
        if !rule.active_days[weekday_mon0(day)] {
            return None;
        }
        let origin = &self.airports[rule.origin_idx];
        let dest = &self.airports[rule.dest_idx];
        let base_local = days_to_unix(day);
        let dep_local = base_local + rule.dep_secs;
        let dep_utc = dep_local - origin.utc_offset(dep_local);

        let arr_utc = if let Some(dur_mins) = rule.duration_mins {
            dep_utc + dur_mins * 60
        } else {
            let mut arr_local = base_local + rule.arr_secs;
            let mut arr = arr_local - dest.utc_offset(arr_local);
            if arr <= dep_utc {
                arr_local += 86400;
                arr = arr_local - dest.utc_offset(arr_local);
            }
            arr
        };

        Some(Flight {
            carrier: rule.carrier,
            flight_number: rule.flight_number.clone(),
            origin_idx: rule.origin_idx,
            dest_idx: rule.dest_idx,
            dep_utc,
            arr_utc,
        })
    }

    fn flights_from_in_window(&self, airport_idx: usize, min_utc: i64, max_utc: i64) -> Vec<Flight> {
        let min_day = (min_utc.div_euclid(86400) as i32) - 1;
        let max_day = (max_utc.div_euclid(86400) as i32) + 1;
        let mut out = Vec::new();
        for rule in &self.rules_from[airport_idx] {
            let start = min_day.max(rule.valid_from);
            let end = max_day.min(rule.valid_to);
            for day in start..=end {
                if let Some(f) = self.instantiate_rule_on_day(rule, day) {
                    if f.dep_utc >= min_utc && f.dep_utc <= max_utc {
                        out.push(f);
                    }
                }
            }
        }
        out.sort_by_key(|f| f.dep_utc);
        out
    }

    pub fn departures_on_date(&self, airport_idx: usize, day: i32) -> Vec<Flight> {
        let day_start_local = days_to_unix(day);
        let off = self.airports[airport_idx].utc_offset(day_start_local + 43200);
        self.flights_from_in_window(airport_idx, day_start_local - off, day_start_local - off + 86399)
    }

    pub fn arrivals_on_date(&self, airport_idx: usize, day: i32) -> Vec<Flight> {
        let day_start_local = days_to_unix(day);
        let off = self.airports[airport_idx].utc_offset(day_start_local + 43200);
        let min_utc = day_start_local - off;
        let max_utc = min_utc + 86399;

        let mut out = Vec::new();
        for rule in &self.rules_to[airport_idx] {
            let lookback = if rule.duration_mins.is_some() { 6 } else { 1 };
            let start = (day - lookback).max(rule.valid_from);
            let end = (day + 1).min(rule.valid_to);
            for d in start..=end {
                if let Some(f) = self.instantiate_rule_on_day(rule, d) {
                    if f.arr_utc >= min_utc && f.arr_utc <= max_utc {
                        out.push(f);
                    }
                }
            }
        }
        out.sort_by_key(|f| f.arr_utc);
        out
    }

    fn lookup_fare(&self, origin: &str, dest: &str, unix_time: i64, prefer_connecting: bool) -> Option<&FareRule> {
        let candidates = self.price_index.get(&pair_key(origin, dest))?;
        let mut best_std: Option<&FareRule> = None;
        let mut best_conn: Option<&FareRule> = None;

        for r in candidates {
            if unix_time < r.valid_from || unix_time > r.valid_to {
                continue;
            }
            let exact = r.origin_icao == origin && r.dest_icao == dest;
            if r.is_connecting {
                if best_conn.is_none()
                    || (exact
                        && !(best_conn.unwrap().origin_icao == origin
                            && best_conn.unwrap().dest_icao == dest))
                {
                    best_conn = Some(r);
                }
            } else if best_std.is_none()
                || (exact
                    && !(best_std.unwrap().origin_icao == origin
                        && best_std.unwrap().dest_icao == dest))
            {
                best_std = Some(r);
            }
        }

        if prefer_connecting && best_conn.is_some() {
            best_conn
        } else if best_std.is_some() {
            best_std
        } else {
            best_conn
        }
    }

    pub fn price_itinerary(&self, flights: &[Flight]) -> FareQuote {
        if flights.is_empty() {
            return FareQuote {
                total_price: 0.0,
                return_price: 0.0,
                is_through_fare: false,
                complete: false,
                min_fare_applied: false,
                leg_prices: Vec::new(),
            };
        }

        let dep_time = flights[0].dep_utc;
        let origin = &self.airports[flights[0].origin_idx].icao;
        let dest = &self.airports[flights.last().unwrap().dest_idx].icao;
        let is_multi_leg = flights.len() > 1;

        let mut leg_prices = Vec::with_capacity(flights.len());
        let mut leg_sum = 0.0;
        let mut all_priced = true;

        for f in flights {
            let o = &self.airports[f.origin_idx].icao;
            let d = &self.airports[f.dest_idx].icao;
            if let Some(rule) = self.lookup_fare(o, d, f.dep_utc, is_multi_leg) {
                leg_prices.push(LegPrice {
                    price: rule.price,
                    is_connecting: rule.is_connecting,
                    available: true,
                });
                leg_sum += rule.price;
            } else {
                leg_prices.push(LegPrice {
                    price: 0.0,
                    is_connecting: false,
                    available: false,
                });
                all_priced = false;
            }
        }

        if let Some(through) = self.lookup_fare(origin, dest, dep_time, false) {
            return FareQuote {
                total_price: through.price,
                return_price: (through.price * 1.8 * 100.0).round() / 100.0,
                is_through_fare: is_multi_leg,
                complete: true,
                min_fare_applied: false,
                leg_prices,
            };
        }

        if all_priced {
            let mut min_applied = false;
            if is_multi_leg && leg_sum < 12.0 {
                leg_sum = 12.0;
                min_applied = true;
            }
            let total = (leg_sum * 100.0).round() / 100.0;
            FareQuote {
                total_price: total,
                return_price: (total * 1.8 * 100.0).round() / 100.0,
                is_through_fare: false,
                complete: true,
                min_fare_applied: min_applied,
                leg_prices,
            }
        } else {
            FareQuote {
                total_price: (leg_sum * 100.0).round() / 100.0,
                return_price: 0.0,
                is_through_fare: false,
                complete: false,
                min_fare_applied: false,
                leg_prices,
            }
        }
    }

    pub fn search_connections(
        &self,
        origin_idx: usize,
        dest_idx: usize,
        day: i32,
        max_stops: usize,
        sort_by: &str,
    ) -> Vec<Itinerary> {
        let max_legs = max_stops.min(9) + 1;
        let first_legs = self.departures_on_date(origin_idx, day);

        struct State {
            airport_idx: usize,
            time: i64,
            first_dep: i64,
            first_id: usize,
            path: Vec<Flight>,
        }

        let mut found_paths: Vec<Vec<Flight>> = Vec::new();
        let mut queue: VecDeque<State> = VecDeque::new();
        let mut best_at_node: HashMap<(usize, usize, usize), i64> = HashMap::new();

        for (fid, f) in first_legs.into_iter().enumerate() {
            if f.dest_idx == dest_idx {
                found_paths.push(vec![f]);
            } else if max_legs > 1 {
                queue.push_back(State {
                    airport_idx: f.dest_idx,
                    time: f.arr_utc,
                    first_dep: f.dep_utc,
                    first_id: fid,
                    path: vec![f],
                });
            }
        }

        const MAX_EXPANDED: usize = 25_000;
        let mut expanded = 0usize;

        while let Some(curr) = queue.pop_front() {
            expanded += 1;
            if expanded > MAX_EXPANDED || curr.path.len() >= max_legs {
                continue;
            }

            let key = (curr.first_id, curr.airport_idx, curr.path.len());
            if let Some(&prev) = best_at_node.get(&key) {
                if curr.time > prev {
                    continue;
                }
            }
            best_at_node.insert(key, curr.time);

            let upper = (curr.time + MAX_CONNECTING_SECS).min(curr.first_dep + MAX_TOTAL_TRIP_SECS);
            let candidates = self.flights_from_in_window(
                curr.airport_idx,
                curr.time + MIN_CONNECTING_SECS,
                upper,
            );

            for f in candidates {
                if f.arr_utc - curr.first_dep > MAX_TOTAL_TRIP_SECS {
                    continue;
                }
                if f.dest_idx == origin_idx || curr.path.iter().any(|p| p.dest_idx == f.dest_idx) {
                    continue;
                }
                let mut new_path = Vec::with_capacity(curr.path.len() + 1);
                new_path.extend(curr.path.iter().cloned());
                new_path.push(f.clone());

                if f.dest_idx == dest_idx {
                    found_paths.push(new_path);
                } else if new_path.len() < max_legs {
                    queue.push_back(State {
                        airport_idx: f.dest_idx,
                        time: f.arr_utc,
                        first_dep: curr.first_dep,
                        first_id: curr.first_id,
                        path: new_path,
                    });
                }
            }
        }

        let mut raw: Vec<Itinerary> = found_paths
            .into_iter()
            .map(|p| self.build_itinerary(p))
            .collect();

        raw.sort_by(|a, b| {
            let a_dep = a.flights[0].dep_utc;
            let b_dep = b.flights[0].dep_utc;
            let a_arr = a.flights.last().unwrap().arr_utc;
            let b_arr = b.flights.last().unwrap().arr_utc;
            a_dep
                .cmp(&b_dep)
                .then(a_arr.cmp(&b_arr))
                .then(a.stops.cmp(&b.stops))
                .then(a.fare.total_price.total_cmp(&b.fare.total_price))
        });

        // Dominance pruning
        let mut filtered: Vec<Itinerary> = Vec::with_capacity(raw.len());
        for cand in raw {
            let c_dep = cand.flights[0].dep_utc;
            let c_arr = cand.flights.last().unwrap().arr_utc;
            let dominated = filtered.iter().any(|kept| {
                let k_dep = kept.flights[0].dep_utc;
                let k_arr = kept.flights.last().unwrap().arr_utc;
                (k_dep == c_dep && k_arr == c_arr)
                    || (k_dep >= c_dep && k_arr <= c_arr && kept.stops <= cand.stops)
            });
            if !dominated {
                filtered.push(cand);
            }
        }

        match sort_by {
            "duration" => filtered.sort_by(|a, b| {
                a.total_duration_minutes
                    .cmp(&b.total_duration_minutes)
                    .then(a.flights[0].dep_utc.cmp(&b.flights[0].dep_utc))
            }),
            "price" => filtered.sort_by(|a, b| {
                b.fare
                    .complete
                    .cmp(&a.fare.complete)
                    .then(a.fare.total_price.total_cmp(&b.fare.total_price))
                    .then(a.total_duration_minutes.cmp(&b.total_duration_minutes))
            }),
            "stops" => filtered.sort_by(|a, b| {
                a.stops
                    .cmp(&b.stops)
                    .then(a.total_duration_minutes.cmp(&b.total_duration_minutes))
            }),
            _ => filtered.sort_by(|a, b| {
                let a_arr = a.flights.last().unwrap().arr_utc;
                let b_arr = b.flights.last().unwrap().arr_utc;
                a_arr
                    .cmp(&b_arr)
                    .then(a.total_duration_minutes.cmp(&b.total_duration_minutes))
            }),
        }

        filtered.truncate(25);
        filtered
    }

    fn build_itinerary(&self, legs: Vec<Flight>) -> Itinerary {
        let first = &legs[0];
        let last = legs.last().unwrap();
        let mut layovers = Vec::with_capacity(legs.len().saturating_sub(1));
        let mut total_dist = 0.0;

        for (i, f) in legs.iter().enumerate() {
            total_dist += distance_km(&self.airports[f.origin_idx], &self.airports[f.dest_idx]);
            if i > 0 {
                let prev = &legs[i - 1];
                layovers.push(Layover {
                    airport_idx: f.origin_idx,
                    duration_minutes: (f.dep_utc - prev.arr_utc) / 60,
                });
            }
        }

        let dep_off = self.airports[first.origin_idx].utc_offset(first.dep_utc);
        let arr_off = self.airports[last.dest_idx].utc_offset(last.arr_utc);
        let arrival_day_offset =
            unix_to_local_days(last.arr_utc, arr_off) - unix_to_local_days(first.dep_utc, dep_off);
        let fare = self.price_itinerary(&legs);

        Itinerary {
            total_duration_minutes: (last.arr_utc - first.dep_utc) / 60,
            total_distance_km: total_dist.round(),
            stops: legs.len() - 1,
            layovers,
            fare,
            arrival_day_offset,
            flights: legs,
        }
    }
}

// --- Minimal, zero-dependency JSON parser for data/airports.json ---

struct JsonParser<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> JsonParser<'a> {
    fn new(s: &'a str) -> Self {
        Self {
            bytes: s.as_bytes(),
            pos: 0,
        }
    }

    fn skip_ws(&mut self) {
        while self.pos < self.bytes.len() && self.bytes[self.pos].is_ascii_whitespace() {
            self.pos += 1;
        }
    }

    fn peek(&mut self) -> Option<u8> {
        self.skip_ws();
        self.bytes.get(self.pos).copied()
    }

    fn expect(&mut self, ch: u8) -> bool {
        if self.peek() == Some(ch) {
            self.pos += 1;
            true
        } else {
            false
        }
    }

    fn parse_string(&mut self) -> Option<String> {
        if !self.expect(b'"') {
            return None;
        }
        let start = self.pos;
        let mut out = String::new();
        let mut seg_start = start;
        while self.pos < self.bytes.len() {
            let b = self.bytes[self.pos];
            if b == b'"' {
                out.push_str(std::str::from_utf8(&self.bytes[seg_start..self.pos]).ok()?);
                self.pos += 1;
                return Some(out);
            }
            if b == b'\\' {
                out.push_str(std::str::from_utf8(&self.bytes[seg_start..self.pos]).ok()?);
                self.pos += 1;
                if self.pos >= self.bytes.len() {
                    return None;
                }
                match self.bytes[self.pos] {
                    b'"' => out.push('"'),
                    b'\\' => out.push('\\'),
                    b'/' => out.push('/'),
                    b'n' => out.push('\n'),
                    b'r' => out.push('\r'),
                    b't' => out.push('\t'),
                    other => out.push(other as char),
                }
                self.pos += 1;
                seg_start = self.pos;
            } else {
                self.pos += 1;
            }
        }
        None
    }

    fn parse_f64(&mut self) -> Option<f64> {
        self.skip_ws();
        let start = self.pos;
        while self.pos < self.bytes.len() {
            let b = self.bytes[self.pos];
            if b.is_ascii_digit() || matches!(b, b'-' | b'+' | b'.' | b'e' | b'E') {
                self.pos += 1;
            } else {
                break;
            }
        }
        std::str::from_utf8(&self.bytes[start..self.pos])
            .ok()?
            .parse::<f64>()
            .ok()
    }

    fn parse_string_array(&mut self) -> Option<Vec<String>> {
        if !self.expect(b'[') {
            return None;
        }
        let mut arr = Vec::new();
        if self.expect(b']') {
            return Some(arr);
        }
        loop {
            arr.push(self.parse_string()?);
            if self.expect(b',') {
                continue;
            }
            self.expect(b']');
            break;
        }
        Some(arr)
    }

    fn parse_airport(&mut self) -> Option<Airport> {
        if !self.expect(b'{') {
            return None;
        }
        let mut a = Airport {
            name: String::new(),
            alt_names: Vec::new(),
            airport_name: String::new(),
            lat: 0.0,
            lon: 0.0,
            icao: String::new(),
            iata: String::new(),
            country: String::new(),
            time_zones: Vec::new(),
        };
        if self.expect(b'}') {
            return Some(a);
        }
        loop {
            let key = self.parse_string()?;
            if !self.expect(b':') {
                return None;
            }
            match key.as_str() {
                "name" => a.name = self.parse_string()?,
                "altNames" => a.alt_names = self.parse_string_array()?,
                "airportName" => a.airport_name = self.parse_string()?,
                "lat" => a.lat = self.parse_f64()?,
                "lon" => a.lon = self.parse_f64()?,
                "icao" => a.icao = self.parse_string()?,
                "iata" => a.iata = self.parse_string()?,
                "country" => a.country = self.parse_string()?,
                _ => {
                    // Skip unknown value
                    if self.peek() == Some(b'"') {
                        let _ = self.parse_string();
                    } else if self.peek() == Some(b'[') {
                        let _ = self.parse_string_array();
                    } else {
                        let _ = self.parse_f64();
                    }
                }
            }
            if self.expect(b',') {
                continue;
            }
            self.expect(b'}');
            break;
        }
        Some(a)
    }
}

fn parse_airports_json(s: &str) -> Vec<Airport> {
    let mut p = JsonParser::new(s);
    let mut out = Vec::new();
    if !p.expect(b'[') {
        return out;
    }
    if p.expect(b']') {
        return out;
    }
    while let Some(a) = p.parse_airport() {
        out.push(a);
        if p.expect(b',') {
            continue;
        }
        p.expect(b']');
        break;
    }
    out
}
