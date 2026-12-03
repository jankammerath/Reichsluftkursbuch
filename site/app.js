// Reichsluftkursbuch — Static WebAssembly Frontend (Rust WASM + Vanilla JS)
let wasm = null;
let wasmMeta = null;
let currentTab = "search";
let hasSearched = false;
let mapSelectedIcao = "";
let mapView = "europe";
let selectedOutboundIdx = null;
let selectedReturnIdx = null;
let currentLang = detectInitialLanguage();

const encoder = new TextEncoder();
const decoder = new TextDecoder("utf-8");

const I18N = {
  en: {
    pageTitle: "Reichsluftkursbuch 1935–1937 · Historic Flight Timetable",
    brandSub: "Historic Flight Timetable & Fare Guide (1935–1937)",
    statAirports: "Airports",
    statFlights: "Flights",
    statPrices: "Fares",
    tabSearch: "Flight Search",
    tabDepartures: "Departures",
    tabAirports: "Airports",
    lblFrom: "Origin (From)",
    lblTo: "Destination (To)",
    swapTitle: "Swap origin and destination",
    lblDate: "Outbound",
    lblReturnDate: "Return (optional)",
    lblSeason: "Timetable season:",
    seasonW35: "Winter 1935/36",
    seasonS36: "Summer 1936 (Olympics)",
    seasonW36: "Winter 1936/37",
    lblMaxStops: "Max. stops:",
    optStops0: "Direct only",
    optStops1: "Max. 1",
    optStops2: "Max. 2",
    optStops3: "Max. 3",
    optStops4: "Max. 4",
    optStops5: "Max. 5",
    optStops6: "Max. 6",
    optStops7: "Max. 7",
    optStops8: "Max. 8",
    optStops9: "Max. 9",
    lblSort: "Sort by:",
    optSortArrival: "Earliest arrival",
    optSortDuration: "Shortest duration",
    optSortPrice: "Lowest fare",
    optSortStops: "Fewest stops",
    btnReset: "Reset",
    btnSearch: "Search flights",
    welcomeTitle: "Welcome to the Digital Reichsluftkursbuch",
    welcomeText: 'Select an origin, destination, and date between <strong class="mono">1935-10-06</strong> and <strong class="mono">1937-05-03</strong>.',
    quickLon: "Berlin → London (Winter 36)",
    quickRom: "Berlin → Rome (Summer 36)",
    quickNyc: "Berlin → Lakehurst / NY (Hindenburg)",
    quickRio: "Frankfurt → Rio de Janeiro (Hindenburg)",
    quickBor: "Hamburg → Borkum (Island Service)",
    quickSto: "Berlin → Stockholm (Olympics 36)",
    loadingBoard: "Loading flight board...",
    airportsTitle: "Historic Airport Directory (1935–1937)",
    airportsShown: "airports shown",
    airportsPlaceholder: "City, airport, ICAO or country...",
    thCity: "City",
    thAirport: "Airport (1936)",
    thCountry: "Country",
    thWinterTz: "Winter Time",
    thSummerTz: "Summer Time 36",
    thCoords: "Coordinates",
    footer: "Digital restoration of historic aviation timetable data (DLH, 1935–1937) for educational and research purposes. Not affiliated with any company operating today.",
    wasmError: "Failed to load WebAssembly module:",
    calTitleRange: "Select Travel Dates",
    calTitleSingle: "Select Date",
    calOneWay: "One-way only",
    calApply: "Apply",
    calPickReturn: "Optional",
    calWeekdays: ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"],
    calMonths: ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"],
    btnSelect: "Select",
    btnSelected: "Selected ✓",
    selOutboundPrompt: "Outbound selected — now select your return flight below ↓",
    selReturnPrompt: "Return selected — now select your outbound flight above ↑",
    ovTitle: "Complete Flight Itinerary",
    ovOutbound: "Outbound Flight",
    ovReturn: "Return Flight",
    ovBack: "← Change flights",
    ovPrint: "Print",
    ovTotalDist: "Total distance",
    ovTotalTime: "Total travel time",
    ovFareSummary: "Fare Summary",
    ovOutboundFare: "Outbound fare",
    ovReturnFare: "Return fare (20% discount)",
    ovTotalFare: "Total fare",
    ovTodayPrefix: "in today's money",
    ovForeignNote: "Foreign currency segment(s) not included in RM total",
  },
  de: {
    pageTitle: "Reichsluftkursbuch 1935–1937 · Historischer Flugplan",
    brandSub: "Historischer Flugplan & Tarifauskunft (1935–1937)",
    statAirports: "Flughäfen",
    statFlights: "Flüge",
    statPrices: "Tarife",
    tabSearch: "Verbindungssuche",
    tabDepartures: "Abflugtafel",
    tabAirports: "Flughäfen",
    lblFrom: "Abflug (Von)",
    lblTo: "Ziel (Nach)",
    swapTitle: "Abflug und Ziel tauschen",
    lblDate: "Hinflug",
    lblReturnDate: "Rückflug (optional)",
    lblSeason: "Flugplan-Saison:",
    seasonW35: "Winter 1935/36",
    seasonS36: "Sommer 1936 (Olympia)",
    seasonW36: "Winter 1936/37",
    lblMaxStops: "Max. Stopps:",
    optStops0: "Direktflug",
    optStops1: "Max. 1",
    optStops2: "Max. 2",
    optStops3: "Max. 3",
    optStops4: "Max. 4",
    optStops5: "Max. 5",
    optStops6: "Max. 6",
    optStops7: "Max. 7",
    optStops8: "Max. 8",
    optStops9: "Max. 9",
    lblSort: "Sortierung:",
    optSortArrival: "Früheste Ankunft",
    optSortDuration: "Kürzeste Flugzeit",
    optSortPrice: "Günstigster Preis",
    optSortStops: "Wenigste Stopps",
    btnReset: "Zurücksetzen",
    btnSearch: "Flüge suchen",
    welcomeTitle: "Willkommen beim digitalen Reichsluftkursbuch",
    welcomeText: 'Wählen Sie Abflug- und Zielflughafen sowie ein Datum zwischen <strong class="mono">1935-10-06</strong> und <strong class="mono">1937-05-03</strong>.',
    quickLon: "Berlin → London (Winter 36)",
    quickRom: "Berlin → Rom (Sommer 36)",
    quickNyc: "Berlin → Lakehurst / NY (Hindenburg)",
    quickRio: "Frankfurt → Rio de Janeiro (Hindenburg)",
    quickBor: "Hamburg → Borkum (Inselverkehr)",
    quickSto: "Berlin → Stockholm (Olympia 36)",
    loadingBoard: "Lade Abflugtafel...",
    airportsTitle: "Historisches Flughafenverzeichnis (1935–1937)",
    airportsShown: "Flughäfen angezeigt",
    airportsPlaceholder: "Stadt, Flughafen, ICAO oder Land...",
    thCity: "Stadt",
    thAirport: "Flughafen (1936)",
    thCountry: "Land",
    thWinterTz: "Winterzeit",
    thSummerTz: "Sommerzeit 36",
    thCoords: "Koordinaten",
    footer: "Digitale Rekonstruktion historischer Luftverkehrsdaten (DLH, 1935–1937) zu Bildungs- und Forschungszwecken. Keine Verbindung zu heute tätigen Unternehmen.",
    wasmError: "Fehler beim Laden des WebAssembly-Moduls:",
    calTitleRange: "Reisedatum wählen",
    calTitleSingle: "Datum wählen",
    calOneWay: "Nur Hinflug",
    calApply: "Übernehmen",
    calPickReturn: "Optional",
    calWeekdays: ["Mo", "Di", "Mi", "Do", "Fr", "Sa", "So"],
    calMonths: ["Januar", "Februar", "März", "April", "Mai", "Juni", "Juli", "August", "September", "Oktober", "November", "Dezember"],
    btnSelect: "Auswählen",
    btnSelected: "Ausgewählt ✓",
    selOutboundPrompt: "Hinflug gewählt — bitte wählen Sie nun Ihren Rückflug unten ↓",
    selReturnPrompt: "Rückflug gewählt — bitte wählen Sie nun Ihren Hinflug oben ↑",
    ovTitle: "Vollständige Reiseübersicht",
    ovOutbound: "Hinflug",
    ovReturn: "Rückflug",
    ovBack: "← Flüge ändern",
    ovPrint: "Drucken",
    ovTotalDist: "Gesamtentfernung",
    ovTotalTime: "Gesamtreisezeit",
    ovFareSummary: "Preisübersicht",
    ovOutboundFare: "Hinflug",
    ovReturnFare: "Rückflug (20% Ermäßigung)",
    ovTotalFare: "Gesamtpreis",
    ovTodayPrefix: "in heutiger Kaufkraft",
    ovForeignNote: "Auslands-Teilstrecke(n) nicht im RM-Gesamtpreis enthalten",
  },
};

function isGermanLocale(code) {
  if (!code) return false;
  const lower = String(code).trim().toLowerCase();
  return lower === "de" || lower.startsWith("de-") || lower.startsWith("de_");
}

function detectInitialLanguage() {
  const urlLang = new URLSearchParams(window.location.search).get("lang");
  if (urlLang === "de" || urlLang === "en") return urlLang;

  try {
    const saved = localStorage.getItem("rlkb_lang");
    if (saved === "de" || saved === "en") return saved;
  } catch (_) {}

  const langs =
    Array.isArray(navigator.languages) && navigator.languages.length > 0
      ? navigator.languages
      : [navigator.language];
  if (langs.some(isGermanLocale)) {
    return "de";
  }
  return "en";
}

function formatNumber(n, lang) {
  return Number(n).toLocaleString(lang === "de" ? "de-DE" : "en-US");
}

function applyTranslations() {
  const dict = I18N[currentLang] || I18N.en;
  document.documentElement.lang = currentLang;
  document.title = dict.pageTitle;

  document.querySelectorAll("[data-i18n]").forEach((el) => {
    const key = el.getAttribute("data-i18n");
    if (dict[key] !== undefined) el.textContent = dict[key];
  });
  document.querySelectorAll("[data-i18n-html]").forEach((el) => {
    const key = el.getAttribute("data-i18n-html");
    if (dict[key] !== undefined) el.innerHTML = dict[key];
  });
  document.querySelectorAll("[data-i18n-placeholder]").forEach((el) => {
    const key = el.getAttribute("data-i18n-placeholder");
    if (dict[key] !== undefined) el.placeholder = dict[key];
  });

  const swapBtn = document.getElementById("swap-btn");
  if (swapBtn) swapBtn.title = dict.swapTitle;

  document.getElementById("lang-en")?.classList.toggle("active", currentLang === "en");
  document.getElementById("lang-de")?.classList.toggle("active", currentLang === "de");

  if (wasmMeta) {
    document.getElementById("stat-flights").textContent = formatNumber(wasmMeta.flightCount, currentLang);
  }
  syncDateDisplays();
}

window.setLanguage = function (lang) {
  if (lang !== "en" && lang !== "de") return;
  currentLang = lang;
  try {
    localStorage.setItem("rlkb_lang", lang);
  } catch (_) {}
  applyTranslations();

  if (!wasm) return;
  if (currentTab === "search") {
    if (hasSearched) runSearch(false);
    else renderNetworkMap();
  } else if (currentTab === "departures") {
    loadDepartures();
  } else if (currentTab === "airports") {
    filterAirports();
  }
};

function readWasmString(packedBigInt) {
  const ptr = Number(packedBigInt >> 32n);
  const len = Number(packedBigInt & 0xffffffffn);
  const bytes = new Uint8Array(wasm.memory.buffer, ptr, len);
  const str = decoder.decode(bytes);
  wasm.dealloc(ptr, len);
  return str;
}

function callWasmStr(fn, input) {
  const encoded = encoder.encode(input);
  const ptr = encoded.length > 0 ? wasm.alloc(encoded.length) : 0;
  if (encoded.length > 0) {
    new Uint8Array(wasm.memory.buffer, ptr, encoded.length).set(encoded);
  }
  const packed = fn(ptr, encoded.length);
  if (encoded.length > 0) {
    wasm.dealloc(ptr, encoded.length);
  }
  return readWasmString(packed);
}

async function initWasm() {
  applyTranslations();
  try {
    let instance;
    if (WebAssembly.instantiateStreaming) {
      try {
        const res = await WebAssembly.instantiateStreaming(fetch("reichsluftkursbuch.wasm"));
        instance = res.instance;
      } catch (_) {
        const buf = await (await fetch("reichsluftkursbuch.wasm")).arrayBuffer();
        instance = (await WebAssembly.instantiate(buf)).instance;
      }
    } else {
      const buf = await (await fetch("reichsluftkursbuch.wasm")).arrayBuffer();
      instance = (await WebAssembly.instantiate(buf)).instance;
    }
    wasm = instance.exports;

    wasmMeta = JSON.parse(readWasmString(wasm.init_json()));
    document.getElementById("stat-airports").textContent = wasmMeta.activeAirportCount;
    document.getElementById("stat-flights").textContent = formatNumber(wasmMeta.flightCount, currentLang);
    document.getElementById("stat-prices").textContent = wasmMeta.priceRuleCount;
    document.getElementById("stat-range").textContent = `${wasmMeta.earliestDate} – ${wasmMeta.latestDate}`;
    document.getElementById("tab-airports-count").textContent = wasmMeta.airportCount;

    document.getElementById("from").innerHTML = wasmMeta.optionsFrom;
    document.getElementById("to").innerHTML = wasmMeta.optionsTo;

    applyUrlParams();
  } catch (err) {
    console.error("Failed to load Reichsluftkursbuch WASM:", err);
    const dict = I18N[currentLang] || I18N.en;
    document.getElementById("results").innerHTML =
      `<div class="alert-error">${dict.wasmError} ${err.message}</div>`;
  }
}

function applyUrlParams() {
  const params = new URLSearchParams(window.location.search);
  if (params.has("from")) document.getElementById("from").value = params.get("from");
  if (params.has("to")) document.getElementById("to").value = params.get("to");
  if (params.has("date")) document.getElementById("date").value = params.get("date");
  if (params.has("returnDate")) document.getElementById("returnDate").value = params.get("returnDate");
  if (params.has("maxStops")) document.getElementById("maxStops").value = params.get("maxStops");
  if (params.has("sort")) document.getElementById("sort").value = params.get("sort");
  syncDateDisplays();

  if (params.has("from") && params.has("to") && params.has("date")) {
    runSearch(false);
  } else {
    showHomeView();
  }
}

function showHomeView() {
  hasSearched = false;
  const home = document.getElementById("home-view");
  const res = document.getElementById("results");
  if (home) home.hidden = false;
  if (res) {
    res.hidden = true;
    res.innerHTML = "";
  }
  renderNetworkMap();
}

window.resetSearch = function () {
  switchTab("search");
  mapSelectedIcao = "";
  document.getElementById("from").value = "EDDI";
  document.getElementById("to").value = "EGCR";
  document.getElementById("date").value = "1936-08-05";
  document.getElementById("returnDate").value = "";
  document.getElementById("maxStops").value = "9";
  document.getElementById("sort").value = "duration";
  syncDateDisplays();
  if (window.location.search) {
    window.history.pushState({}, "", window.location.pathname);
  }
  showHomeView();
};

function renderNetworkMap() {
  if (!wasm) return;
  const container = document.getElementById("network-map");
  if (!container) return;
  const date = document.getElementById("date")?.value || "1936-08-05";
  const qs = new URLSearchParams({
    selected: mapSelectedIcao,
    date,
    view: mapView,
    lang: currentLang,
  }).toString();
  container.innerHTML = callWasmStr(wasm.network_map_html, qs);
}

window.selectMapAirport = function (icao) {
  mapSelectedIcao = mapSelectedIcao === icao ? "" : icao;
  renderNetworkMap();
};

window.setMapView = function (view) {
  mapView = view === "atlantic" ? "atlantic" : "europe";
  renderNetworkMap();
};

window.addEventListener("popstate", () => {
  if (wasm) applyUrlParams();
});

window.switchTab = function (name) {
  currentTab = name;
  ["search", "departures", "airports"].forEach((t) => {
    document.getElementById("panel-" + t).style.display = t === name ? "" : "none";
    document.getElementById("tab-" + t).classList.toggle("active", t === name);
  });
};

window.swapAirports = function () {
  const f = document.getElementById("from");
  const t = document.getElementById("to");
  const tmp = f.value;
  f.value = t.value;
  t.value = tmp;
};

window.setDate = function (d) {
  document.getElementById("date").value = d;
  const ret = document.getElementById("returnDate");
  if (ret.value && ret.value < d) ret.value = "";
  syncDateDisplays();
  runSearch(true);
};

window.setReturnDate = function (d) {
  document.getElementById("returnDate").value = d;
  syncDateDisplays();
  runSearch(true);
};

window.quickSearch = function (from, to, date) {
  switchTab("search");
  document.getElementById("from").value = from;
  document.getElementById("to").value = to;
  document.getElementById("date").value = date;
  document.getElementById("returnDate").value = "";
  syncDateDisplays();
  runSearch(true);
};

window.runSearch = function (pushUrl) {
  if (!wasm) return;
  hasSearched = true;
  selectedOutboundIdx = null;
  selectedReturnIdx = null;
  const home = document.getElementById("home-view");
  const res = document.getElementById("results");
  if (home) home.hidden = true;
  if (res) res.hidden = false;
  const params = new URLSearchParams({
    from: document.getElementById("from").value,
    to: document.getElementById("to").value,
    date: document.getElementById("date").value,
    returnDate: document.getElementById("returnDate").value,
    maxStops: document.getElementById("maxStops").value,
    sort: document.getElementById("sort").value,
    lang: currentLang,
  });
  res.innerHTML = callWasmStr(wasm.search_html, params.toString());
  if (pushUrl) {
    params.delete("lang");
    const url = `${window.location.pathname}?${params.toString()}`;
    window.history.pushState({}, "", url);
  }
};

function formatRmJs(val) {
  if (Math.abs(val - Math.round(val)) < 1e-6) {
    return `RM ${Math.round(val)}.–`;
  }
  const s = `RM ${val.toFixed(2)}`;
  return currentLang === "de" ? s.replace(".", ",") : s;
}

function formatModernJs(rm) {
  const dict = I18N[currentLang] || I18N.en;
  const eur = Math.round(rm * 5.3);
  const usd = Math.round(rm * 5.3 * 1.08);
  return `€ ${formatNumber(eur, currentLang)} ($ ${formatNumber(usd, currentLang)}) ${dict.ovTodayPrefix}`;
}

function formatDurJs(mins) {
  if (mins < 60) return `${mins} min`;
  const h = Math.floor(mins / 60);
  const m = String(mins % 60).padStart(2, "0");
  return `${h}h ${m}m`;
}

window.selectItinerary = function (role, idx) {
  const dict = I18N[currentLang] || I18N.en;
  const listEl = document.getElementById("search-results-list");
  if (!listEl) return;
  const isRoundTrip = listEl.dataset.roundtrip === "true";

  if (role === "outbound") selectedOutboundIdx = idx;
  else selectedReturnIdx = idx;

  // Update visual selection state on cards
  listEl.querySelectorAll(`.itin-card[data-role="${role}"]`).forEach((card) => {
    const isSel = Number(card.dataset.idx) === idx;
    card.classList.toggle("is-selected", isSel);
    const btn = card.querySelector(".btn-select");
    if (btn) btn.textContent = isSel ? dict.btnSelected : dict.btnSelect;
  });

  if (!isRoundTrip) {
    showItineraryOverview();
    return;
  }

  if (selectedOutboundIdx !== null && selectedReturnIdx !== null) {
    showItineraryOverview();
    return;
  }

  // Round-trip with only one leg selected so far: show prompt bar & scroll to the other leg
  const bar = document.getElementById("selection-bar");
  if (bar) {
    bar.hidden = false;
    if (selectedOutboundIdx !== null && selectedReturnIdx === null) {
      bar.innerHTML = `<span>${dict.selOutboundPrompt}</span>`;
      const retSec = document.getElementById("return-section");
      if (retSec) retSec.scrollIntoView({ behavior: "smooth", block: "start" });
    } else {
      bar.innerHTML = `<span>${dict.selReturnPrompt}</span>`;
      listEl.scrollIntoView({ behavior: "smooth", block: "start" });
    }
  }
};

function cloneExpandedCard(role, idx) {
  const src = document.querySelector(`#search-results-list .itin-card[data-role="${role}"][data-idx="${idx}"]`);
  if (!src) return null;
  const clone = src.cloneNode(true);
  clone.classList.remove("is-selected");
  clone.querySelector(".select-wrap")?.remove();
  const det = clone.querySelector("details");
  if (det) det.open = true;
  return { src, clone };
}

function showItineraryOverview() {
  const dict = I18N[currentLang] || I18N.en;
  const listEl = document.getElementById("search-results-list");
  const ovEl = document.getElementById("itinerary-overview");
  const bar = document.getElementById("selection-bar");
  if (!listEl || !ovEl) return;

  const isRoundTrip = listEl.dataset.roundtrip === "true";
  const outPair = cloneExpandedCard("outbound", selectedOutboundIdx);
  if (!outPair) return;
  const retPair = isRoundTrip ? cloneExpandedCard("return", selectedReturnIdx) : null;

  const outPrice = Number(outPair.src.dataset.price || 0);
  const outComplete = outPair.src.dataset.complete === "1";
  const outDist = Number(outPair.src.dataset.dist || 0);
  const outDur = Number(outPair.src.dataset.dur || 0);
  const outDate = formatShortDate(outPair.src.dataset.date || "");

  let totalDist = outDist;
  let totalDur = outDur;
  let fareHtml = "";

  if (retPair) {
    const retPrice = Number(retPair.src.dataset.price || 0);
    const retComplete = retPair.src.dataset.complete === "1";
    const retDist = Number(retPair.src.dataset.dist || 0);
    const retDur = Number(retPair.src.dataset.dur || 0);
    totalDist += retDist;
    totalDur += retDur;

    if (outComplete && retComplete) {
      const retDisc = Math.round(retPrice * 0.8 * 100) / 100;
      const total = Math.round((outPrice + retDisc) * 100) / 100;
      fareHtml = `
        <div class="ov-fare-rows">
          <div class="ov-fare-row"><span>${dict.ovOutboundFare}</span><span class="mono">${formatRmJs(outPrice)}</span></div>
          <div class="ov-fare-row"><span>${dict.ovReturnFare}</span><span class="mono">${formatRmJs(retDisc)}</span></div>
          <div class="ov-fare-row ov-fare-total"><span>${dict.ovTotalFare}</span><span class="mono">${formatRmJs(total)}</span></div>
          <div class="ov-fare-modern">${formatModernJs(total)}</div>
        </div>
      `;
    } else {
      fareHtml = `<div class="ov-fare-modern">${dict.ovForeignNote}</div>`;
    }
  } else {
    if (outComplete) {
      fareHtml = `
        <div class="ov-fare-rows">
          <div class="ov-fare-row ov-fare-total"><span>${dict.ovTotalFare}</span><span class="mono">${formatRmJs(outPrice)}</span></div>
          <div class="ov-fare-modern">${formatModernJs(outPrice)}</div>
        </div>
      `;
    } else {
      fareHtml = `<div class="ov-fare-modern">${dict.ovForeignNote}</div>`;
    }
  }

  ovEl.innerHTML = `
    <div class="card overview-card">
      <div class="overview-header">
        <div>
          <h2 class="results-title">${dict.ovTitle}</h2>
          <div class="results-meta mono">
            ${dict.ovTotalDist}: ${formatNumber(totalDist, currentLang)} km · ${dict.ovTotalTime}: ${formatDurJs(totalDur)}
          </div>
        </div>
        <div class="overview-actions">
          <button type="button" class="btn-secondary" onclick="backToResults()">${dict.ovBack}</button>
          <button type="button" class="btn-primary" onclick="window.print()">${dict.ovPrint}</button>
        </div>
      </div>

      <div class="overview-section-label">${dict.ovOutbound} · <span class="mono">${outDate}</span></div>
      <div id="ov-out-slot"></div>

      ${retPair ? `<div class="overview-section-label" style="margin-top:1.25rem;">${dict.ovReturn} · <span class="mono">${formatShortDate(retPair.src.dataset.date || "")}</span></div><div id="ov-ret-slot"></div>` : ""}

      <div class="overview-fare-box">
        <div class="overview-fare-title">${dict.ovFareSummary}</div>
        ${fareHtml}
      </div>
    </div>
  `;

  ovEl.querySelector("#ov-out-slot").appendChild(outPair.clone);
  if (retPair) {
    ovEl.querySelector("#ov-ret-slot").appendChild(retPair.clone);
  }

  if (bar) bar.hidden = true;
  listEl.hidden = true;
  ovEl.hidden = false;
  ovEl.scrollIntoView({ behavior: "smooth", block: "start" });
}

window.backToResults = function () {
  const listEl = document.getElementById("search-results-list");
  const ovEl = document.getElementById("itinerary-overview");
  if (ovEl) ovEl.hidden = true;
  if (listEl) listEl.hidden = false;
};

window.openDepartures = function (airport, date) {
  switchTab("departures");
  if (!wasm) return;
  const ap = airport || (document.getElementById("dep-airport")?.value || "EDDI");
  const dt = date || (document.getElementById("dep-date")?.value || "1936-08-05");
  const qs = new URLSearchParams({ airport: ap, date: dt, lang: currentLang }).toString();
  document.getElementById("departures-panel").innerHTML = callWasmStr(wasm.departures_html, qs);
  syncDateDisplays();
};

window.loadDepartures = function () {
  const ap = document.getElementById("dep-airport")?.value || "EDDI";
  const dt = document.getElementById("dep-date")?.value || "1936-08-05";
  openDepartures(ap, dt);
};

window.openAirports = function () {
  switchTab("airports");
  filterAirports();
};

window.filterAirports = function () {
  if (!wasm) return;
  const q = document.getElementById("airports-filter")?.value || "";
  const qs = new URLSearchParams({ q, lang: currentLang }).toString();
  const html = callWasmStr(wasm.airports_rows_html, qs);
  const match = html.match(/^<!--COUNT:(\d+)-->/);
  if (match) {
    document.getElementById("airports-shown-count").textContent = match[1];
  }
  document.getElementById("airports-tbody").innerHTML = html;
};

// --- Custom Date / Date-Range Calendar Dialog (1935-10-06 to 1937-05-03) ---
const CAL_MIN = "1935-10-06";
const CAL_MAX = "1937-05-03";
const CAL_MONTHS_LIST = [];
for (let y = 1935, m = 10; y < 1937 || (y === 1937 && m <= 5); ) {
  CAL_MONTHS_LIST.push([y, m]);
  m++;
  if (m > 12) {
    m = 1;
    y++;
  }
}

let calState = {
  mode: "range", // "range" | "single"
  activeField: "start", // "start" | "end" | "dep"
  start: "1936-08-05",
  end: "",
};

function formatShortDate(iso) {
  if (!iso) return "";
  const [y, m, d] = iso.split("-").map(Number);
  if (currentLang === "de") {
    return `${String(d).padStart(2, "0")}.${String(m).padStart(2, "0")}.${y}`;
  }
  const monthsShort = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
  return `${d} ${monthsShort[m - 1]} ${y}`;
}

function syncDateDisplays() {
  const dict = I18N[currentLang] || I18N.en;
  const dVal = document.getElementById("date")?.value || "";
  const dEl = document.getElementById("date-display");
  if (dEl) dEl.textContent = formatShortDate(dVal) || "—";

  const rVal = document.getElementById("returnDate")?.value || "";
  const rEl = document.getElementById("returnDate-display");
  if (rEl) {
    if (rVal) {
      rEl.textContent = formatShortDate(rVal);
      rEl.classList.remove("muted-placeholder");
    } else {
      rEl.textContent = dict.calPickReturn;
      rEl.classList.add("muted-placeholder");
    }
  }

  const depVal = document.getElementById("dep-date")?.value || "";
  const depEl = document.getElementById("dep-date-display");
  if (depEl && depVal) depEl.textContent = formatShortDate(depVal);
}

window.openCalendar = function (mode, focusField) {
  calState.mode = mode;
  calState.activeField = focusField || (mode === "single" ? "dep" : "start");
  if (mode === "single") {
    calState.start = document.getElementById("dep-date")?.value || "1936-08-05";
    calState.end = "";
  } else {
    calState.start = document.getElementById("date")?.value || "1936-08-05";
    calState.end = document.getElementById("returnDate")?.value || "";
  }

  renderCalendar();
  const modal = document.getElementById("calendar-modal");
  modal.hidden = false;
  document.body.style.overflow = "hidden";

  // Scroll to active month
  const targetIso = calState.activeField === "end" && calState.end ? calState.end : calState.start;
  const ym = targetIso.slice(0, 7);
  const jump = document.getElementById("cal-month-jump");
  if (jump) jump.value = ym;
  requestAnimationFrame(() => {
    const el = document.getElementById("cal-m-" + ym);
    if (el) el.scrollIntoView({ block: "start" });
  });
};

window.closeCalendar = function () {
  const modal = document.getElementById("calendar-modal");
  if (modal) modal.hidden = true;
  document.body.style.overflow = "";
};

window.jumpCalendarMonth = function (ym) {
  const el = document.getElementById("cal-m-" + ym);
  if (el) el.scrollIntoView({ behavior: "smooth", block: "start" });
};

window.clearCalendarReturn = function () {
  calState.end = "";
  calState.activeField = "end";
  renderCalendar();
};

window.selectCalDay = function (iso) {
  if (calState.mode === "single") {
    const depInput = document.getElementById("dep-date");
    if (depInput) depInput.value = iso;
    syncDateDisplays();
    closeCalendar();
    loadDepartures();
    return;
  }

  if (calState.activeField === "start" || !calState.start || iso < calState.start) {
    calState.start = iso;
    if (calState.end && calState.end < calState.start) {
      calState.end = "";
    }
    calState.activeField = "end";
  } else {
    if (iso === calState.start) {
      calState.end = "";
    } else {
      calState.end = iso;
    }
    calState.activeField = "start";
  }
  renderCalendar();
};

window.applyCalendar = function () {
  if (calState.mode === "range") {
    document.getElementById("date").value = calState.start;
    document.getElementById("returnDate").value = calState.end;
    syncDateDisplays();
    closeCalendar();
    if (hasSearched) runSearch(true);
  } else {
    closeCalendar();
  }
};

function renderCalendar() {
  const dict = I18N[currentLang] || I18N.en;
  document.getElementById("cal-dialog-title").textContent =
    calState.mode === "single" ? dict.calTitleSingle : dict.calTitleRange;

  // Summary pills (only in range mode)
  const summary = document.getElementById("cal-summary");
  const footer = document.getElementById("cal-footer");
  if (calState.mode === "range") {
    summary.style.display = "flex";
    footer.style.display = "flex";
    summary.innerHTML = `
      <button type="button" class="cal-pill ${calState.activeField === "start" ? "active" : ""}" onclick="calState.activeField='start'; renderCalendar();">
        ${dict.lblDate}
        <strong class="mono">${formatShortDate(calState.start)}</strong>
      </button>
      <button type="button" class="cal-pill ${calState.activeField === "end" ? "active" : ""}" onclick="calState.activeField='end'; renderCalendar();">
        ${dict.lblReturnDate}
        <strong class="mono">${calState.end ? formatShortDate(calState.end) : dict.calPickReturn}</strong>
      </button>
    `;
  } else {
    summary.style.display = "none";
    footer.style.display = "none";
  }

  // Month jump dropdown
  const jump = document.getElementById("cal-month-jump");
  const prevJump = jump.value;
  jump.innerHTML = CAL_MONTHS_LIST.map(([y, m]) => {
    const ym = `${y}-${String(m).padStart(2, "0")}`;
    return `<option value="${ym}">${dict.calMonths[m - 1]} ${y}</option>`;
  }).join("");
  if (prevJump) jump.value = prevJump;

  // Weekday header (Monday -> Sunday)
  document.getElementById("cal-weekdays").innerHTML = dict.calWeekdays
    .map((d) => `<div>${d}</div>`)
    .join("");

  // Month grids
  const minIso = wasmMeta?.earliestDate || CAL_MIN;
  const maxIso = wasmMeta?.latestDate || CAL_MAX;
  let html = "";
  for (const [y, m] of CAL_MONTHS_LIST) {
    const ym = `${y}-${String(m).padStart(2, "0")}`;
    const firstDow = (new Date(Date.UTC(y, m - 1, 1)).getUTCDay() + 6) % 7; // 0=Mon..6=Sun
    const daysInMonth = new Date(Date.UTC(y, m, 0)).getUTCDate();

    html += `<div class="cal-month" id="cal-m-${ym}"><div class="cal-month-title">${dict.calMonths[m - 1]} ${y}</div><div class="cal-grid">`;
    for (let i = 0; i < firstDow; i++) {
      html += `<div class="cal-empty"></div>`;
    }
    for (let d = 1; d <= daysInMonth; d++) {
      const iso = `${ym}-${String(d).padStart(2, "0")}`;
      const disabled = iso < minIso || iso > maxIso;
      const isStart = iso === calState.start;
      const isEnd = calState.end && iso === calState.end;
      const inRange = calState.end && iso > calState.start && iso < calState.end;
      let cls = "cal-day";
      if (isStart || isEnd) cls += " selected";
      else if (inRange) cls += " in-range";
      html += `<button type="button" class="${cls}" ${disabled ? "disabled" : `onclick="selectCalDay('${iso}')"`}>${d}</button>`;
    }
    html += `</div></div>`;
  }
  document.getElementById("cal-months").innerHTML = html;
}

document.addEventListener("keydown", (e) => {
  if (e.key === "Escape" && !document.getElementById("calendar-modal")?.hidden) {
    closeCalendar();
  }
});

document.addEventListener("DOMContentLoaded", initWasm);
