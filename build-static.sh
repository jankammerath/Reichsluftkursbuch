#!/usr/bin/env bash
set -euo pipefail

CARGO="${CARGO:-$HOME/.cargo/bin/cargo}"
if ! command -v "$CARGO" >/dev/null 2>&1; then
  CARGO="cargo"
fi

"$CARGO" build --target wasm32-unknown-unknown --release
cp target/wasm32-unknown-unknown/release/reichsluftkursbuch.wasm site/reichsluftkursbuch.wasm
cp web/static/style.css site/style.css

echo "Static site ready in site/:"
ls -lh site/
