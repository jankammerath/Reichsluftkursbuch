pub mod date;
pub mod render;
pub mod schedule;

use std::collections::HashMap;
use std::sync::OnceLock;

use crate::schedule::FlightSchedule;

static SCHEDULE: OnceLock<FlightSchedule> = OnceLock::new();

fn get_schedule() -> &'static FlightSchedule {
    SCHEDULE.get_or_init(FlightSchedule::load_embedded)
}

fn parse_query(qs: &str) -> HashMap<String, String> {
    let mut map = HashMap::new();
    for pair in qs.split('&') {
        if pair.is_empty() {
            continue;
        }
        if let Some((k, v)) = pair.split_once('=') {
            map.insert(percent_decode(k), percent_decode(v));
        } else {
            map.insert(percent_decode(pair), String::new());
        }
    }
    map
}

fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'+' {
            out.push(b' ');
            i += 1;
        } else if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(hex) = std::str::from_utf8(&bytes[i + 1..i + 3]) {
                if let Ok(val) = u8::from_str_radix(hex, 16) {
                    out.push(val);
                    i += 3;
                    continue;
                }
            }
            out.push(bytes[i]);
            i += 1;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Packs a newly allocated UTF-8 string as `(ptr << 32) | len` so JS can read and `dealloc` it.
fn return_string(s: String) -> u64 {
    let bytes = s.into_bytes().into_boxed_slice();
    let len = bytes.len() as u64;
    let ptr = Box::into_raw(bytes) as *mut u8 as u64;
    (ptr << 32) | len
}

unsafe fn read_str<'a>(ptr: *const u8, len: usize) -> &'a str {
    if ptr.is_null() || len == 0 {
        return "";
    }
    let slice = std::slice::from_raw_parts(ptr, len);
    std::str::from_utf8(slice).unwrap_or("")
}

#[no_mangle]
pub extern "C" fn alloc(len: usize) -> *mut u8 {
    let mut buf = Vec::<u8>::with_capacity(len);
    let ptr = buf.as_mut_ptr();
    std::mem::forget(buf);
    ptr
}

#[no_mangle]
pub unsafe extern "C" fn dealloc(ptr: *mut u8, len: usize) {
    if !ptr.is_null() && len > 0 {
        let _ = Vec::from_raw_parts(ptr, len, len);
    }
}

#[no_mangle]
pub extern "C" fn init_json() -> u64 {
    let sched = get_schedule();
    return_string(render::render_init_json(sched))
}

#[no_mangle]
pub unsafe extern "C" fn search_html(ptr: *const u8, len: usize) -> u64 {
    let qs = read_str(ptr, len);
    let params = parse_query(qs);
    let from = params.get("from").map(|s| s.as_str()).unwrap_or("EDDI");
    let to = params.get("to").map(|s| s.as_str()).unwrap_or("EGCR");
    let date = params.get("date").map(|s| s.as_str()).unwrap_or("1936-08-05");
    let return_date = params.get("returnDate").map(|s| s.as_str()).unwrap_or("");
    let max_stops = params
        .get("maxStops")
        .and_then(|s| s.parse::<usize>().ok())
        .unwrap_or(2);
    let sort = params.get("sort").map(|s| s.as_str()).unwrap_or("arrival");

    let html = render::render_search_html(get_schedule(), from, to, date, return_date, max_stops, sort);
    return_string(html)
}

#[no_mangle]
pub unsafe extern "C" fn departures_html(ptr: *const u8, len: usize) -> u64 {
    let qs = read_str(ptr, len);
    let params = parse_query(qs);
    let airport = params.get("airport").map(|s| s.as_str()).unwrap_or("EDDI");
    let date = params.get("date").map(|s| s.as_str()).unwrap_or("1936-08-05");
    let html = render::render_departures_html(get_schedule(), airport, date);
    return_string(html)
}

#[no_mangle]
pub unsafe extern "C" fn airports_rows_html(ptr: *const u8, len: usize) -> u64 {
    let q = read_str(ptr, len);
    let html = render::render_airports_table_rows(get_schedule(), q);
    return_string(html)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::date::parse_date;

    #[test]
    fn test_embedded_stats() {
        let s = get_schedule();
        assert_eq!(s.stats.airport_count, 73);
        assert_eq!(s.stats.active_airport_count, 72);
        assert_eq!(s.stats.flight_count, 93_135);
        assert_eq!(s.stats.price_rule_count, 401);
        assert_eq!(s.stats.earliest_date, "1935-10-06");
        assert_eq!(s.stats.latest_date, "1937-04-03");
    }

    #[test]
    fn test_all_three_seasons_and_fares() {
        let s = get_schedule();

        // Winter 1935/36: Berlin -> London
        let html = render::render_search_html(s, "EDDI", "EGCR", "1935-11-18", "", 3, "arrival");
        assert!(html.contains("DLH 1"));
        assert!(html.contains("<svg"));

        // Summer 1936: Berlin -> Stockholm (RM 125)
        let html = render::render_search_html(s, "EDDI", "ESSB", "1936-08-05", "", 2, "arrival");
        assert!(html.contains("Stockholm"));
        assert!(html.contains("RM 125"));

        // Summer 1936: Hamburg -> Borkum island service
        let html = render::render_search_html(s, "EDDH", "EDWR", "1936-07-15", "", 3, "arrival");
        assert!(html.contains("Borkum"));
        assert!(html.contains("RM"));

        // Winter 1936/37: Berlin -> Rom with return date (RM 130 Durchgangstarif)
        let html =
            render::render_search_html(s, "EDDI", "LIRU", "1936-11-16", "1936-11-20", 2, "arrival");
        assert!(html.contains("Rom"));
        assert!(html.contains("RM 130"));
        assert!(html.contains("Durchgangstarif"));
        assert!(html.contains("Rückflug"));
    }

    #[test]
    fn test_westbound_timezone_crossing_duration() {
        // Winter 1936 Route 18: EDDL (UTC+1) -> EBBR (UTC+0), 15:25 -> 15:15 = 50 minutes (not 24h!)
        let s = get_schedule();
        let o = s.get_airport_idx("EDDL").unwrap();
        let d = s.get_airport_idx("EBBR").unwrap();
        let itins = s.search_connections(o, d, parse_date("1936-11-16").unwrap(), 0, "arrival");
        assert!(!itins.is_empty());
        assert_eq!(itins[0].total_duration_minutes, 50);
    }

    #[test]
    fn test_departures_and_airports() {
        let s = get_schedule();
        let dep_html = render::render_departures_html(s, "EDDI", "1936-08-05");
        assert!(dep_html.contains("Tempelhof"));
        assert!(dep_html.contains("Abflüge"));

        let ap_html = render::render_airports_table_rows(s, "Borkum");
        assert!(ap_html.contains("EDWR"));
        assert!(ap_html.contains("<!--COUNT:1-->"));
    }
}
