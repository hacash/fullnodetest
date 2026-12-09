#!/usr/bin/env bash
# ============================================================================
# sim-probe.sh — L5 on-chain probe used by run-hardening.sh --full (H15).
#
# Boots the local fullnodetest binary via scripts/run-sim.sh with the sim ini,
# waits until the autotest phase finishes and the node actually SERVES on
# 127.0.0.1:18088 (the server comes up only after autotest completes), then
# tears everything down. Zero-residue: kills the whole process group and
# removes the sim data dir on exit.
#
# A crash or early exit of the node (e.g. autotest failures aborting startup)
# fails the probe immediately with the log tail.
#
# Env:
#   HARDENING_SIM_PROBE_TIMEOUT  seconds to wait for the server port
#                                (default 600)
#
# Usage: bash scripts/sim-probe.sh [config-ini]   (default fullnodetest.sim.ini)
# Exit: 0 probe green, 1 probe red, 2 setup error.
# ============================================================================
set -u -o pipefail

SCRIPT_DIR=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd) || exit 2
FT_ROOT=$(cd "$SCRIPT_DIR/.." && pwd) || exit 2
CONFIG="${1:-fullnodetest.sim.ini}"
[ -f "$FT_ROOT/$CONFIG" ] || { echo "sim-probe: config not found: $FT_ROOT/$CONFIG" >&2; exit 2; }
BIN="$FT_ROOT/target/debug/fullnodetest"
[ -x "$BIN" ] || { echo "sim-probe: $BIN missing — build it first (cargo build -p fullnodetest)" >&2; exit 2; }
command -v curl >/dev/null 2>&1 || { echo "sim-probe: curl required" >&2; exit 2; }

PROBE_TIMEOUT=${HARDENING_SIM_PROBE_TIMEOUT:-600}
LOGDIR="$FT_ROOT/target/hardening"
mkdir -p "$LOGDIR" || exit 2
LOG="$LOGDIR/sim-probe-$(date +%Y%m%d-%H%M%S).log"
echo "sim-probe: config=$CONFIG timeout=${PROBE_TIMEOUT}s log=$LOG"

PGID=""
cleanup() {
  if [ -n "$PGID" ]; then
    kill -- -"$PGID" 2>/dev/null || true
    sleep 1
    kill -9 -- -"$PGID" 2>/dev/null || true
  fi
  # Belt and braces: the node thread never exits voluntarily (run-sim.sh note).
  pkill -f "$FT_ROOT/target/debug/fullnodetest" 2>/dev/null || true
  rm -rf "$FT_ROOT/testnet_data_sim"
}
trap cleanup EXIT INT TERM

# Own process group so teardown can reap the exec'd node reliably.
setsid bash "$FT_ROOT/scripts/run-sim.sh" "$CONFIG" >"$LOG" 2>&1 &
pid=$!
PGID=$(ps -o pgid= -p "$pid" 2>/dev/null | tr -d ' ')
echo "sim-probe: launched pid=$pid pgid=${PGID:-?}"

deadline=$(( $(date +%s) + PROBE_TIMEOUT ))
while [ "$(date +%s)" -lt "$deadline" ]; do
  if ! kill -0 "$pid" 2>/dev/null; then
    wait "$pid"; rc=$?
    # The sim autotest mode runs the whole on-chain test battery headless and
    # exits — it never serves on 18088 (orchestrator correction 2026-12-08:
    # the previous "port accepting TCP" criterion produced a FALSE PASS when
    # a stale listener from an earlier probe occupied the port). PASS needs:
    # clean rc=0 + the completed battery report + zero autotest FAIL lines.
    if [ "$rc" -eq 0 ] \
       && grep -q "Testing completed" "$LOG" \
       && ! grep -qE "\[AutoTest\] .* - FAIL" "$LOG"; then
      echo "sim-probe: autotest battery completed rc=0"
      grep -cE "\[AutoTest\] .* - PASS" "$LOG" | sed 's/^/  | autotest PASS lines: /'
      grep -E "Report saved" "$LOG" | tail -1 | sed 's/^/  | /'
      echo "sim-probe: PASS"
      exit 0
    fi
    echo "sim-probe: run-sim exited rc=$rc (incomplete battery)" >&2
    grep -E "\[AutoTest\] .* - FAIL" "$LOG" | tail -5 | sed 's/^/  | /' >&2
    tail -10 "$LOG" | sed 's/^/  | /' >&2
    exit 1
  fi
  sleep 5
done

echo "sim-probe: TIMEOUT after ${PROBE_TIMEOUT}s — port 18088 never served" >&2
tail -30 "$LOG" | sed 's/^/  | /' >&2
exit 1
