#!/usr/bin/env bash
# ============================================================================
# ci-34.sh — the CI form of the acceptance matrix (FIX WP8b F8.8)
#
# Runs the SAME 17 entries × 2 modes = 34 runs as `defi-tests/run-all.sh`
# (the gate of record), additionally writing one JUnit XML report per run so
# the CI job can upload them. Read-only in both modes: the default mode just
# compares against the committed locks (`--locked` is the same comparison in
# strict mode), nothing is blessed.
#
# KEEP THE MATRIX IN SYNC with `defi-tests/run-all.sh` (NEW_ENTRIES). The
# corpus remains the source of truth; this script exists because run-all.sh
# is read-only for the FIX workstream and does not emit JUnit reports.
#
# ENVIRONMENT:
#   FITSHC_FT_ROOT   corpus repository root (required; the checkout that
#                    carries defi-tests/ and fitshc-runner)
#   FITSHC_JUNIT_DIR report directory (default: $PWD/fitshc-reports)
#   CARGO            cargo binary (default: cargo)
#
# EXIT: 0 all 34 runs green; 1 otherwise (every run is attempted).
# ============================================================================
set -u -o pipefail

if [ -z "${FITSHC_FT_ROOT:-}" ]; then
    echo "ci-34: set FITSHC_FT_ROOT to the fullnodetest checkout" >&2
    exit 2
fi
FT_ROOT=$(cd "$FITSHC_FT_ROOT" && pwd) || exit 1
DE="$FT_ROOT/defi-tests"
CARGO=${CARGO:-cargo}
JUNIT_DIR=${FITSHC_JUNIT_DIR:-"$PWD/fitshc-reports"}
mkdir -p "$JUNIT_DIR" || exit 1

# group|label|file|state  (mirrors run-all.sh NEW_ENTRIES)
NEW_ENTRIES=(
  "smoke|smoke|smoke/smoke.test.fitsh|smoke/state.json"
  "core|PoolCore|core/PoolCore.test.fitsh|core/state.json"
  "flashloan|FlashLoanPool|flashloan/FlashLoanPool.test.fitsh|flashloan/state.json"
  "flashloan|FlashLoanBase|flashloan/FlashLoanBase.test.fitsh|flashloan/state.json"
  "flashloan|rejects|flashloan/rejects.test.fitsh|flashloan/state.json"
  "cpmm|PoolAssetPairCpmmBase|cpmm/PoolAssetPairCpmmBase.test.fitsh|cpmm/state.json"
  "cpmm|PoolAssetPair|cpmm/PoolAssetPair.test.fitsh|cpmm/state_shell.json"
  "fragment|HACDFragment|fragment/HACDFragment.test.fitsh|fragment/state.json"
  "fragment|HACDFragment.nometa|fragment/HACDFragment.nometa.test.fitsh|fragment/state.nometa.json"
  "fragment|HACDFragment.negcap|fragment/HACDFragment.negcap.test.fitsh|fragment/state.negcap.json"
  "fragment|HACDFragment.negdec|fragment/HACDFragment.negdec.test.fitsh|fragment/state.negdec.json"
  "fragment|HACDFragment.negdia|fragment/HACDFragment.negdia.test.fitsh|fragment/state.negdia.json"
  "fragment|HACDFragment.negshort|fragment/HACDFragment.negshort.test.fitsh|fragment/state.negshort.json"
  "bridge|HACDLabsBridge|bridge/HACDLabsBridge.test.fitsh|bridge/state.json"
  "assetmeta|HACDFragment|assetmeta/HACDFragment.test.fitsh|assetmeta/fragment.state.json"
  "assetmeta|HACDLabsBridge|assetmeta/HACDLabsBridge.test.fitsh|assetmeta/bridge.state.json"
  "assetmeta|FlashLoanBase|assetmeta/FlashLoanBase.test.fitsh|assetmeta/amm.state.json"
)

cd "$FT_ROOT" || exit 1

FAIL=0
RUNS=0
for e in "${NEW_ENTRIES[@]}"; do
    IFS='|' read -r grp label file st <<<"$e"
    for mode in default locked; do
        RUNS=$((RUNS + 1))
        report="$JUNIT_DIR/${grp}__${label//\//_}__${mode}.xml"
        flags=()
        [ "$mode" = "locked" ] && flags+=(--locked)
        printf '[ci-34] %02d/34 %s %s %s\n' "$RUNS" "$grp" "$label" "$mode"
        if ! "$CARGO" run --release -p fitshc-runner --offline -- \
            test "defi-tests/$file" --state "defi-tests/$st" \
            "${flags[@]}" --junit "$report"; then
            echo "[ci-34] FAILED: $grp $label $mode" >&2
            FAIL=$((FAIL + 1))
        fi
    done
done

if [ "$FAIL" -ne 0 ]; then
    echo "[ci-34] $FAIL/34 run(s) failed" >&2
    exit 1
fi
echo "[ci-34] ALL GREEN: 34/34; reports in $JUNIT_DIR"
