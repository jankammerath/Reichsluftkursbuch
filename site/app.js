// Reichsluftkursbuch — Static WebAssembly Frontend (Rust WASM + Vanilla JS)
let wasm = null;
let wasmMeta = null;
let currentTab = "search";
let hasSearched = false;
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
    lblMaxStops: "Max. Umstiege:",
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
    optSortStops: "Wenigste Umstiege",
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
}

window.setLanguage = function (lang) {
  if (lang !== "en" && lang !== "de") return;
  currentLang = lang;
  try {
    localStorage.setItem("rlkb_lang", lang);
  } catch (_) {}
  applyTranslations();

  if (!wasm) return;
  if (currentTab === "search" && hasSearched) {
    runSearch(false);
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

  if (params.has("from") && params.has("to") && params.has("date")) {
    runSearch(false);
  }
}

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
  runSearch(true);
};

window.quickSearch = function (from, to, date) {
  switchTab("search");
  document.getElementById("from").value = from;
  document.getElementById("to").value = to;
  document.getElementById("date").value = date;
  document.getElementById("returnDate").value = "";
  runSearch(true);
};

window.runSearch = function (pushUrl) {
  if (!wasm) return;
  hasSearched = true;
  const params = new URLSearchParams({
    from: document.getElementById("from").value,
    to: document.getElementById("to").value,
    date: document.getElementById("date").value,
    returnDate: document.getElementById("returnDate").value,
    maxStops: document.getElementById("maxStops").value,
    sort: document.getElementById("sort").value,
    lang: currentLang,
  });
  document.getElementById("results").innerHTML = callWasmStr(wasm.search_html, params.toString());
  if (pushUrl) {
    params.delete("lang");
    const url = `${window.location.pathname}?${params.toString()}`;
    window.history.pushState({}, "", url);
  }
};

window.openDepartures = function (airport, date) {
  switchTab("departures");
  if (!wasm) return;
  const ap = airport || (document.getElementById("dep-airport")?.value || "EDDI");
  const dt = date || (document.getElementById("dep-date")?.value || "1936-08-05");
  const qs = new URLSearchParams({ airport: ap, date: dt, lang: currentLang }).toString();
  document.getElementById("departures-panel").innerHTML = callWasmStr(wasm.departures_html, qs);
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

document.addEventListener("DOMContentLoaded", initWasm);
