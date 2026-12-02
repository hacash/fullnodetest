#!/usr/bin/env bash
# ============================================================================
# DEFITEST run-all — single acceptance gate for the DeFi test corpus.
#
# For every entry (*.test.fitsh) run two modes:
#   - default
#   - --locked
# plus preflight (entry/lock/state present), old-asset leftovers,
# .testvariant leftovers, and a zero-write check over defi-tests/.
#
# Usage: bash defi-tests/run-all.sh
# Exit 0 iff all 2N runs pass, no leftovers, and zero writes.
# This script is read-only: it never blesses or writes test assets.
# ============================================================================
set -u -o pipefail

FT_ROOT=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd) || exit 1
DE="$FT_ROOT/defi-tests"

CARGO=(cargo run --release -p fitshc-runner --offline --)

FAIL=0
TMP=$(mktemp -d) || exit 1
trap 'rm -rf "$TMP"' EXIT

# Zero-write baseline: any defi-tests file newer than this stamp is a write.
STAMP="$TMP/zero-write.stamp"
touch "$STAMP"

# ---------------------------------------------------------------------------
# 1. Entry matrix: group|label|file|state (explicit file form from FT root).
#    The lock is <file-full-name>.lock.
# ---------------------------------------------------------------------------
NEW_ENTRIES=(
  "smoke|smoke|smoke/smoke.test.fitsh|smoke/state.json"
  "core|PoolCore|core/PoolCore.test.fitsh|core/state.json"
  "flashloan|FlashLoanPool|flashloan/FlashLoanPool.test.fitsh|flashloan/state.json"
  "flashloan|FlashLoanBase|flashloan/FlashLoanBase.test.fitsh|flashloan/state.json"
  "flashloan|rejects(construct-negative)|flashloan/rejects.test.fitsh|flashloan/state.json"
  "cpmm|PoolAssetPairCpmmBase|cpmm/PoolAssetPairCpmmBase.test.fitsh|cpmm/state.json"
  "cpmm|PoolAssetPair(shell-section)|cpmm/PoolAssetPair.test.fitsh|cpmm/state_shell.json"
  "fragment|HACDFragment(main)|fragment/HACDFragment.test.fitsh|fragment/state.json"
  "fragment|HACDFragment.nometa|fragment/HACDFragment.nometa.test.fitsh|fragment/state.nometa.json"
  "fragment|HACDFragment.negcap|fragment/HACDFragment.negcap.test.fitsh|fragment/state.negcap.json"
  "fragment|HACDFragment.negdec|fragment/HACDFragment.negdec.test.fitsh|fragment/state.negdec.json"
  "fragment|HACDFragment.negdia|fragment/HACDFragment.negdia.test.fitsh|fragment/state.negdia.json"
  "fragment|HACDFragment.negshort|fragment/HACDFragment.negshort.test.fitsh|fragment/state.negshort.json"
  "bridge|HACDLabsBridge|bridge/HACDLabsBridge.test.fitsh|bridge/state.json"
  "m0|bridge(WP-S0 gate)|m0/bridge.test.fitsh|bridge/state.json"
  "assetmeta|HACDFragment|assetmeta/HACDFragment.test.fitsh|assetmeta/fragment.state.json"
  "assetmeta|HACDLabsBridge|assetmeta/HACDLabsBridge.test.fitsh|assetmeta/bridge.state.json"
  "assetmeta|FlashLoanBase|assetmeta/FlashLoanBase.test.fitsh|assetmeta/amm.state.json"
  "exitobs|ExitObs(exit-observation golden)|exitobs/exitobs.test.fitsh|exitobs/state.json"
)

n_entries=${#NEW_ENTRIES[@]}
n_runs=$((n_entries * 2))

echo "======================================================================"
echo " DEFITEST run-all: $n_entries entries x 2 modes = $n_runs runs"
echo "                  + preflight + leftover checks + zero-write check"
echo " FT_ROOT = $FT_ROOT"
echo "======================================================================"

# Preflight: N files + N locks + states present (read-only).
miss=0
for e in "${NEW_ENTRIES[@]}"; do
  IFS='|' read -r grp label f st <<<"$e"
  [ -f "$DE/$f" ]      || { echo " **missing entry**: defi-tests/$f";   miss=$((miss+1)); }
  [ -f "$DE/$f.lock" ] || { echo " **missing lock**: defi-tests/$f.lock"; miss=$((miss+1)); }
  [ -f "$DE/$st" ]     || { echo " **missing state**: defi-tests/$st";  miss=$((miss+1)); }
done
if [ "$miss" -ne 0 ]; then
  echo " **FAILED**: preflight missing $miss item(s)"
  exit 1
fi
echo " preflight: $n_entries entries + $n_entries locks + states all present"

# Old step-DSL assets must be gone.
old_assets=$(find "$DE" \( -name '*.test.lock' -o -path "$DE/m1" -o -name 'fragment-b1-*' -o -name 'fragment-b2-repro*' \) -print 2>/dev/null | wc -l)
if [ "$old_assets" -ne 0 ]; then
  find "$DE" \( -name '*.test.lock' -o -path "$DE/m1" -o -name 'fragment-b1-*' -o -name 'fragment-b2-repro*' \) -print
  echo " **FAILED**: $old_assets old step-DSL asset(s) remain"
  exit 1
fi
echo " preflight: old step-DSL assets cleared"
echo

run_mode() { # $1=workdir; shift; remaining = fitshc args
  local dir="$1"; shift
  local out rc summary p f
  out=$(cd "$dir" && "${CARGO[@]}" test "$@" 2>&1); rc=$?
  summary=$(printf '%s\n' "$out" | grep -E -o -- '--- [0-9]+ passed(, [0-9]+ failed)?' | tail -1)
  p=$(printf '%s' "$summary" | grep -E -o '[0-9]+ passed' | grep -E -o '[0-9]+')
  f=$(printf '%s' "$summary" | grep -E -o '[0-9]+ failed' | grep -E -o '[0-9]+')
  f=${f:-0}
  if [ "$rc" -eq 0 ] && [ -n "${p:-}" ] && [ "$f" -eq 0 ] && [ "$p" -gt 0 ]; then
    echo "$p passed"
  else
    printf '%s\n' "$out" | tail -25 >&2
    echo "FAILED(rc=$rc)"
    return 1
  fi
}

# ---------------------------------------------------------------------------
# 2. Entry matrix: N entries x (default + --locked)
# ---------------------------------------------------------------------------
echo "----------------------------------------------------------------------"
echo " entries: $n_entries x (default + --locked)"
echo "----------------------------------------------------------------------"
idx=0
new_green=0
for e in "${NEW_ENTRIES[@]}"; do
  idx=$((idx + 1))
  IFS='|' read -r grp label f st <<<"$e"
  printf '[%2d/%d] %-9s %-30s ' "$idx" "$n_entries" "$grp" "$label"
  d=$(run_mode "$FT_ROOT" "defi-tests/$f" --state "defi-tests/$st")
  l=$(run_mode "$FT_ROOT" "defi-tests/$f" --state "defi-tests/$st" --locked)
  ok_d=0; ok_l=0
  [[ "$d" == *FAILED* ]] || ok_d=1
  [[ "$l" == *FAILED* ]] || ok_l=1
  if [ "$ok_d" -eq 1 ] && [ "$ok_l" -eq 1 ]; then
    echo "PASS default=$d locked=$l"
    new_green=$((new_green + 2))
  else
    echo "**FAIL** default=$d locked=$l"
    FAIL=1
  fi
done
echo

# ---------------------------------------------------------------------------
# 3. .testvariant leftovers
# ---------------------------------------------------------------------------
tv=$(find "$DE" -name '*.testvariant*' -print 2>/dev/null | wc -l)
if [ "$tv" -eq 0 ]; then
  echo " .testvariant leftovers: 0 (ok)"
else
  find "$DE" -name '*.testvariant*' -print
  echo " .testvariant leftovers: $tv (**FAIL**)"
  FAIL=1
fi
echo

# ---------------------------------------------------------------------------
# 4. Zero-write check
# ---------------------------------------------------------------------------
zw=$(find "$DE" -type f -newer "$STAMP" -print 2>/dev/null | wc -l)
if [ "$zw" -eq 0 ]; then
  echo " zero-write check: defi-tests untouched (ok)"
else
  find "$DE" -type f -newer "$STAMP" -print
  echo " zero-write check: **FAIL** ($zw files written)"
  FAIL=1
fi
echo "----------------------------------------------------------------------"

if [ "$FAIL" -eq 0 ]; then
  echo " ALL GREEN: $new_green/$n_runs runs + 0 leftovers + zero writes"
  exit 0
else
  echo " **FAILED**"
  exit 1
fi
