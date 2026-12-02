/// Exact proleptic Gregorian calendar conversions (Howard Hinnant's algorithm).
/// Days are counted relative to 1970-01-01 (so 1935-1937 dates are negative).

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lang {
    En,
    De,
}

impl Lang {
    pub fn from_code(s: &str) -> Self {
        let lower = s.trim().to_ascii_lowercase();
        if lower == "de" || lower.starts_with("de-") || lower.starts_with("de_") {
            Lang::De
        } else {
            Lang::En
        }
    }
}

pub fn ymd_to_days(y: i32, m: u32, d: u32) -> i32 {
    let y = y - if m <= 2 { 1 } else { 0 };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = (y - era * 400) as u32; // [0, 399]
    let m_adj = if m > 2 { m - 3 } else { m + 9 }; // [0, 11]
    let doy = (153 * m_adj + 2) / 5 + d - 1; // [0, 365]
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy; // [0, 146096]
    era * 146097 + doe as i32 - 719468
}

pub fn days_to_ymd(z: i32) -> (i32, u32, u32) {
    let z = z + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = (z - era * 146097) as u32; // [0, 146096]
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365; // [0, 399]
    let y = yoe as i32 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100); // [0, 365]
    let mp = (5 * doy + 2) / 153; // [0, 11]
    let d = doy - (153 * mp + 2) / 5 + 1; // [1, 31]
    let m = if mp < 10 { mp + 3 } else { mp - 9 }; // [1, 12]
    let y = y + if m <= 2 { 1 } else { 0 };
    (y, m, d)
}

pub fn parse_date(s: &str) -> Option<i32> {
    let s = s.trim();
    let mut parts = s.split('-');
    let y: i32 = parts.next()?.parse().ok()?;
    let m: u32 = parts.next()?.parse().ok()?;
    let d: u32 = parts.next()?.parse().ok()?;
    if parts.next().is_some() || !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return None;
    }
    Some(ymd_to_days(y, m, d))
}

pub fn format_date(days: i32) -> String {
    let (y, m, d) = days_to_ymd(days);
    format!("{:04}-{:02}-{:02}", y, m, d)
}

/// Returns weekday index: 0 = Monday, 1 = Tuesday, ..., 6 = Sunday.
/// 1970-01-01 was a Thursday (index 3).
pub fn weekday_mon0(days: i32) -> usize {
    (days + 3).rem_euclid(7) as usize
}

pub fn days_to_unix(days: i32) -> i64 {
    (days as i64) * 86400
}

pub fn unix_to_local_days(unix_secs: i64, offset_secs: i64) -> i32 {
    (unix_secs + offset_secs).div_euclid(86400) as i32
}

pub fn unix_to_local_hhmm(unix_secs: i64, offset_secs: i64) -> String {
    let sec_of_day = (unix_secs + offset_secs).rem_euclid(86400);
    let hh = sec_of_day / 3600;
    let mm = (sec_of_day % 3600) / 60;
    format!("{:02}:{:02}", hh, mm)
}

pub fn format_display_date(days: i32, lang: Lang) -> String {
    let (y, m, d) = days_to_ymd(days);
    let wd_idx = weekday_mon0(days);
    match lang {
        Lang::De => {
            const WEEKDAYS: [&str; 7] = ["Mo", "Di", "Mi", "Do", "Fr", "Sa", "So"];
            const MONTHS: [&str; 13] = [
                "",
                "Januar",
                "Februar",
                "März",
                "April",
                "Mai",
                "Juni",
                "Juli",
                "August",
                "September",
                "Oktober",
                "November",
                "Dezember",
            ];
            format!("{}, {}. {} {}", WEEKDAYS[wd_idx], d, MONTHS[m as usize], y)
        }
        Lang::En => {
            const WEEKDAYS: [&str; 7] = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
            const MONTHS: [&str; 13] = [
                "",
                "January",
                "February",
                "March",
                "April",
                "May",
                "June",
                "July",
                "August",
                "September",
                "October",
                "November",
                "December",
            ];
            format!("{}, {} {} {}", WEEKDAYS[wd_idx], d, MONTHS[m as usize], y)
        }
    }
}

pub fn season_label(days: i32, lang: Lang) -> &'static str {
    let w35_end = ymd_to_days(1936, 4, 4);
    let s36_start = ymd_to_days(1936, 4, 19);
    let s36_end = ymd_to_days(1936, 10, 3);
    let w36_start = ymd_to_days(1936, 10, 4);
    let w36_end = ymd_to_days(1937, 4, 3);
    match lang {
        Lang::De => {
            if days <= w35_end {
                "Winterflugplan 1935/36"
            } else if days >= s36_start && days <= s36_end {
                "Sommerflugplan 1936 (Olympia)"
            } else if days >= w36_start && days <= w36_end {
                "Winterflugplan 1936/37"
            } else if days > w36_end {
                "Frühjahr 1937 (Zeppelin)"
            } else {
                "Übergangszeitraum"
            }
        }
        Lang::En => {
            if days <= w35_end {
                "Winter Timetable 1935/36"
            } else if days >= s36_start && days <= s36_end {
                "Summer Timetable 1936 (Olympics)"
            } else if days >= w36_start && days <= w36_end {
                "Winter Timetable 1936/37"
            } else if days > w36_end {
                "Spring 1937 (Zeppelin)"
            } else {
                "Transition Period"
            }
        }
    }
}
