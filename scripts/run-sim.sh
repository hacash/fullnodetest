#!/usr/bin/env bash
# Every simulation starts a fresh in-memory node. A busy listener fails startup.
set -euo pipefail
cd "$(dirname "$0")/.."
config="${1:-fullnodetest.sim.ini}"
[[ -f "$config" ]] || { echo "config not found: $config" >&2; exit 1; }
export FULLNODETEST_CONFIG="$(realpath "$config")"
# The simulation submits blocks serially, but successive commits may run on
# different HTTP workers. Share glibc's arena so they can reuse freed rows.
if [[ "$OSTYPE" == linux* ]]; then
    export MALLOC_ARENA_MAX="${MALLOC_ARENA_MAX-1}"
fi
exec "${FULLNODETEST_BIN:-${CARGO_TARGET_DIR:-target}/debug/fullnodetest}"
