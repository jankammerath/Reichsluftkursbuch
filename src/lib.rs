pub mod date;
pub mod map1936;
pub mod render;
pub mod schedule;

use std::collections::HashMap;
use std::sync::OnceLock;

use crate::date::Lang;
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
        .unwrap_or(9);
    let sort = params.get("sort").map(|s| s.as_str()).unwrap_or("duration");
    let lang = Lang::from_code(params.get("lang").map(|s| s.as_str()).unwrap_or("en"));

    let html = render::render_search_html(
        get_schedule(),
        from,
        to,
        date,
        return_date,
        max_stops,
        sort,
        lang,
    );
    return_string(html)
}

#[no_mangle]
pub unsafe extern "C" fn departures_html(ptr: *const u8, len: usize) -> u64 {
    let qs = read_str(ptr, len);
    let params = parse_query(qs);
    let airport = params.get("airport").map(|s| s.as_str()).unwrap_or("EDDI");
    let date = params.get("date").map(|s| s.as_str()).unwrap_or("1936-08-05");
    let lang = Lang::from_code(params.get("lang").map(|s| s.as_str()).unwrap_or("en"));
    let html = render::render_departures_html(get_schedule(), airport, date, lang);
    return_string(html)
}

#[no_mangle]
pub unsafe extern "C" fn airports_rows_html(ptr: *const u8, len: usize) -> u64 {
    let qs = read_str(ptr, len);
    let params = parse_query(qs);
    let q = params.get("q").map(|s| s.as_str()).unwrap_or("");
    let lang = Lang::from_code(params.get("lang").map(|s| s.as_str()).unwrap_or("en"));
    let html = render::render_airports_table_rows(get_schedule(), q, lang);
    return_string(html)
}

#[no_mangle]
pub unsafe extern "C" fn network_map_html(ptr: *const u8, len: usize) -> u64 {
    let qs = read_str(ptr, len);
    let params = parse_query(qs);
    let selected = params.get("selected").map(|s| s.as_str()).unwrap_or("");
    let date = params.get("date").map(|s| s.as_str()).unwrap_or("1936-08-05");
    let view = params.get("view").map(|s| s.as_str()).unwrap_or("europe");
    let lang = Lang::from_code(params.get("lang").map(|s| s.as_str()).unwrap_or("en"));
    let html = render::render_network_map_html(get_schedule(), selected, date, view, lang);
    return_string(html)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::date::parse_date;

    #[test]
    fn test_embedded_stats() {
        let s = get_schedule();
        assert_eq!(s.stats.airport_count, 76);
        assert_eq!(s.stats.active_airport_count, 75);
        assert_eq!(s.stats.flight_count, 93_177);
        assert_eq!(s.stats.price_rule_count, 409);
        assert_eq!(s.stats.earliest_date, "1935-10-06");
        assert_eq!(s.stats.latest_date, "1937-05-03");
    }

    #[test]
    fn test_hindenburg_transatlantic_and_connections() {
        let s = get_schedule();
        // Direct Hindenburg Frankfurt -> Lakehurst (Aug 5, 1936, 75h56m)
        let html = render::render_search_html(
            s,
            "EDDF",
            "KNEL",
            "1936-08-05",
            "",
            0,
            "arrival",
            Lang::En,
        );
        assert!(html.contains("DZR LZ129"));
        assert!(html.contains("75h 56m"));
        assert!(html.contains("RM 1000"));
        assert!(html.contains("+3d"));

        // Connecting Berlin -> Frankfurt (DLH) -> Lakehurst (DZR LZ129)
        let conn = render::render_search_html(
            s,
            "EDDI",
            "KNEL",
            "1936-08-05",
            "",
            2,
            "arrival",
            Lang::En,
        );
        assert!(conn.contains("DZR LZ129"));
        assert!(conn.contains("DLH"));

        // Frankfurt -> Rio de Janeiro (July 20, 1936, RM 1500)
        let rio = render::render_search_html(
            s,
            "EDDF",
            "SBSC",
            "1936-07-20",
            "",
            0,
            "arrival",
            Lang::De,
        );
        assert!(rio.contains("DZR LZ129"));
        assert!(rio.contains("RM 1500"));
        assert!(rio.contains("+4T"));
    }

    #[test]
    fn test_all_three_seasons_en_and_de() {
        let s = get_schedule();

        // English default
        let html_en = render::render_search_html(
            s,
            "EDDI",
            "LIRU",
            "1936-11-16",
            "1936-11-20",
            2,
            "arrival",
            Lang::En,
        );
        assert!(html_en.contains("Through fare"));
        assert!(html_en.contains("Return flight"));
        assert!(html_en.contains("RM 130"));
        assert!(html_en.contains("in today&#39;s money"));
        assert!(html_en.contains("<svg"));

        // German
        let html_de = render::render_search_html(
            s,
            "EDDI",
            "LIRU",
            "1936-11-16",
            "1936-11-20",
            2,
            "arrival",
            Lang::De,
        );
        assert!(html_de.contains("Durchgangstarif"));
        assert!(html_de.contains("Rückflug"));
        assert!(html_de.contains("RM 130"));
        assert!(html_de.contains("in heutiger Kaufkraft"));

        // Summer 1936 Berlin -> Stockholm
        let html_s36 =
            render::render_search_html(s, "EDDI", "ESSB", "1936-08-05", "", 2, "arrival", Lang::En);
        assert!(html_s36.contains("Stockholm"));
        assert!(html_s36.contains("RM 125"));
    }

    #[test]
    fn test_westbound_timezone_crossing_duration() {
        let s = get_schedule();
        let o = s.get_airport_idx("EDDL").unwrap();
        let d = s.get_airport_idx("EBBR").unwrap();
        let itins = s.search_connections(o, d, parse_date("1936-11-16").unwrap(), 0, "arrival");
        assert!(!itins.is_empty());
        assert_eq!(itins[0].total_duration_minutes, 50);
    }

    #[test]
    fn test_departures_and_airports_i18n() {
        let s = get_schedule();
        let dep_en = render::render_departures_html(s, "EDDI", "1936-08-05", Lang::En);
        assert!(dep_en.contains("Flight Board"));
        assert!(dep_en.contains("Departures"));

        let dep_de = render::render_departures_html(s, "EDDI", "1936-08-05", Lang::De);
        assert!(dep_de.contains("Flugtafel"));
        assert!(dep_de.contains("Abflüge"));

        let ap_en = render::render_airports_table_rows(s, "Borkum", Lang::En);
        assert!(ap_en.contains("EDWR"));
        assert!(ap_en.contains("Departures"));
        assert!(ap_en.contains("<!--COUNT:1-->"));
    }

    #[test]
    fn test_network_map_interactive() {
        let s = get_schedule();
        let eu = render::render_network_map_html(s, "EDDF", "1936-08-05", "europe", Lang::En);
        assert!(eu.contains("selectMapAirport('EDDF')"));
        assert!(eu.contains("Frankfurt (Rhein-Main)"));
        assert!(eu.contains("DZR LZ129"));
        assert!(eu.contains("Lakehurst"));

        let atl = render::render_network_map_html(s, "KNEL", "1936-08-05", "atlantic", Lang::De);
        assert!(atl.contains("Transatlantik (Zeppelin)"));
        assert!(atl.contains("Lakehurst"));
    }

    #[test]
    fn test_lang_detection_codes() {
        assert_eq!(Lang::from_code("en"), Lang::En);
        assert_eq!(Lang::from_code("en-US"), Lang::En);
        assert_eq!(Lang::from_code("fr-FR"), Lang::En);
        assert_eq!(Lang::from_code("de"), Lang::De);
        assert_eq!(Lang::from_code("de-DE"), Lang::De);
        assert_eq!(Lang::from_code("de-AT"), Lang::De);
        assert_eq!(Lang::from_code("de-CH"), Lang::De);
    }
}
