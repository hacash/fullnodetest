#!/usr/bin/env bash
# ============================================================================
# run-hardening.sh — single hardening gate entry (HARDENING H15, plan §H15.1).
#
# Two tiers:
#   --fast  (budget <= 8 min):  the full fitshc-tests CLI/contract suite
#                               (ft workspace) + fullnode vm/fitshc unit tests.
#                               Explicitly EXCLUDES the defi-tests/run-all.sh
#                               long entries and any on-chain simulation.
#   --full  (budget <= 25 min): --fast + defi-tests/run-all.sh (the gate of
#                               record, 19 entries x 2 modes) + a run-sim.sh
#                               on-chain probe (scripts/sim-probe.sh).
#
# Every stage is timeboxed and timed; a PASS/FAIL summary table is printed and
# the script exits non-zero if any stage failed. Wall-clock budget overruns
# are reported as BUDGET lines (advisory for the D-budgets, they do not flip
# the exit code).
#
# Root resolution: locates itself via $0 so it works from the ft worktree
# root, the ft main checkout, or anywhere:
#   FT_ROOT = directory containing scripts/
#   FN_ROOT = HARDENING_FULLNODE_ROOT override, else the sibling `fullnode`
#             checkout of FT_ROOT's parent (main-checkout layout), else
#             FT_ROOT/.. (lane worktree layout, fullnode beside fullnodetest).
#
# Usage: bash scripts/run-hardening.sh [--fast|--full] [--keep-going]
# Exit: 0 all stages green, 1 stage failure, 2 setup error.
# ============================================================================
set -u -o pipefail

TIER=fast
while [ $# -gt 0 ]; do
  case "$1" in
    --fast) TIER=fast; shift ;;
    --full) TIER=full; shift ;;
    --keep-going) KEEP_GOING=1; shift ;;
    *) echo "run-hardening.sh: unknown arg: $1" >&2; exit 2 ;;
  esac
done
KEEP_GOING=${KEEP_GOING:-0}

SCRIPT_DIR=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd) || exit 2
FT_ROOT=$(cd "$SCRIPT_DIR/.." && pwd) || exit 2
FN_ROOT_CANDIDATES="${HARDENING_FULLNODE_ROOT:-} $FT_ROOT/../fullnode $FT_ROOT/.."
FN_ROOT=""
for cand in $FN_ROOT_CANDIDATES; do
  if [ -f "$cand/vm/Cargo.toml" ]; then FN_ROOT=$(cd "$cand" && pwd); break; fi
done
[ -f "$FT_ROOT/Cargo.toml" ] || { echo "run-hardening.sh: no Cargo.toml at $FT_ROOT" >&2; exit 2; }
if [ -z "$FN_ROOT" ]; then
  echo "run-hardening.sh: could not locate the fullnode workspace (tried: $FN_ROOT_CANDIDATES)" >&2
  echo "  (set HARDENING_FULLNODE_ROOT to the fullnode checkout)" >&2
  exit 2
fi

DATE=$(date +%Y-%m-%d)
OUTDIR="$FT_ROOT/target/hardening/$DATE"
mkdir -p "$OUTDIR" || exit 2
[ "$TIER" = fast ] && BUDGET=480 || BUDGET=1500

echo "======================================================================"
echo " run-hardening.sh [$TIER]  FT_ROOT=$FT_ROOT"
echo "                           FN_ROOT=$FN_ROOT"
echo " budget: ${BUDGET}s wall ; logs: $OUTDIR"
echo "======================================================================"

FAILED=0
RESULTS=()
WALL_START=$(date +%s)

# stage NAME TIMEOUT SECONDS COMMAND-STRING — runs `bash -c "$cmd"` with the
# stage cwd embedded in the command string; output to $OUTDIR/<name>.log.
stage() {
  local name="$1" tmo="$2" cmd="$3"
  local log="$OUTDIR/$name.log" s e rc res
  printf -- "- stage %-16s " "$name"
  s=$(date +%s)
  timeout -k 30 "$tmo" bash -c "$cmd" >"$log" 2>&1
  rc=$?
  e=$(date +%s)
  if [ "$rc" -eq 0 ]; then
    res=PASS
  elif [ "$rc" -eq 124 ]; then
    res="FAIL(timeout>${tmo}s)"
    FAILED=1
  elif [ "$rc" -eq 137 ]; then
    # SIGKILL'd child: the hang guard's -k, the OOM killer, or an external
    # kill — distinct from a timeout so the summary is readable.
    res="FAIL(killed-sigkill)"
    FAILED=1
  else
    res=FAIL
    FAILED=1
  fi
  RESULTS+=("$name|$((e - s))|$res")
  echo "$res ($((e - s))s)  log=$log"
  if [ "$res" != "PASS" ]; then
    tail -20 "$log" | sed 's/^/    | /'
    if [ "$KEEP_GOING" -ne 1 ]; then
      echo "  (stage failed; stop — rerun with --keep-going to continue)"
      # fall through to summary; remaining stages are skipped below
      return 1
    fi
  fi
  return 0
}

# c9_gates cross-run record pin: the hard-rp lane re-pinned the records for
# fullnode b763451e (orchestration 2026-12-07/08), so the gate enforces the
# pin again — NO C9G_PIN_RECORDS exemption here anymore. The pin lives in
# target/tmp/c9g-records/ (untracked, per-checkout); a fresh clone's first
# run seeds it. Context: fitshc-tests/tests/c9_gates.rs:450-455.
C9G_EXEMPT=""

if [ "$TIER" = fast ] || [ "$TIER" = full ]; then
  # --no-fail-fast: the gate reports the WHOLE failure surface (one known-red
  # binary must not mask the rest), matching run-all.sh / ci-34.sh semantics.
  # Stage timeouts are HANG GUARDS (generous), not the tier budget — the
  # budget is the advisory wall-clock check in the summary. The ft suite's
  # fresh-build corpus binaries are slow under 7-lane load, hence 2400s.
  stage ft_fitshc_tests 2400 \
    "cd '$FT_ROOT' && $C9G_EXEMPT cargo test -p fitshc-tests -j3 --offline --no-fail-fast" \
    || { SKIP_REST=1; }
  [ "${SKIP_REST:-0}" -eq 0 ] && \
  stage fn_vm_fitshc_tests 600 \
    "cd '$FN_ROOT' && cargo test -p vm -p fitshc -j3 --offline --no-fail-fast" \
    || { SKIP_REST=1; }
fi

if [ "$TIER" = full ] && [ "${SKIP_REST:-0}" -eq 0 ]; then
  stage defi_run_all 900 \
    "cd '$FT_ROOT' && bash defi-tests/run-all.sh" \
    || { SKIP_REST=1; }
  [ "${SKIP_REST:-0}" -eq 0 ] && \
  stage sim_build 900 \
    "cd '$FT_ROOT' && cargo build -p fullnodetest -j3 --offline" \
    || { SKIP_REST=1; }
  [ "${SKIP_REST:-0}" -eq 0 ] && \
  stage sim_probe "${HARDENING_SIM_PROBE_TIMEOUT_OVERRIDE:-600}" \
    "bash '$SCRIPT_DIR/sim-probe.sh'" \
    || { SKIP_REST=1; }
fi

# ---------------------------------------------------------------------------
# Summary table + budget verdict
# ---------------------------------------------------------------------------
WALL_END=$(date +%s)
WALL=$((WALL_END - WALL_START))
echo "======================================================================"
echo " run-hardening [$TIER] summary"
echo "======================================================================"
printf '%-22s %10s  %s\n' STAGE SECONDS RESULT
for r in "${RESULTS[@]}"; do
  IFS='|' read -r n s res <<<"$r"
  printf '%-22s %10s  %s\n' "$n" "$s" "$res"
done
if [ "$WALL" -le "$BUDGET" ]; then
  echo " budget: ${WALL}s <= ${BUDGET}s  OK"
else
  echo " budget: ${WALL}s > ${BUDGET}s  BUDGET-EXCEEDED (advisory)"
fi
# Test-case tally across stage logs ("test result: ok. N passed; M failed").
total_passed=0
for log in "$OUTDIR"/*.log; do
  [ -f "$log" ] || continue
  n=$(grep -oE '[0-9]+ passed' "$log" | grep -oE '[0-9]+' | awk '{s+=$1} END {print s+0}')
  total_passed=$((total_passed + n))
done
echo " tests passed (cargo stages, summed): $total_passed"
if [ "$FAILED" -eq 0 ]; then
  echo " GATE: GREEN"
else
  echo " GATE: RED"
fi
echo "======================================================================"
[ "$FAILED" -eq 0 ] || exit 1
exit 0
