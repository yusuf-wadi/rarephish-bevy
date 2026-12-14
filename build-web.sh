#!/usr/bin/env bash
# Builds the browser version into dist/web. Needs:
#   rustup target add wasm32-unknown-unknown
#   cargo install wasm-bindgen-cli --version <the wasm-bindgen version in Cargo.lock>
set -euo pipefail
cd "$(dirname "$0")"
cargo build --profile wasm-release --target wasm32-unknown-unknown
rm -rf dist/web && mkdir -p dist/web/assets
wasm-bindgen --target web --no-typescript --out-dir dist/web --out-name rarephish \
  target/wasm32-unknown-unknown/wasm-release/rarephish-bevy.wasm
cp web/index.html dist/web/
cp -r assets/fonts assets/data dist/web/assets/
echo "Built dist/web. Serve it with any static server, e.g. python3 -m http.server -d dist/web"
