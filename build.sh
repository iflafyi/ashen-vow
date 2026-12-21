#!/bin/sh
# Build the web version into web/ (open web/index.html through any static server)
set -e
cd "$(dirname "$0")"
cargo build --release --target wasm32-unknown-unknown
cp target/wasm32-unknown-unknown/release/ashen-vow.wasm web/game.wasm
