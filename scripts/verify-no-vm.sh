#!/usr/bin/env bash
# Prove the independent chain builds and runs with no HVM or mainnet sources.
set -euo pipefail
root=$(cd "$(dirname "$0")/../.." && pwd)
scratch=$(mktemp -d)
trap 'rm -rf -- "$scratch"' EXIT
cd "$root"
tar --exclude=.git --exclude=target --exclude=node_modules -cf - base protocol kit \
    fullnodetest/scripts/test-workspace.py fullnodetest/{base,protocol,kit}-tests |
    tar -xf - -C "$scratch"
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$scratch/target}"
cd "$scratch"
unset HARDENING_FULLNODE_ROOT
for workspace in base protocol kit; do
    (cd "$workspace" && cargo check --locked --workspace --all-features "$@")
    python3 fullnodetest/scripts/test-workspace.py "$workspace" test --locked --workspace --all-features "$@"
done
