#!/usr/bin/env bash
# Run the in-memory simulation to completion and check the actual test results.
set -euo pipefail
cd "$(dirname "$0")/.."
config="${1:-fullnodetest.sim.ini}"
limit="${HARDENING_SIM_PROBE_TIMEOUT:-2400}"
mkdir -p target/hardening
log=$(mktemp target/hardening/sim-probe-XXXXXX.log)
echo "sim-probe: $config (timeout ${limit}s, log $log)"
if timeout --kill-after=5 "$limit" scripts/run-sim.sh "$config" >"$log" 2>&1 &&
   grep -q 'Testing completed' "$log" &&
   grep -qE '\[AutoTest\] .* - PASS' "$log" &&
   ! grep -qE '\[AutoTest\] .* - FAIL' "$log"; then
    echo "sim-probe: $(grep -cE '\[AutoTest\] .* - PASS' "$log") tests passed"
else
    tail -20 "$log" >&2
    exit 1
fi
