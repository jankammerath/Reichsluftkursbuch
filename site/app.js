// Reichsluftkursbuch — Static WebAssembly Frontend (Rust WASM + Vanilla JS)
let wasm = null;
const encoder = new TextEncoder();
const decoder = new TextDecoder("utf-8");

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

    const meta = JSON.parse(readWasmString(wasm.init_json()));
    document.getElementById("stat-airports").textContent = meta.activeAirportCount;
    document.getElementById("stat-flights").textContent = meta.flightCount;
    document.getElementById("stat-prices").textContent = meta.priceRuleCount;
    document.getElementById("stat-range").textContent = `${meta.earliestDate} – ${meta.latestDate}`;
    document.getElementById("tab-airports-count").textContent = meta.airportCount;

    document.getElementById("from").innerHTML = meta.optionsFrom;
    document.getElementById("to").innerHTML = meta.optionsTo;

    applyUrlParams();
  } catch (err) {
    console.error("Failed to load Reichsluftkursbuch WASM:", err);
    document.getElementById("results").innerHTML =
      `<div class="alert-error">Fehler beim Laden des WebAssembly-Moduls: ${err.message}</div>`;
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
  const params = new URLSearchParams({
    from: document.getElementById("from").value,
    to: document.getElementById("to").value,
    date: document.getElementById("date").value,
    returnDate: document.getElementById("returnDate").value,
    maxStops: document.getElementById("maxStops").value,
    sort: document.getElementById("sort").value,
  });
  const qs = params.toString();
  document.getElementById("results").innerHTML = callWasmStr(wasm.search_html, qs);
  if (pushUrl) {
    const url = `${window.location.pathname}?${qs}`;
    window.history.pushState({}, "", url);
  }
};

window.openDepartures = function (airport, date) {
  switchTab("departures");
  if (!wasm) return;
  const ap = airport || (document.getElementById("dep-airport")?.value || "EDDI");
  const dt = date || (document.getElementById("dep-date")?.value || "1936-08-05");
  const qs = new URLSearchParams({ airport: ap, date: dt }).toString();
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
  const html = callWasmStr(wasm.airports_rows_html, q);
  const match = html.match(/^<!--COUNT:(\d+)-->/);
  if (match) {
    document.getElementById("airports-shown-count").textContent = match[1];
  }
  document.getElementById("airports-tbody").innerHTML = html;
};

document.addEventListener("DOMContentLoaded", initWasm);
