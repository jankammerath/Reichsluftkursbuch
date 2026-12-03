use std::collections::HashSet;
use std::fmt::Write;

use crate::date::{
    days_to_unix, format_date, format_display_date, parse_date, season_label, unix_to_local_hhmm,
    ymd_to_days, Lang,
};
use crate::map1936::BASEMAP_1936;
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

/// Historical purchasing power conversion (Deutsche Bundesbank, 1936 RM -> modern EUR & USD).
const RM_1936_TO_EUR: f64 = 5.30;
const EUR_TO_USD: f64 = 1.08;

pub fn format_modern_tooltip(rm: f64, lang: Lang) -> String {
    let eur = (rm * RM_1936_TO_EUR).round() as i64;
    let usd = (rm * RM_1936_TO_EUR * EUR_TO_USD).round() as i64;
    let eur_s = format_thousands(eur, lang);
    let usd_s = format_thousands(usd, lang);
    match lang {
        Lang::En => format!("€ {} ($ {}) in today's money", eur_s, usd_s),
        Lang::De => format!("€ {} ($ {}) in heutiger Kaufkraft", eur_s, usd_s),
    }
}

fn format_thousands(n: i64, lang: Lang) -> String {
    let neg = n < 0;
    let s = n.abs().to_string();
    let sep = match lang {
        Lang::De => '.',
        Lang::En => ',',
    };
    let mut out = String::with_capacity(s.len() + s.len() / 3 + 1);
    if neg {
        out.push('-');
    }
    let rem = s.len() % 3;
    if rem > 0 {
        out.push_str(&s[..rem]);
    }
    for i in (rem..s.len()).step_by(3) {
        if !out.is_empty() && !(neg && out.len() == 1) {
            out.push(sep);
        }
        out.push_str(&s[i..i + 3]);
    }
    out
}

pub fn format_rm_with_tooltip(price: f64, lang: Lang) -> String {
    let label = format_rm(price, lang);
    let tip = escape_html(&format_modern_tooltip(price, lang));
    format!(
        r#"<span class="price-tip" tabindex="0" title="{}" data-tooltip="{}">{}</span>"#,
        tip, tip, label
    )
}

pub fn format_rm(price: f64, lang: Lang) -> String {
    if (price - price.trunc()).abs() < 1e-9 {
        format!("RM {:.0}.–", price)
    } else {
        let s = format!("RM {:.2}", price);
        match lang {
            Lang::De => s.replace('.', ","),
            Lang::En => s,
        }
    }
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
        r#"{{"airportCount":{},"activeAirportCount":{},"flightCount":{},"priceRuleCount":{},"earliestDate":"{}","latestDate":"{}","optionsFrom":"{}","optionsTo":"{}"}}"#,
        sched.stats.airport_count,
        sched.stats.active_airport_count,
        sched.stats.flight_count,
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
    lang: Lang,
) -> String {
    let Some(o_idx) = sched.get_airport_idx(from) else {
        return format!(
            r#"<div class="alert-error">{}</div>"#,
            match lang {
                Lang::De => "Bitte wählen Sie gültige Abflug- und Zielflughäfen.",
                Lang::En => "Please select valid origin and destination airports.",
            }
        );
    };
    let Some(d_idx) = sched.get_airport_idx(to) else {
        return format!(
            r#"<div class="alert-error">{}</div>"#,
            match lang {
                Lang::De => "Bitte wählen Sie gültige Abflug- und Zielflughäfen.",
                Lang::En => "Please select valid origin and destination airports.",
            }
        );
    };
    if o_idx == d_idx {
        return format!(
            r#"<div class="alert-error">{}</div>"#,
            match lang {
                Lang::De => "Abflug- und Zielflughafen dürfen nicht identisch sein.",
                Lang::En => "Origin and destination airports cannot be the same.",
            }
        );
    }
    let Some(day) = parse_date(date_str) else {
        return format!(
            r#"<div class="alert-error">{}</div>"#,
            match lang {
                Lang::De => "Ungültiges Datum. Bitte verwenden Sie das Format JJJJ-MM-TT.",
                Lang::En => "Invalid date. Please use YYYY-MM-DD format.",
            }
        );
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
    let is_round_trip = return_day.is_some();
    let _ = write!(
        out,
        r#"<div id="selection-bar" class="selection-bar" hidden></div><div id="itinerary-overview" hidden></div><div id="search-results-list" data-roundtrip="{}">"#,
        if is_round_trip { "true" } else { "false" }
    );
    let count_label = match (lang, outbound.len()) {
        (Lang::De, 1) => "1 Verbindung gefunden".to_string(),
        (Lang::De, n) => format!("{} Verbindungen gefunden", n),
        (Lang::En, 1) => "1 connection found".to_string(),
        (Lang::En, n) => format!("{} connections found", n),
    };

    let _ = write!(
        out,
        r#"<div class="results-header"><div><h2 class="results-title">{} ({}) → {} ({})</h2><div class="results-meta">{} · {} · {}</div></div><div class="day-nav">"#,
        escape_html(&origin.short_name()),
        escape_html(&origin.icao),
        escape_html(&dest.short_name()),
        escape_html(&dest.icao),
        escape_html(&format_display_date(day, lang)),
        season_label(day, lang),
        count_label,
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
        match lang {
            Lang::De => {
                let _ = write!(
                    out,
                    r#"<div class="return-banner"><div><strong>Hin- &amp; Rückflug-Ermäßigung (20% auf den Rückflug):</strong> Günstigste Kombination ab <strong class="mono">{}</strong> (statt {} bei Einzelbuchung)</div><div class="mono" style="font-size:0.82rem;">Hin: {} · Rück: {}</div></div>"#,
                    format_rm_with_tooltip(disc, lang),
                    format_rm_with_tooltip(full, lang),
                    escape_html(date_str),
                    escape_html(return_date_str),
                );
            }
            Lang::En => {
                let _ = write!(
                    out,
                    r#"<div class="return-banner"><div><strong>Round-Trip Discount (20% off return leg):</strong> Lowest combination from <strong class="mono">{}</strong> (instead of {} booked separately)</div><div class="mono" style="font-size:0.82rem;">Out: {} · Return: {}</div></div>"#,
                    format_rm_with_tooltip(disc, lang),
                    format_rm_with_tooltip(full, lang),
                    escape_html(date_str),
                    escape_html(return_date_str),
                );
            }
        }
    }

    if outbound.is_empty() {
        match lang {
            Lang::De => {
                let _ = write!(
                    out,
                    r#"<div class="card empty-state"><h3>Keine Verbindung am {}</h3><p>Für diese Strecke sind am gewählten Tag mit maximal {} Stopp(s) keine Flüge im Flugplan verzeichnet (z. B. Sonn- oder Saisonpause).</p>"#,
                    escape_html(&format_display_date(day, lang)),
                    max_stops
                );
                if let Some(nd) = nearest_date {
                    let _ = write!(
                        out,
                        r#"<button type="button" class="btn-primary" style="margin-top:0.6rem;" onclick="setDate('{}')">Nächster Flugtag: {} anzeigen</button>"#,
                        nd, nd
                    );
                }
            }
            Lang::En => {
                let _ = write!(
                    out,
                    r#"<div class="card empty-state"><h3>No connections on {}</h3><p>No flights are scheduled for this route on the selected date with at most {} stop(s) (e.g. Sunday or seasonal break).</p>"#,
                    escape_html(&format_display_date(day, lang)),
                    max_stops
                );
                if let Some(nd) = nearest_date {
                    let _ = write!(
                        out,
                        r#"<button type="button" class="btn-primary" style="margin-top:0.6rem;" onclick="setDate('{}')">Show next operating day: {}</button>"#,
                        nd, nd
                    );
                }
            }
        }
        out.push_str("</div>");
    } else {
        for (idx, it) in outbound.iter().enumerate() {
            render_itinerary_card(&mut out, sched, it, "outbound", idx, date_str, lang);
        }
    }

    if let Some(rd) = return_day {
        let (ret_prefix, rcount_label) = match (lang, return_itins.len()) {
            (Lang::De, 1) => ("Rückflug", "1 Verbindung gefunden".to_string()),
            (Lang::De, n) => ("Rückflug", format!("{} Verbindungen gefunden", n)),
            (Lang::En, 1) => ("Return flight", "1 connection found".to_string()),
            (Lang::En, n) => ("Return flight", format!("{} connections found", n)),
        };
        let _ = write!(
            out,
            r#"<div id="return-section" class="results-header" style="margin-top: 2rem; padding-top: 1.25rem; border-top: 2px solid var(--border);"><div><h2 class="results-title">{}: {} ({}) → {} ({})</h2><div class="results-meta">{} · {}</div></div><div class="day-nav">"#,
            ret_prefix,
            escape_html(&dest.short_name()),
            escape_html(&dest.icao),
            escape_html(&origin.short_name()),
            escape_html(&origin.icao),
            escape_html(&format_display_date(rd, lang)),
            rcount_label,
        );
        if rd - 1 >= day && rd - 1 >= sched.stats.earliest_days {
            let prev = format_date(rd - 1);
            let _ = write!(
                out,
                r#"<button type="button" class="btn-secondary" onclick="setReturnDate('{}')">← {}</button>"#,
                prev, prev
            );
        }
        if rd + 1 <= sched.stats.latest_days {
            let next = format_date(rd + 1);
            let _ = write!(
                out,
                r#"<button type="button" class="btn-secondary" onclick="setReturnDate('{}')">{} →</button>"#,
                next, next
            );
        }
        out.push_str("</div></div>");
        if return_itins.is_empty() {
            match lang {
                Lang::De => {
                    let _ = write!(
                        out,
                        r#"<div class="card empty-state"><h3>Keine Rückflug-Verbindung am {}</h3><p>Versuchen Sie ein benachbartes Datum oder erlauben Sie mehr Stopps.</p></div>"#,
                        escape_html(&format_display_date(rd, lang))
                    );
                }
                Lang::En => {
                    let _ = write!(
                        out,
                        r#"<div class="card empty-state"><h3>No return connections on {}</h3><p>Try an adjacent date or allow more stops.</p></div>"#,
                        escape_html(&format_display_date(rd, lang))
                    );
                }
            }
        } else {
            for (idx, it) in return_itins.iter().enumerate() {
                render_itinerary_card(&mut out, sched, it, "return", idx, return_date_str, lang);
            }
        }
    }

    out.push_str("</div>");
    out
}

fn render_itinerary_card(
    out: &mut String,
    sched: &FlightSchedule,
    it: &Itinerary,
    role: &str,
    idx: usize,
    date_str: &str,
    lang: Lang,
) {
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

    let next_day_badge = if it.arrival_day_offset > 0 {
        let suffix = match lang {
            Lang::De => "T",
            Lang::En => "d",
        };
        format!(
            r#"<span class="next-day-badge">+{}{}</span>"#,
            it.arrival_day_offset, suffix
        )
    } else {
        String::new()
    };

    let _ = write!(
        out,
        r#"<article class="itin-card" data-role="{}" data-idx="{}" data-date="{}" data-price="{:.2}" data-complete="{}" data-dist="{:.0}" data-dur="{}" data-route="{} ({}) → {} ({})"><div class="itin-summary"><div class="itin-main"><div class="time-block"><div class="time-big mono">{}</div><div class="airport-code">{} <span class="mono" style="color:var(--muted);">{}</span></div><div class="tz-note mono">{}</div></div><div class="route-line-box"><div class="duration-label mono">{} · {:.0} km</div><div class="route-track"><span class="track-dot"></span>"#,
        role,
        idx,
        escape_html(date_str),
        it.fare.total_price,
        if it.fare.complete { "1" } else { "0" },
        it.total_distance_km,
        it.total_duration_minutes,
        escape_html(&origin.short_name()),
        escape_html(&origin.icao),
        escape_html(&dest.short_name()),
        escape_html(&dest.icao),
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

    match (lang, it.stops) {
        (Lang::De, 0) => out.push_str(r#"<span class="badge-direct">Direktflug</span>"#),
        (Lang::En, 0) => out.push_str(r#"<span class="badge-direct">Direct flight</span>"#),
        (Lang::De, 1) => {
            let _ = write!(
                out,
                r#"<span class="badge-stops">1 Stopp ({})</span>"#,
                escape_html(&stop_names.join(", "))
            );
        }
        (Lang::En, 1) => {
            let _ = write!(
                out,
                r#"<span class="badge-stops">1 stop ({})</span>"#,
                escape_html(&stop_names.join(", "))
            );
        }
        (Lang::De, n) => {
            let _ = write!(
                out,
                r#"<span class="badge-stops">{} Stopps ({})</span>"#,
                n,
                escape_html(&stop_names.join(", "))
            );
        }
        (Lang::En, n) => {
            let _ = write!(
                out,
                r#"<span class="badge-stops">{} stops ({})</span>"#,
                n,
                escape_html(&stop_names.join(", "))
            );
        }
    }
    for c in &codes {
        let extra = if c.starts_with("DZR") { " zeppelin" } else { "" };
        let _ = write!(
            out,
            r#"<span class="flight-badge{} mono">{}</span>"#,
            extra,
            escape_html(c)
        );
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
        let rt_label = match lang {
            Lang::De => "Hin &amp; Zurück",
            Lang::En => "Round trip",
        };
        let _ = write!(
            out,
            r#"<div class="price-main mono">{}</div><div class="price-sub mono">{}: {}</div>"#,
            format_rm_with_tooltip(it.fare.total_price, lang),
            rt_label,
            format_rm_with_tooltip(it.fare.return_price, lang),
        );
        if it.fare.is_through_fare {
            let tag = match lang {
                Lang::De => "Durchgangstarif",
                Lang::En => "Through fare",
            };
            let _ = write!(out, r#"<span class="price-tag">{}</span>"#, tag);
        } else if it.fare.min_fare_applied {
            let tag = match lang {
                Lang::De => "Mindesttarif 12 RM",
                Lang::En => "Min. fare 12 RM",
            };
            let _ = write!(out, r#"<span class="price-tag">{}</span>"#, tag);
        }
    } else if it.fare.total_price > 0.0 {
        let (from_lbl, excl_lbl) = match lang {
            Lang::De => ("ab", "zzgl. Auslands-Teilstrecke"),
            Lang::En => ("from", "excl. foreign segment"),
        };
        let _ = write!(
            out,
            r#"<div class="price-main mono">{} {}*</div><div class="price-sub">{}</div>"#,
            from_lbl,
            format_rm_with_tooltip(it.fare.total_price, lang),
            excl_lbl
        );
    } else {
        let (title, sub) = match lang {
            Lang::De => ("Auslandstarif", "Kein RM-Tarif verzeichnet"),
            Lang::En => ("Foreign fare", "No RM fare published"),
        };
        let _ = write!(
            out,
            r#"<div class="price-main mono" style="font-size:1rem; color:var(--muted);">{}</div><div class="price-sub">{}</div>"#,
            title, sub
        );
    }

    let select_lbl = match lang {
        Lang::De => "Auswählen",
        Lang::En => "Select",
    };
    let _ = write!(
        out,
        r#"<div class="select-wrap"><button type="button" class="btn-select" onclick="selectItinerary('{}', {})">{}</button></div>"#,
        role, idx, select_lbl
    );

    let (details_title, leg_word) = match (lang, it.flights.len()) {
        (Lang::De, 1) => ("Flugverlauf, Stopps &amp; Streckenkarte anzeigen", "Abschnitt"),
        (Lang::De, _) => ("Flugverlauf, Stopps &amp; Streckenkarte anzeigen", "Abschnitte"),
        (Lang::En, 1) => ("Show flight legs, layovers &amp; route map", "leg"),
        (Lang::En, _) => ("Show flight legs, layovers &amp; route map", "legs"),
    };
    let _ = write!(
        out,
        r#"</div></div></div><details class="itin-details"><summary><span>{}</span><span class="mono" style="font-size:0.75rem;">{} {} ▾</span></summary><div class="details-body"><div class="leg-list">"#,
        details_title,
        it.flights.len(),
        leg_word
    );

    let (flight_time_lbl, conn_fare_lbl, local_curr_lbl, layover_lbl) = match lang {
        Lang::De => ("Flugzeit", "Anschlusspreis", "Lokalwährung", "Aufenthalt in"),
        Lang::En => ("Flight time", "Connecting fare", "Local currency", "Layover in"),
    };

    for (i, f) in it.flights.iter().enumerate() {
        let fo = &sched.airports[f.origin_idx];
        let fd = &sched.airports[f.dest_idx];
        let f_dep = unix_to_local_hhmm(f.dep_utc, fo.utc_offset(f.dep_utc));
        let f_arr = unix_to_local_hhmm(f.arr_utc, fd.utc_offset(f.arr_utc));
        let f_dist = distance_km(fo, fd).round();
        let leg_extra = if f.carrier == "DZR" { " zeppelin" } else { "" };
        let _ = write!(
            out,
            r#"<div class="leg-row"><div><div><span class="flight-badge{} mono">{}</span><span class="leg-times mono" style="margin-left:0.4rem;">{} → {}</span></div><div class="leg-route" style="margin-top:0.2rem;"><strong>{}</strong> ({}) → <strong>{}</strong> ({})</div><div class="leg-meta mono">{} {} · {:.0} km · {} → {}</div></div><div class="mono" style="text-align:right; font-size:0.84rem;">"#,
            leg_extra,
            escape_html(&f.display_code()),
            f_dep,
            f_arr,
            escape_html(&fo.display_name()),
            escape_html(&fo.icao),
            escape_html(&fd.display_name()),
            escape_html(&fd.icao),
            flight_time_lbl,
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
                    format_rm_with_tooltip(lp.price, lang)
                );
                if lp.is_connecting {
                    let _ = write!(
                        out,
                        r#"<div style="font-size:0.7rem; color:var(--muted);">{}</div>"#,
                        conn_fare_lbl
                    );
                }
            } else {
                let _ = write!(
                    out,
                    r#"<span style="color:var(--muted); font-size:0.75rem;">{}</span>"#,
                    local_curr_lbl
                );
            }
        }
        out.push_str("</div></div>");

        if let Some(lay) = it.layovers.get(i) {
            let _ = write!(
                out,
                r#"<div class="layover-row mono">⏱ {} <strong>{}</strong>: {}</div>"#,
                layover_lbl,
                escape_html(&sched.airports[lay.airport_idx].short_name()),
                format_duration(lay.duration_minutes)
            );
        }
    }

    let svg = render_route_svg(sched, &it.flights, lang);
    let map_caption = match lang {
        Lang::De => format!("Streckenverlauf (Luftlinie {:.0} km)", it.total_distance_km),
        Lang::En => format!("Route map (great-circle {:.0} km)", it.total_distance_km),
    };
    let _ = write!(
        out,
        r#"</div><div class="map-box">{}<div class="map-caption">{}</div></div></div></details></article>"#,
        svg, map_caption
    );
}

fn render_basemap_1936<F>(
    b: &mut String,
    min_lat: f64,
    max_lat: f64,
    min_lon: f64,
    max_lon: f64,
    stroke_width: f64,
    proj: &F,
) where
    F: Fn(f64, f64) -> (f64, f64),
{
    let min_la50 = (min_lat * 50.0).floor() as i16;
    let max_la50 = (max_lat * 50.0).ceil() as i16;
    let min_lo50 = (min_lon * 50.0).floor() as i16;
    let max_lo50 = (max_lon * 50.0).ceil() as i16;

    let _ = write!(
        b,
        r##"<g fill="#efe7d6" stroke="#b3a58a" stroke-width="{:.2}" stroke-linejoin="round">"##,
        stroke_width
    );
    for &(p_min_la, p_max_la, p_min_lo, p_max_lo, pts) in BASEMAP_1936 {
        if p_max_la < min_la50 || p_min_la > max_la50 || p_max_lo < min_lo50 || p_min_lo > max_lo50
        {
            continue;
        }
        b.push_str(r#"<path d=""#);
        for (idx, &(la50, lo50)) in pts.iter().enumerate() {
            let (x, y) = proj((la50 as f64) / 50.0, (lo50 as f64) / 50.0);
            if idx == 0 {
                let _ = write!(b, "M{:.1},{:.1}", x, y);
            } else {
                let _ = write!(b, "L{:.1},{:.1}", x, y);
            }
        }
        b.push_str(r#"Z"/>"#);
    }
    b.push_str("</g>");
}

fn render_route_svg(sched: &FlightSchedule, flights: &[Flight], lang: Lang) -> String {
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

    let view_min_lat = mid_lat - span_lat / 2.0;
    let view_max_lat = mid_lat + span_lat / 2.0;
    let view_min_lon = mid_lon - span_lon / 2.0;
    let view_max_lon = mid_lon + span_lon / 2.0;

    let proj = |lat: f64, lon: f64| -> (f64, f64) {
        let x = ((lon - view_min_lon) / span_lon) * W;
        let y = (1.0 - (lat - view_min_lat) / span_lat) * H;
        (x, y)
    };

    let aria = match lang {
        Lang::De => "Streckenkarte",
        Lang::En => "Route map",
    };

    let mut b = String::with_capacity(4096);
    let _ = write!(
        b,
        r##"<svg viewBox="0 0 270 170" xmlns="http://www.w3.org/2000/svg" role="img" aria-label="{}"><rect width="270" height="170" rx="4" fill="#d6e1e8"/>"##,
        aria
    );
    // Subtle ocean graticule
    for g in [45.0, 90.0, 135.0, 180.0, 225.0] {
        let _ = write!(
            b,
            r##"<line x1="{:.0}" y1="0" x2="{:.0}" y2="170" stroke="#c3d1db" stroke-width="0.7" opacity="0.6"/>"##,
            g, g
        );
    }
    for g in [34.0, 68.0, 102.0, 136.0] {
        let _ = write!(
            b,
            r##"<line x1="0" y1="{:.0}" x2="270" y2="{:.0}" stroke="#c3d1db" stroke-width="0.7" opacity="0.6"/>"##,
            g, g
        );
    }

    // 1936 historical basemap (coastlines + 1936 borders)
    render_basemap_1936(&mut b, view_min_lat, view_max_lat, view_min_lon, view_max_lon, 0.85, &proj);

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
            r##"<text x="{:.1}" y="{:.1}" text-anchor="{}" font-size="10" font-weight="700" fill="#14273d" stroke="#efe7d6" stroke-width="2.6" paint-order="stroke" font-family="'DIN 1451', sans-serif">{}</text>"##,
            x + dx,
            y + dy,
            anchor,
            escape_html(&p.name)
        );
    }

    b.push_str("</svg>");
    b
}

pub fn render_departures_html(
    sched: &FlightSchedule,
    icao: &str,
    date_str: &str,
    lang: Lang,
) -> String {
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

    let (
        lbl_airport,
        lbl_date,
        lbl_refresh,
        lbl_board,
        lbl_local_time,
        lbl_deps,
        lbl_arrs,
        lbl_no_deps,
        lbl_no_arrs,
        th_dep,
        th_route,
        th_dest,
        th_arr_local,
        th_dur,
        th_dist,
        btn_search,
        th_arr,
        th_origin,
        th_dep_local,
    ) = match lang {
        Lang::De => (
            "Flughafen",
            "Datum",
            "Aktualisieren",
            "Flugtafel",
            "Ortszeit",
            "Abflüge",
            "Ankünfte",
            "Keine planmäßigen Abflüge an diesem Tag.",
            "Keine planmäßigen Ankünfte an diesem Tag.",
            "Abflug",
            "Strecke",
            "Ziel",
            "Ankunft (Ortszeit)",
            "Dauer",
            "Entfernung",
            "Verbindung",
            "Ankunft",
            "Herkunft",
            "Abflug (Ortszeit)",
        ),
        Lang::En => (
            "Airport",
            "Date",
            "Refresh",
            "Flight Board",
            "Local time",
            "Departures",
            "Arrivals",
            "No scheduled departures on this date.",
            "No scheduled arrivals on this date.",
            "Departure",
            "Route",
            "Destination",
            "Arrival (local)",
            "Duration",
            "Distance",
            "Search",
            "Arrival",
            "Origin",
            "Departure (local)",
        ),
    };

    let mut out = String::with_capacity(8192);
    let _ = write!(
        out,
        r#"<div class="card"><form onsubmit="event.preventDefault(); loadDepartures();" style="display:flex; flex-wrap:wrap; gap:0.75rem; align-items:end;"><div class="field" style="flex:1; min-width:220px;"><label for="dep-airport">{}</label><select name="airport" id="dep-airport" onchange="loadDepartures()">{}</select></div><div class="field" style="width:180px;"><label for="dep-date-btn">{}</label><input type="hidden" name="date" id="dep-date" value="{}"><button type="button" class="date-trigger" id="dep-date-btn" onclick="openCalendar('single', 'dep')"><span id="dep-date-display" class="mono">{}</span><svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><rect x="3" y="4" width="18" height="18" rx="2"/><path d="M16 2v4M8 2v4M3 10h18"/></svg></button></div><button type="submit" class="btn-primary">{}</button></form></div>"#,
        lbl_airport,
        render_airport_options(sched, &airport.icao),
        lbl_date,
        clean_date,
        clean_date,
        lbl_refresh,
    );

    let _ = write!(
        out,
        r#"<div class="results-header"><div><h2 class="results-title">{}: {} ({})</h2><div class="results-meta">{} · {} <span class="mono">{}</span> · {} {}, {} {}</div></div></div>"#,
        lbl_board,
        escape_html(&airport.display_name()),
        escape_html(&airport.icao),
        escape_html(&format_display_date(day, lang)),
        lbl_local_time,
        local_tz,
        deps.len(),
        lbl_deps,
        arrs.len(),
        lbl_arrs,
    );

    // Departures table
    let _ = write!(
        out,
        r#"<div class="card"><h3 style="margin-top:0; color:var(--navy);">{} ({})</h3>"#,
        lbl_deps,
        deps.len()
    );
    if deps.is_empty() {
        let _ = write!(out, r#"<p style="color:var(--muted);">{}</p>"#, lbl_no_deps);
    } else {
        let _ = write!(
            out,
            r#"<div class="table-wrap"><table class="timetable"><thead><tr><th>{}</th><th>{}</th><th>{}</th><th>{}</th><th>{}</th><th>{}</th><th></th></tr></thead><tbody>"#,
            th_dep, th_route, th_dest, th_arr_local, th_dur, th_dist
        );
        for f in &deps {
            let fo = &sched.airports[f.origin_idx];
            let fd = &sched.airports[f.dest_idx];
            let dep_t = unix_to_local_hhmm(f.dep_utc, fo.utc_offset(f.dep_utc));
            let arr_t = unix_to_local_hhmm(f.arr_utc, fd.utc_offset(f.arr_utc));
            let _ = write!(
                out,
                r#"<tr><td class="mono"><strong>{}</strong></td><td><span class="flight-badge mono">{}</span></td><td><strong>{}</strong> <span class="mono" style="color:var(--muted);">{}</span></td><td class="mono">{}</td><td class="mono">{}</td><td class="mono">{:.0} km</td><td><button type="button" class="pill-btn" onclick="quickSearch('{}','{}','{}')">{}</button></td></tr>"#,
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
                btn_search,
            );
        }
        out.push_str("</tbody></table></div>");
    }
    out.push_str("</div>");

    // Arrivals table
    let _ = write!(
        out,
        r#"<div class="card"><h3 style="margin-top:0; color:var(--navy);">{} ({})</h3>"#,
        lbl_arrs,
        arrs.len()
    );
    if arrs.is_empty() {
        let _ = write!(out, r#"<p style="color:var(--muted);">{}</p>"#, lbl_no_arrs);
    } else {
        let _ = write!(
            out,
            r#"<div class="table-wrap"><table class="timetable"><thead><tr><th>{}</th><th>{}</th><th>{}</th><th>{}</th><th>{}</th><th>{}</th></tr></thead><tbody>"#,
            th_arr, th_route, th_origin, th_dep_local, th_dur, th_dist
        );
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

pub fn render_airports_table_rows(sched: &FlightSchedule, query: &str, lang: Lang) -> String {
    let q_lower = query.trim().to_lowercase();
    let winter_probe = days_to_unix(ymd_to_days(1936, 11, 16)) + 43200;
    let summer_probe = days_to_unix(ymd_to_days(1936, 8, 5)) + 43200;
    let btn_board = match lang {
        Lang::De => "Abflugtafel",
        Lang::En => "Departures",
    };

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
            r#"<tr><td><strong>{}</strong>{}</td><td>{}</td><td class="mono"><strong>{}</strong>{}</td><td class="mono" style="text-transform:uppercase;">{}</td><td class="mono">{}</td><td class="mono">{}</td><td class="mono" style="font-size:0.78rem; color:var(--muted);">{:.3}, {:.3}</td><td><button type="button" class="pill-btn" onclick="openDepartures('{}','1936-08-05')">{}</button></td></tr>"#,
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
            btn_board,
        );
    }

    format!("<!--COUNT:{}-->{}", count, rows)
}

pub fn render_network_map_html(
    sched: &FlightSchedule,
    selected_icao: &str,
    date_str: &str,
    view: &str,
    lang: Lang,
) -> String {
    let day = parse_date(date_str).unwrap_or_else(|| ymd_to_days(1936, 8, 5));
    let clean_date = format_date(day);
    let selected_idx = if selected_icao.is_empty() {
        None
    } else {
        sched.get_airport_idx(selected_icao)
    };
    let is_atlantic = view == "atlantic";

    // Bounding box: Europe (default) or Transatlantic (includes Lakehurst, Recife, Rio)
    let (min_lat, max_lat, min_lon, max_lon) = if is_atlantic {
        (-28.0_f64, 64.0_f64, -82.0_f64, 42.0_f64)
    } else {
        (37.5_f64, 61.5_f64, -5.5_f64, 39.5_f64)
    };

    const W: f64 = 900.0;
    const H: f64 = 460.0;
    let proj = |lat: f64, lon: f64| -> (f64, f64) {
        let x = ((lon - min_lon) / (max_lon - min_lon)) * W;
        let y = (1.0 - (lat - min_lat) / (max_lat - min_lat)) * H;
        (x, y)
    };
    let in_bounds = |lat: f64, lon: f64| -> bool {
        lat >= min_lat && lat <= max_lat && lon >= min_lon && lon <= max_lon
    };

    // Collect all unique active direct edges (across all timetables or active on this season;
    // using all rules in the current season so the map always looks rich, and highlighting
    // exact connections on the selected date or season when an airport is clicked).
    let mut all_edges: HashSet<(usize, usize, bool)> = HashSet::new();
    for (o_idx, rules) in sched.rules_from.iter().enumerate() {
        for r in rules {
            let is_zep = r.carrier == "DZR";
            let (a, b) = if o_idx < r.dest_idx {
                (o_idx, r.dest_idx)
            } else {
                (r.dest_idx, o_idx)
            };
            all_edges.insert((a, b, is_zep));
        }
    }

    // If an airport is selected, collect its direct outgoing connections:
    // prefer flights on `day`, and also note seasonal direct routes if none on that exact day.
    let mut selected_dests: HashSet<usize> = HashSet::new();
    let mut selected_zep_dests: HashSet<usize> = HashSet::new();
    let mut day_flights_by_dest: Vec<(usize, Vec<Flight>)> = Vec::new();
    let mut seasonal_dests: Vec<(usize, bool)> = Vec::new();

    if let Some(sel) = selected_idx {
        let deps = sched.departures_on_date(sel, day);
        let mut map_by_dest: std::collections::BTreeMap<usize, Vec<Flight>> =
            std::collections::BTreeMap::new();
        for f in deps {
            selected_dests.insert(f.dest_idx);
            if f.carrier == "DZR" {
                selected_zep_dests.insert(f.dest_idx);
            }
            map_by_dest.entry(f.dest_idx).or_default().push(f);
        }
        for (d_idx, list) in map_by_dest {
            day_flights_by_dest.push((d_idx, list));
        }
        day_flights_by_dest.sort_by(|a, b| {
            sched.airports[a.0]
                .name
                .cmp(&sched.airports[b.0].name)
        });

        // Also gather all direct seasonal destinations from `sel` not operating on `day`
        let mut seen_seas: HashSet<usize> = HashSet::new();
        for r in &sched.rules_from[sel] {
            if !selected_dests.contains(&r.dest_idx) && seen_seas.insert(r.dest_idx) {
                seasonal_dests.push((r.dest_idx, r.carrier == "DZR"));
            }
        }
        seasonal_dests.sort_by(|a, b| {
            sched.airports[a.0]
                .name
                .cmp(&sched.airports[b.0].name)
        });
    }

    let (
        title,
        subtitle,
        btn_eu,
        btn_atl,
        hint_click,
        lbl_direct_on,
        lbl_seasonal_only,
        btn_search_route,
        btn_departures,
        lbl_no_day_flights,
    ) = match lang {
        Lang::De => (
            "Streckennetz 1935–1937",
            "Klicken Sie auf einen Flughafen, um direkte Verbindungen anzuzeigen.",
            "Europa",
            "Transatlantik (Zeppelin)",
            "Flughafen auf der Karte auswählen",
            "Direktverbindungen am",
            "Weitere saisonale Direktziele",
            "Flüge suchen →",
            "Abflugtafel",
            "Keine Direktabflüge an diesem Tag (siehe saisonale Ziele oder anderes Datum wählen).",
        ),
        Lang::En => (
            "Route Network 1935–1937",
            "Click any airport on the map to explore direct connections.",
            "Europe",
            "Transatlantic (Zeppelin)",
            "Select an airport on the map",
            "Direct connections on",
            "Other seasonal direct destinations",
            "Search flights →",
            "Departures",
            "No direct departures on this date (see seasonal destinations or try another date).",
        ),
    };

    let mut out = String::with_capacity(16384);
    let _ = write!(
        out,
        r#"<div class="card netmap-card"><div class="netmap-header"><div><h3 class="netmap-title">{}</h3><p class="netmap-sub">{}</p></div><div class="netmap-views"><button type="button" class="pill-btn{}" onclick="setMapView('europe')">{}</button><button type="button" class="pill-btn{}" onclick="setMapView('atlantic')">{}</button></div></div>"#,
        title,
        subtitle,
        if !is_atlantic { " active-pill" } else { "" },
        btn_eu,
        if is_atlantic { " active-pill" } else { "" },
        btn_atl,
    );

    // SVG Map
    let _ = write!(
        out,
        r##"<div class="netmap-svg-wrap"><svg class="netmap-svg" viewBox="0 0 900 460" xmlns="http://www.w3.org/2000/svg" role="img" aria-label="{}"><rect width="900" height="460" rx="6" fill="#d6e1e8"/>"##,
        title
    );

    // Subtle ocean graticule grid
    let (lat_step, lon_step) = if is_atlantic { (15.0, 20.0) } else { (5.0, 5.0) };
    let mut lat = (min_lat / lat_step).ceil() * lat_step;
    while lat < max_lat {
        let (_, y) = proj(lat, min_lon);
        let _ = write!(
            out,
            r##"<line x1="0" y1="{:.1}" x2="900" y2="{:.1}" stroke="#c3d1db" stroke-width="0.8" opacity="0.65"/>"##,
            y, y
        );
        lat += lat_step;
    }
    let mut lon = (min_lon / lon_step).ceil() * lon_step;
    while lon < max_lon {
        let (x, _) = proj(min_lat, lon);
        let _ = write!(
            out,
            r##"<line x1="{:.1}" y1="0" x2="{:.1}" y2="460" stroke="#c3d1db" stroke-width="0.8" opacity="0.65"/>"##,
            x, x
        );
        lon += lon_step;
    }

    // 1936 historical basemap (coastlines + 1936 borders)
    render_basemap_1936(&mut out, min_lat, max_lat, min_lon, max_lon, if is_atlantic { 0.7 } else { 1.0 }, &proj);

    // Draw background route edges
    for &(a_idx, b_idx, is_zep) in &all_edges {
        let a = &sched.airports[a_idx];
        let b = &sched.airports[b_idx];
        if !in_bounds(a.lat, a.lon) || !in_bounds(b.lat, b.lon) {
            continue;
        }
        let (x1, y1) = proj(a.lat, a.lon);
        let (x2, y2) = proj(b.lat, b.lon);
        let stroke = if is_zep { "#d4b46a" } else { "#cbbda3" };
        let dash = if is_zep { r#" stroke-dasharray="5,4""# } else { "" };
        let _ = write!(
            out,
            r##"<line x1="{:.1}" y1="{:.1}" x2="{:.1}" y2="{:.1}" stroke="{}" stroke-width="1.2"{} opacity="0.75"/>"##,
            x1, y1, x2, y2, stroke, dash
        );
    }

    // Draw highlighted edges from selected airport
    if let Some(sel) = selected_idx {
        let origin = &sched.airports[sel];
        if in_bounds(origin.lat, origin.lon) {
            let (x1, y1) = proj(origin.lat, origin.lon);
            // Seasonal (dashed muted crimson)
            for &(d_idx, is_zep) in &seasonal_dests {
                let d = &sched.airports[d_idx];
                if !in_bounds(d.lat, d.lon) {
                    continue;
                }
                let (x2, y2) = proj(d.lat, d.lon);
                let color = if is_zep { "#c68b28" } else { "#a82828" };
                let _ = write!(
                    out,
                    r##"<line x1="{:.1}" y1="{:.1}" x2="{:.1}" y2="{:.1}" stroke="{}" stroke-width="1.8" stroke-dasharray="4,4" opacity="0.55"/>"##,
                    x1, y1, x2, y2, color
                );
            }
            // Active on selected date (solid bold)
            for &d_idx in &selected_dests {
                let d = &sched.airports[d_idx];
                if !in_bounds(d.lat, d.lon) {
                    continue;
                }
                let (x2, y2) = proj(d.lat, d.lon);
                let color = if selected_zep_dests.contains(&d_idx) {
                    "#c68b28"
                } else {
                    "#a82828"
                };
                let _ = write!(
                    out,
                    r##"<line x1="{:.1}" y1="{:.1}" x2="{:.1}" y2="{:.1}" stroke="{}" stroke-width="2.6" stroke-linecap="round"/>"##,
                    x1, y1, x2, y2, color
                );
            }
        }
    }

    // Major hubs that always show labels when nothing is selected
    const MAJOR_HUBS: [&str; 19] = [
        "EDDI", "EGCR", "LFPB", "EHAM", "EDDF", "EDDM", "LIRU", "LOXA", "EKCH", "ESSB", "UUMU",
        "LEMD", "EPWA", "LSMD", "EDDH", "EDDK", "LGTS", "KNEL", "SBSC",
    ];
    let seasonal_set: HashSet<usize> = seasonal_dests.iter().map(|&(idx, _)| idx).collect();

    // Draw clickable airport nodes
    for (i, a) in sched.airports.iter().enumerate() {
        if !sched.active_airports[i] || !in_bounds(a.lat, a.lon) {
            continue;
        }
        let (x, y) = proj(a.lat, a.lon);
        let is_sel = selected_idx == Some(i);
        let is_conn = selected_dests.contains(&i);
        let is_seas = seasonal_set.contains(&i);
        let is_hub = MAJOR_HUBS.contains(&a.icao.as_str());

        let (r, fill, stroke_w) = if is_sel {
            (7.5, "#14273d", 2.5)
        } else if is_conn {
            (5.5, "#a82828", 1.8)
        } else if is_seas {
            (4.8, "#c68b28", 1.5)
        } else if is_hub {
            (4.5, "#14273d", 1.4)
        } else {
            (3.4, "#4b5a6b", 1.1)
        };

        let _ = write!(
            out,
            r##"<g class="map-node" onclick="selectMapAirport('{}')"><title>{} ({})</title><circle cx="{:.1}" cy="{:.1}" r="11" fill="transparent"/><circle cx="{:.1}" cy="{:.1}" r="{:.1}" fill="{}" stroke="#fffdf8" stroke-width="{:.1}"/>"##,
            escape_html(&a.icao),
            escape_html(&a.display_name()),
            escape_html(&a.icao),
            x, y, x, y, r, fill, stroke_w
        );

        let show_label = is_sel || is_conn || (selected_idx.is_none() && is_hub);
        if show_label {
            let anchor = if x < 60.0 {
                "start"
            } else if x > W - 60.0 {
                "end"
            } else {
                "middle"
            };
            let dy = if y < 22.0 { 16.0 } else { -10.0 };
            let weight = if is_sel { "800" } else { "700" };
            let fsize = if is_sel { "12" } else { "10.5" };
            let _ = write!(
                out,
                r##"<text x="{:.1}" y="{:.1}" text-anchor="{}" font-size="{}" font-weight="{}" fill="#14273d" stroke="#ebe2ce" stroke-width="3" paint-order="stroke" font-family="'DIN 1451', sans-serif">{}</text>"##,
                x,
                y + dy,
                anchor,
                fsize,
                weight,
                escape_html(&a.name)
            );
        }
        out.push_str("</g>");
    }

    out.push_str("</svg></div>");

    // Selected Airport Connections Panel
    if let Some(sel) = selected_idx {
        let origin = &sched.airports[sel];
        let _ = write!(
            out,
            r#"<div class="netmap-panel"><div class="netmap-panel-head"><div><strong>{} ({})</strong> <span class="mono" style="color:var(--muted); font-size:0.82rem;">· {} {}</span></div><div style="display:flex; gap:0.4rem;"><button type="button" class="pill-btn" onclick="openDepartures('{}','{}')">{}</button><button type="button" class="pill-btn" onclick="selectMapAirport('')">✕</button></div></div>"#,
            escape_html(&origin.display_name()),
            escape_html(&origin.icao),
            lbl_direct_on,
            escape_html(&format_display_date(day, lang)),
            escape_html(&origin.icao),
            clean_date,
            btn_departures,
        );

        if day_flights_by_dest.is_empty() {
            let _ = write!(
                out,
                r#"<p style="margin:0.5rem 0; font-size:0.86rem; color:var(--muted);">{}</p>"#,
                lbl_no_day_flights
            );
        } else {
            out.push_str(r#"<div class="netmap-conns">"#);
            for (d_idx, flist) in &day_flights_by_dest {
                let dest = &sched.airports[*d_idx];
                let times: Vec<String> = flist
                    .iter()
                    .take(4)
                    .map(|f| unix_to_local_hhmm(f.dep_utc, origin.utc_offset(f.dep_utc)))
                    .collect();
                let mut codes: Vec<String> = Vec::new();
                for f in flist {
                    let c = f.display_code();
                    if !codes.contains(&c) {
                        codes.push(c);
                    }
                }
                let is_zep = flist.iter().any(|f| f.carrier == "DZR");
                let badge_cls = if is_zep { "flight-badge zeppelin mono" } else { "flight-badge mono" };
                let _ = write!(
                    out,
                    r#"<button type="button" class="netmap-conn-btn" onclick="quickSearch('{}','{}','{}')"><div class="netmap-conn-top"><strong>{}</strong> <span class="mono" style="color:var(--muted);">{}</span></div><div class="netmap-conn-meta"><span class="{}">{}</span> <span class="mono">{}</span></div><div class="netmap-conn-cta">{}</div></button>"#,
                    escape_html(&origin.icao),
                    escape_html(&dest.icao),
                    clean_date,
                    escape_html(&dest.short_name()),
                    escape_html(&dest.icao),
                    badge_cls,
                    escape_html(&codes.join(", ")),
                    times.join(" · "),
                    btn_search_route,
                );
            }
            out.push_str("</div>");
        }

        if !seasonal_dests.is_empty() {
            let _ = write!(
                out,
                r#"<div class="netmap-seasonal"><span class="netmap-seasonal-lbl">{}:</span> "#,
                lbl_seasonal_only
            );
            for (d_idx, is_zep) in &seasonal_dests {
                let dest = &sched.airports[*d_idx];
                let cls = if *is_zep { "pill-btn zep-pill" } else { "pill-btn" };
                let _ = write!(
                    out,
                    r#"<button type="button" class="{}" onclick="quickSearch('{}','{}','{}')">{} ({})</button> "#,
                    cls,
                    escape_html(&origin.icao),
                    escape_html(&dest.icao),
                    clean_date,
                    escape_html(&dest.short_name()),
                    escape_html(&dest.icao),
                );
            }
            out.push_str("</div>");
        }
        out.push_str("</div>");
    } else {
        let _ = write!(
            out,
            r#"<div class="netmap-hint">{}</div>"#,
            hint_click
        );
    }

    out.push_str("</div>");
    out
}
