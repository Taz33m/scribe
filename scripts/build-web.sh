#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-target}"
cargo build --locked --release --target wasm32-unknown-unknown --lib
wasm-bindgen --target web --no-typescript --out-dir web/pkg --out-name scribe \
  "$CARGO_TARGET_DIR/wasm32-unknown-unknown/release/scribe.wasm"
cp example.md web/pkg/example.md
