#!/usr/bin/env bash
# Test a consumer graph without the default hosts or their dependencies.
set -euo pipefail
cd "$(dirname "$0")/../.."
scratch=$(mktemp -d)
trap 'rm -r -- "$scratch"' EXIT
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$scratch/target}"
# Omit both Tokio host crates, the node and all of its protocol sources.
tar --exclude=.git --exclude=target --exclude=node_modules --exclude=adapters/tokio \
    -cf - kit/Cargo.toml kit/runtime kit/adapters/http1 kit/adapters/runtime-async \
    explorer hascan fullnodetest/runtime-consumer | tar -xf - -C "$scratch"
cd "$scratch/fullnodetest/runtime-consumer"
deps=$(cargo tree --locked --workspace --all-features --prefix none -e normal,build,dev "$@")
if grep -E '^(tokio|tokio-util|axum|runtime-tokio|http-axum|explorer-tokio|reqwest|hyper) v' <<<"$deps"; then
    echo "The independent Explorer consumer includes a Tokio dependency" >&2
    exit 1
fi
echo "No Tokio or Axum in the complete consumer graph"
cargo test --locked "$@"
