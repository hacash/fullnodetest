#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
target=$(cargo metadata --no-deps --format-version 1 | python3 -c 'import json, sys; print(json.load(sys.stdin)["target_directory"])')
work=$(mktemp -d)
trap 'rm -rf -- "$work"' EXIT
cargo run --locked --offline --example vector >"$work/vector.json"
cargo build --locked --offline --target wasm32-unknown-unknown --lib
wasm-bindgen --target nodejs --out-dir "$work" "$target/wasm32-unknown-unknown/debug/derived_wallet.wasm"
node ./verify.cjs "$work/derived_wallet.js" "$work/vector.json"
