#!/usr/bin/env bash
# Builds the demo page into _site.
set -euo pipefail
cd "$(dirname "$0")/.."
cargo build --locked --release --target wasm32-unknown-unknown -p everyname-js
wasm-bindgen --target web --out-name everyname --out-dir _site/pkg target/wasm32-unknown-unknown/release/everyname_js.wasm
mkdir -p _site/testdata
cp demo/index.html demo/app.js demo/style.css demo/notes.hu.json bindings/javascript/cases.mjs _site/
cp testdata/{names,keys,invalid,hostile}.json _site/testdata/
