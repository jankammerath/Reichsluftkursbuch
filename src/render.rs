use std::collections::HashSet;
use std::fmt::Write;

use crate::date::{
    days_to_unix, format_date, format_german_date, parse_date, season_label, unix_to_local_hhmm,
    ymd_to_days,
};
use crate::schedule::{distance_km, Flight, FlightSchedule, Itinerary};

pub fn escape_html(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(c),
        }
    }
    out
}

pub fn format_duration(mins: i64) -> String {
    if mins < 60 {
        format!("{} min", mins)
    } else {
        format!("{}h {:02}m", mins / 60, mins % 60)
    }
}

pub fn format_rm(price: f64) -> String {
    if (price - price.trunc()).abs() < 1e-9 {
        format!("RM {:.0}.–", price)
    } else {
        format!("RM {:.2}", price).replace('.', ",")
    }
}

pub fn format_int(n: usize) -> String {
    let s = n.to_string();
    if s.len() <= 3 {
        return s;
    }
    let mut out = String::with_capacity(s.len() + s.len() / 3);
    let rem = s.len() % 3;
    if rem > 0 {
        out.push_str(&s[..rem]);
    }
    for i in (rem..s.len()).step_by(3) {
        if !out.is_empty() {
            out.push('.');
        }
        out.push_str(&s[i..i + 3]);
    }
    out
}

pub fn render_airport_options(sched: &FlightSchedule, selected_icao: &str) -> String {
    let mut out = String::with_capacity(4096);
    for (i, a) in sched.airports.iter().enumerate() {
        if !sched.active_airports[i] {
            continue;
        }
        let sel = if a.icao == selected_icao {
            " selected"
        } else {
            ""
        };
        let label = if !a.airport_name.is_empty() && a.airport_name != a.name {
            format!("{} ({}) [{}]", a.short_name(), a.airport_name, a.icao)
        } else {
            format!("{} [{}]", a.short_name(), a.icao)
        };
        let _ = write!(
            out,
            r#"<option value="{}"{}>{}</option>"#,
            escape_html(&a.icao),
            sel,
            escape_html(&label)
        );
    }
    out
}

pub fn render_init_json(sched: &FlightSchedule) -> String {
    let opts_from = render_airport_options(sched, "EDDI");
    let opts_to = render_airport_options(sched, "EGCR");
    format!(
        r#"{{"airportCount":{},"activeAirportCount":{},"flightCount":"{}","priceRuleCount":{},"earliestDate":"{}","latestDate":"{}","optionsFrom":"{}","optionsTo":"{}"}}"#,
        sched.stats.airport_count,
        sched.stats.active_airport_count,
        format_int(sched.stats.flight_count),
        sched.stats.price_rule_count,
        sched.stats.earliest_date,
        sched.stats.latest_date,
        escape_json(&opts_from),
        escape_json(&opts_to),
    )
}

fn escape_json(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            _ => out.push(c),
        }
    }
    out
}

pub fn render_search_html(
    sched: &FlightSchedule,
    from: &str,
    to: &str,
    date_str: &str,
    return_date_str: &str,
    max_stops: usize,
    sort_by: &str,
) -> String {
    let Some(o_idx) = sched.get_airport_idx(from) else {
        return r#"<div class="alert-error">Bitte wählen Sie gültige Abflug- und Zielflughäfen.</div>"#.to_string();
    };
    let Some(d_idx) = sched.get_airport_idx(to) else {
        return r#"<div class="alert-error">Bitte wählen Sie gültige Abflug- und Zielflughäfen.</div>"#.to_string();
    };
    if o_idx == d_idx {
        return r#"<div class="alert-error">Abflug- und Zielflughafen dürfen nicht identisch sein.</div>"#.to_string();
    }
    let Some(day) = parse_date(date_str) else {
        return r#"<div class="alert-error">Ungültiges Datum. Bitte verwenden Sie das Format JJJJ-MM-TT.</div>"#.to_string();
    };

    let origin = &sched.airports[o_idx];
    let dest = &sched.airports[d_idx];
    let outbound = sched.search_connections(o_idx, d_idx, day, max_stops, sort_by);

    let mut nearest_date: Option<String> = None;
    if outbound.is_empty() {
        for offset in 1..=7 {
            let cand = day + offset;
            if cand > sched.stats.latest_days {
                break;
            }
            if !sched
                .search_connections(o_idx, d_idx, cand, max_stops, sort_by)
                .is_empty()
            {
                nearest_date = Some(format_date(cand));
                break;
            }
        }
    }

    let mut return_itins: Vec<Itinerary> = Vec::new();
    let mut return_day: Option<i32> = None;
    let mut best_rt: Option<(f64, f64)> = None;
    if !return_date_str.is_empty() {
        if let Some(rd) = parse_date(return_date_str) {
            return_day = Some(rd);
            return_itins = sched.search_connections(d_idx, o_idx, rd, max_stops, sort_by);
            let best_out = outbound
                .iter()
                .filter(|it| it.fare.complete)
                .map(|it| it.fare.total_price)
                .reduce(f64::min);
            let best_ret = return_itins
                .iter()
                .filter(|it| it.fare.complete)
                .map(|it| it.fare.total_price)
                .reduce(f64::min);
            if let (Some(bo), Some(br)) = (best_out, best_ret) {
                let full = bo + br;
                let disc = ((bo + br * 0.8) * 100.0).round() / 100.0;
                best_rt = Some((disc, full));
            }
        }
    }

    let mut out = String::with_capacity(8192);
    let verb = if outbound.len() == 1 {
        "Verbindung"
    } else {
        "Verbindungen"
    };

    let _ = write!(
        out,
        r#"<div class="results-header"><div><h2 class="results-title">{} ({}) → {} ({})</h2><div class="results-meta">{} · {} · {} {} gefunden</div></div><div class="day-nav">"#,
        escape_html(&origin.short_name()),
        escape_html(&origin.icao),
        escape_html(&dest.short_name()),
        escape_html(&dest.icao),
        escape_html(&format_german_date(day)),
        season_label(day),
        outbound.len(),
        verb,
    );

    if day - 1 >= sched.stats.earliest_days {
        let prev = format_date(day - 1);
        let _ = write!(
            out,
            r#"<button type="button" class="btn-secondary" onclick="setDate('{}')">← {}</button>"#,
            prev, prev
        );
    }
    if day + 1 <= sched.stats.latest_days {
        let next = format_date(day + 1);
        let _ = write!(
            out,
            r#"<button type="button" class="btn-secondary" onclick="setDate('{}')">{} →</button>"#,
            next, next
        );
    }
    out.push_str("</div></div>");

    if let Some((disc, full)) = best_rt {
        let _ = write!(
            out,
            r#"<div class="return-banner"><div><strong>Hin- &amp; Rückflug-Ermäßigung (20% auf den Rückflug):</strong> Günstigste Kombination ab <strong class="mono">{}</strong> (statt {} bei Einzelbuchung)</div><div class="mono" style="font-size:0.82rem;">Hin: {} · Rück: {}</div></div>"#,
            format_rm(disc),
            format_rm(full),
            escape_html(date_str),
            escape_html(return_date_str),
        );
    }

    if outbound.is_empty() {
        let _ = write!(
            out,
            r#"<div class="card empty-state"><h3>Keine Verbindung am {}</h3><p>Für diese Strecke sind am gewählten Tag mit maximal {} Umstieg(en) keine Flüge im Flugplan verzeichnet (z. B. Sonn- oder Saisonpause).</p>"#,
            escape_html(&format_german_date(day)),
            max_stops
        );
        if let Some(nd) = nearest_date {
            let _ = write!(
                out,
                r#"<button type="button" class="btn-primary" style="margin-top:0.6rem;" onclick="setDate('{}')">Nächster Flugtag: {} anzeigen</button>"#,
                nd, nd
            );
        }
        out.push_str("</div>");
    } else {
        for it in &outbound {
            render_itinerary_card(&mut out, sched, it);
        }
    }

    if let Some(rd) = return_day {
        let rverb = if return_itins.len() == 1 {
            "Verbindung"
        } else {
            "Verbindungen"
        };
        let _ = write!(
            out,
            r#"<div class="results-header" style="margin-top: 2rem; padding-top: 1.25rem; border-top: 2px solid var(--border);"><div><h2 class="results-title">Rückflug: {} ({}) → {} ({})</h2><div class="results-meta">{} · {} {} gefunden</div></div></div>"#,
            escape_html(&dest.short_name()),
            escape_html(&dest.icao),
            escape_html(&origin.short_name()),
            escape_html(&origin.icao),
            escape_html(&format_german_date(rd)),
            return_itins.len(),
            rverb,
        );
        if return_itins.is_empty() {
            let _ = write!(
                out,
                r#"<div class="card empty-state"><h3>Keine Rückflug-Verbindung am {}</h3><p>Versuchen Sie ein benachbartes Datum oder erlauben Sie mehr Umstiege.</p></div>"#,
                escape_html(&format_german_date(rd))
            );
        } else {
            for it in &return_itins {
                render_itinerary_card(&mut out, sched, it);
            }
        }
    }

    out
}

fn render_itinerary_card(out: &mut String, sched: &FlightSchedule, it: &Itinerary) {
    let first = &it.flights[0];
    let last = it.flights.last().unwrap();
    let origin = &sched.airports[first.origin_idx];
    let dest = &sched.airports[last.dest_idx];

    let dep_time = unix_to_local_hhmm(first.dep_utc, origin.utc_offset(first.dep_utc));
    let arr_time = unix_to_local_hhmm(last.arr_utc, dest.utc_offset(last.arr_utc));
    let origin_tz = origin.format_utc_offset(first.dep_utc);
    let dest_tz = dest.format_utc_offset(last.arr_utc);

    let stop_names: Vec<String> = it
        .layovers
        .iter()
        .map(|l| sched.airports[l.airport_idx].short_name())
        .collect();

    let mut seen = HashSet::new();
    let mut codes = Vec::new();
    for f in &it.flights {
        let c = f.display_code();
        if seen.insert(c.clone()) {
            codes.push(c);
        }
    }

    let next_day_badge = if it.next_day_arrival {
        r#"<span class="next-day-badge">+1T</span>"#
    } else {
        ""
    };

    let _ = write!(
        out,
        r#"<article class="itin-card"><div class="itin-summary"><div class="itin-main"><div class="time-block"><div class="time-big mono">{}</div><div class="airport-code">{} <span class="mono" style="color:var(--muted);">{}</span></div><div class="tz-note mono">{}</div></div><div class="route-line-box"><div class="duration-label mono">{} · {:.0} km</div><div class="route-track"><span class="track-dot"></span>"#,
        dep_time,
        escape_html(&origin.short_name()),
        escape_html(&origin.icao),
        origin_tz,
        format_duration(it.total_duration_minutes),
        it.total_distance_km,
    );

    for (i, f) in it.flights.iter().enumerate() {
        out.push_str(r#"<span class="track-bar"></span>"#);
        if i + 1 < it.flights.len() {
            let stop_a = &sched.airports[f.dest_idx];
            let _ = write!(
                out,
                r#"<span class="track-dot stop" title="{}"></span>"#,
                escape_html(&stop_a.short_name())
            );
        }
    }
    out.push_str(r#"<span class="track-dot"></span></div><div class="stops-label">"#);

    match it.stops {
        0 => out.push_str(r#"<span class="badge-direct">Direktflug</span>"#),
        1 => {
            let _ = write!(
                out,
                r#"<span class="badge-stops">1 Umstieg ({})</span>"#,
                escape_html(&stop_names.join(", "))
            );
        }
        n => {
            let _ = write!(
                out,
                r#"<span class="badge-stops">{} Umstiege ({})</span>"#,
                n,
                escape_html(&stop_names.join(", "))
            );
        }
    }
    for c in &codes {
        let _ = write!(out, r#"<span class="flight-badge mono">{}</span>"#, escape_html(c));
    }

    let _ = write!(
        out,
        r#"</div></div><div class="time-block arr"><div class="time-big mono">{}{}</div><div class="airport-code">{} <span class="mono" style="color:var(--muted);">{}</span></div><div class="tz-note mono">{}</div></div></div><div class="price-box"><div>"#,
        arr_time,
        next_day_badge,
        escape_html(&dest.short_name()),
        escape_html(&dest.icao),
        dest_tz,
    );

    if it.fare.complete {
        let _ = write!(
            out,
            r#"<div class="price-main mono">{}</div><div class="price-sub mono">Hin &amp; Zurück: {}</div>"#,
            format_rm(it.fare.total_price),
            format_rm(it.fare.return_price),
        );
        if it.fare.is_through_fare {
            out.push_str(r#"<span class="price-tag">Durchgangstarif</span>"#);
        } else if it.fare.min_fare_applied {
            out.push_str(r#"<span class="price-tag">Mindesttarif 12 RM</span>"#);
        } else if it.stops > 0 {
            out.push_str(r#"<span class="price-tag">Summe Teilstrecken</span>"#);
        }
    } else if it.fare.total_price > 0.0 {
        let _ = write!(
            out,
            r#"<div class="price-main mono">ab {}*</div><div class="price-sub">zzgl. Auslands-Teilstrecke</div>"#,
            format_rm(it.fare.total_price)
        );
    } else {
        out.push_str(r#"<div class="price-main mono" style="font-size:1rem; color:var(--muted);">Auslandstarif</div><div class="price-sub">Kein RM-Tarif verzeichnet</div>"#);
    }

    let leg_word = if it.flights.len() == 1 {
        "Abschnitt"
    } else {
        "Abschnitte"
    };
    let _ = write!(
        out,
        r#"</div></div></div><details class="itin-details"><summary><span>Flugverlauf, Umstiege &amp; Streckenkarte anzeigen</span><span class="mono" style="font-size:0.75rem;">{} {} ▾</span></summary><div class="details-body"><div class="leg-list">"#,
        it.flights.len(),
        leg_word
    );

    for (i, f) in it.flights.iter().enumerate() {
        let fo = &sched.airports[f.origin_idx];
        let fd = &sched.airports[f.dest_idx];
        let f_dep = unix_to_local_hhmm(f.dep_utc, fo.utc_offset(f.dep_utc));
        let f_arr = unix_to_local_hhmm(f.arr_utc, fd.utc_offset(f.arr_utc));
        let f_dist = distance_km(fo, fd).round();
        let _ = write!(
            out,
            r#"<div class="leg-row"><div><div><span class="flight-badge mono">{}</span><span class="leg-times mono" style="margin-left:0.4rem;">{} → {}</span></div><div class="leg-route" style="margin-top:0.2rem;"><strong>{}</strong> ({}) → <strong>{}</strong> ({})</div><div class="leg-meta mono">Flugzeit {} · {:.0} km · {} → {}</div></div><div class="mono" style="text-align:right; font-size:0.84rem;">"#,
            escape_html(&f.display_code()),
            f_dep,
            f_arr,
            escape_html(&fo.display_name()),
            escape_html(&fo.icao),
            escape_html(&fd.display_name()),
            escape_html(&fd.icao),
            format_duration(f.duration_minutes()),
            f_dist,
            fo.format_utc_offset(f.dep_utc),
            fd.format_utc_offset(f.arr_utc),
        );
        if let Some(lp) = it.fare.leg_prices.get(i) {
            if lp.available {
                let _ = write!(
                    out,
                    r#"<strong style="color:var(--crimson);">{}</strong>"#,
                    format_rm(lp.price)
                );
                if lp.is_connecting {
                    out.push_str(r#"<div style="font-size:0.7rem; color:var(--muted);">Anschlusspreis</div>"#);
                }
            } else {
                out.push_str(r#"<span style="color:var(--muted); font-size:0.75rem;">Lokalwährung</span>"#);
            }
        }
        out.push_str("</div></div>");

        if let Some(lay) = it.layovers.get(i) {
            let _ = write!(
                out,
                r#"<div class="layover-row mono">⏱ Aufenthalt in <strong>{}</strong>: {}</div>"#,
                escape_html(&sched.airports[lay.airport_idx].short_name()),
                format_duration(lay.duration_minutes)
            );
        }
    }

    let svg = render_route_svg(sched, &it.flights);
    let _ = write!(
        out,
        r#"</div><div class="map-box">{}<div class="map-caption">Streckenverlauf (Luftlinie {:.0} km)</div></div></div></details></article>"#,
        svg, it.total_distance_km
    );
}

fn render_route_svg(sched: &FlightSchedule, flights: &[Flight]) -> String {
    if flights.is_empty() {
        return String::new();
    }
    let mut points = Vec::with_capacity(flights.len() + 1);
    points.push(&sched.airports[flights[0].origin_idx]);
    for f in flights {
        points.push(&sched.airports[f.dest_idx]);
    }

    let mut min_lat = points[0].lat;
    let mut max_lat = points[0].lat;
    let mut min_lon = points[0].lon;
    let mut max_lon = points[0].lon;
    for p in &points[1..] {
        min_lat = min_lat.min(p.lat);
        max_lat = max_lat.max(p.lat);
        min_lon = min_lon.min(p.lon);
        max_lon = max_lon.max(p.lon);
    }

    let d_lat = (max_lat - min_lat).max(2.5);
    let d_lon = (max_lon - min_lon).max(4.0);
    let mid_lat = (min_lat + max_lat) / 2.0;
    let mid_lon = (min_lon + max_lon) / 2.0;
    let cos_lat = mid_lat.to_radians().cos();
    let mut span_lat = d_lat * 1.45;
    let mut span_lon = d_lon * 1.45;
    const W: f64 = 270.0;
    const H: f64 = 170.0;
    let aspect = W / H;
    if (span_lon * cos_lat) / span_lat < aspect {
        span_lon = (span_lat * aspect) / cos_lat;
    } else {
        span_lat = (span_lon * cos_lat) / aspect;
    }

    let proj = |lat: f64, lon: f64| -> (f64, f64) {
        let x = ((lon - (mid_lon - span_lon / 2.0)) / span_lon) * W;
        let y = (1.0 - (lat - (mid_lat - span_lat / 2.0)) / span_lat) * H;
        (x, y)
    };

    let mut b = String::with_capacity(1024);
    b.push_str(r##"<svg viewBox="0 0 270 170" xmlns="http://www.w3.org/2000/svg" role="img" aria-label="Streckenkarte"><rect width="270" height="170" rx="4" fill="#ebe2ce"/>"##);
    for g in [45.0, 90.0, 135.0, 180.0, 225.0] {
        let _ = write!(
            b,
            r##"<line x1="{:.0}" y1="0" x2="{:.0}" y2="170" stroke="#dfd3ba" stroke-width="1"/>"##,
            g, g
        );
    }
    for g in [34.0, 68.0, 102.0, 136.0] {
        let _ = write!(
            b,
            r##"<line x1="0" y1="{:.0}" x2="270" y2="{:.0}" stroke="#dfd3ba" stroke-width="1"/>"##,
            g, g
        );
    }

    for i in 0..points.len() - 1 {
        let (x1, y1) = proj(points[i].lat, points[i].lon);
        let (x2, y2) = proj(points[i + 1].lat, points[i + 1].lon);
        let _ = write!(
            b,
            r##"<line x1="{:.1}" y1="{:.1}" x2="{:.1}" y2="{:.1}" stroke="#a82828" stroke-width="2.4" stroke-linecap="round"/>"##,
            x1, y1, x2, y2
        );
    }

    for (i, p) in points.iter().enumerate() {
        let (x, y) = proj(p.lat, p.lon);
        let (fill, r) = if i == 0 || i + 1 == points.len() {
            ("#14273d", 5.0)
        } else {
            ("#c68b28", 4.0)
        };
        let _ = write!(
            b,
            r##"<circle cx="{:.1}" cy="{:.1}" r="{:.1}" fill="{}" stroke="#fffdf8" stroke-width="1.5"/>"##,
            x, y, r, fill
        );
        let (anchor, dx) = if x < 45.0 {
            ("start", 6.0)
        } else if x > 225.0 {
            ("end", -6.0)
        } else {
            ("middle", 0.0)
        };
        let dy = if y < 22.0 { 15.0 } else { -9.0 };
        let _ = write!(
            b,
            r##"<text x="{:.1}" y="{:.1}" text-anchor="{}" font-size="10" font-weight="700" fill="#14273d" font-family="sans-serif">{}</text>"##,
            x + dx,
            y + dy,
            anchor,
            escape_html(&p.name)
        );
    }

    b.push_str("</svg>");
    b
}

pub fn render_departures_html(sched: &FlightSchedule, icao: &str, date_str: &str) -> String {
    let ai = sched
        .get_airport_idx(icao)
        .or_else(|| sched.get_airport_idx("EDDI"))
        .unwrap_or(0);
    let day = parse_date(date_str).unwrap_or_else(|| ymd_to_days(1936, 8, 5));
    let clean_date = format_date(day);
    let airport = &sched.airports[ai];
    let deps = sched.departures_on_date(ai, day);
    let arrs = sched.arrivals_on_date(ai, day);
    let local_tz = airport.format_utc_offset(days_to_unix(day) + 43200);

    let mut out = String::with_capacity(8192);
    let _ = write!(
        out,
        r#"<div class="card"><form onsubmit="event.preventDefault(); loadDepartures();" style="display:flex; flex-wrap:wrap; gap:0.75rem; align-items:end;"><div class="field" style="flex:1; min-width:220px;"><label for="dep-airport">Flughafen</label><select name="airport" id="dep-airport" onchange="loadDepartures()">{}</select></div><div class="field" style="width:180px;"><label for="dep-date">Datum</label><input type="date" name="date" id="dep-date" value="{}" min="{}" max="{}" onchange="loadDepartures()"></div><button type="submit" class="btn-primary">Aktualisieren</button></form></div>"#,
        render_airport_options(sched, &airport.icao),
        clean_date,
        sched.stats.earliest_date,
        sched.stats.latest_date,
    );

    let _ = write!(
        out,
        r#"<div class="results-header"><div><h2 class="results-title">Flugtafel: {} ({})</h2><div class="results-meta">{} · Ortszeit <span class="mono">{}</span> · {} Abflüge, {} Ankünfte</div></div></div>"#,
        escape_html(&airport.display_name()),
        escape_html(&airport.icao),
        escape_html(&format_german_date(day)),
        local_tz,
        deps.len(),
        arrs.len(),
    );

    // Departures table
    let _ = write!(
        out,
        r#"<div class="card"><h3 style="margin-top:0; color:var(--navy);">Abflüge ({})</h3>"#,
        deps.len()
    );
    if deps.is_empty() {
        out.push_str(r#"<p style="color:var(--muted);">Keine planmäßigen Abflüge an diesem Tag.</p>"#);
    } else {
        out.push_str(r#"<div class="table-wrap"><table class="timetable"><thead><tr><th>Abflug</th><th>Strecke</th><th>Ziel</th><th>Ankunft (Ortszeit)</th><th>Dauer</th><th>Entfernung</th><th></th></tr></thead><tbody>"#);
        for f in &deps {
            let fo = &sched.airports[f.origin_idx];
            let fd = &sched.airports[f.dest_idx];
            let dep_t = unix_to_local_hhmm(f.dep_utc, fo.utc_offset(f.dep_utc));
            let arr_t = unix_to_local_hhmm(f.arr_utc, fd.utc_offset(f.arr_utc));
            let _ = write!(
                out,
                r#"<tr><td class="mono"><strong>{}</strong></td><td><span class="flight-badge mono">{}</span></td><td><strong>{}</strong> <span class="mono" style="color:var(--muted);">{}</span></td><td class="mono">{}</td><td class="mono">{}</td><td class="mono">{:.0} km</td><td><button type="button" class="pill-btn" onclick="quickSearch('{}','{}','{}')">Verbindung</button></td></tr>"#,
                dep_t,
                escape_html(&f.display_code()),
                escape_html(&fd.short_name()),
                escape_html(&fd.icao),
                arr_t,
                format_duration(f.duration_minutes()),
                distance_km(fo, fd).round(),
                escape_html(&fo.icao),
                escape_html(&fd.icao),
                clean_date,
            );
        }
        out.push_str("</tbody></table></div>");
    }
    out.push_str("</div>");

    // Arrivals table
    let _ = write!(
        out,
        r#"<div class="card"><h3 style="margin-top:0; color:var(--navy);">Ankünfte ({})</h3>"#,
        arrs.len()
    );
    if arrs.is_empty() {
        out.push_str(r#"<p style="color:var(--muted);">Keine planmäßigen Ankünfte an diesem Tag.</p>"#);
    } else {
        out.push_str(r#"<div class="table-wrap"><table class="timetable"><thead><tr><th>Ankunft</th><th>Strecke</th><th>Herkunft</th><th>Abflug (Ortszeit)</th><th>Dauer</th><th>Entfernung</th></tr></thead><tbody>"#);
        for f in &arrs {
            let fo = &sched.airports[f.origin_idx];
            let fd = &sched.airports[f.dest_idx];
            let dep_t = unix_to_local_hhmm(f.dep_utc, fo.utc_offset(f.dep_utc));
            let arr_t = unix_to_local_hhmm(f.arr_utc, fd.utc_offset(f.arr_utc));
            let _ = write!(
                out,
                r#"<tr><td class="mono"><strong>{}</strong></td><td><span class="flight-badge mono">{}</span></td><td><strong>{}</strong> <span class="mono" style="color:var(--muted);">{}</span></td><td class="mono">{}</td><td class="mono">{}</td><td class="mono">{:.0} km</td></tr>"#,
                arr_t,
                escape_html(&f.display_code()),
                escape_html(&fo.short_name()),
                escape_html(&fo.icao),
                dep_t,
                format_duration(f.duration_minutes()),
                distance_km(fo, fd).round(),
            );
        }
        out.push_str("</tbody></table></div>");
    }
    out.push_str("</div>");
    out
}

pub fn render_airports_table_rows(sched: &FlightSchedule, query: &str) -> String {
    let q_lower = query.trim().to_lowercase();
    let winter_probe = days_to_unix(ymd_to_days(1936, 11, 16)) + 43200;
    let summer_probe = days_to_unix(ymd_to_days(1936, 8, 5)) + 43200;

    let mut rows = String::with_capacity(8192);
    let mut count = 0usize;
    for a in &sched.airports {
        if !q_lower.is_empty() {
            let hay = format!(
                "{} {} {} {} {} {}",
                a.name,
                a.alt_names.join(" "),
                a.airport_name,
                a.icao,
                a.iata,
                a.country
            )
            .to_lowercase();
            if !hay.contains(&q_lower) {
                continue;
            }
        }
        count += 1;
        let alt = if a.alt_names.is_empty() {
            String::new()
        } else {
            format!(
                r#"<div style="font-size:0.76rem; color:var(--muted);">{}</div>"#,
                escape_html(&a.alt_names.join(", "))
            )
        };
        let ap_name = if a.airport_name.is_empty() {
            "–".to_string()
        } else {
            escape_html(&a.airport_name)
        };
        let iata_part = if a.iata.is_empty() {
            String::new()
        } else {
            format!(" / {}", escape_html(&a.iata))
        };
        let _ = write!(
            rows,
            r#"<tr><td><strong>{}</strong>{}</td><td>{}</td><td class="mono"><strong>{}</strong>{}</td><td class="mono" style="text-transform:uppercase;">{}</td><td class="mono">{}</td><td class="mono">{}</td><td class="mono" style="font-size:0.78rem; color:var(--muted);">{:.3}, {:.3}</td><td><button type="button" class="pill-btn" onclick="openDepartures('{}','1936-08-05')">Abflugtafel</button></td></tr>"#,
            escape_html(&a.name),
            alt,
            ap_name,
            escape_html(&a.icao),
            iata_part,
            escape_html(&a.country),
            a.format_utc_offset(winter_probe),
            a.format_utc_offset(summer_probe),
            a.lat,
            a.lon,
            escape_html(&a.icao),
        );
    }

    format!("<!--COUNT:{}-->{}", count, rows)
}
