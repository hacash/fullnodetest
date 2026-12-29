#!/usr/bin/env bash
# ============================================================================
# ci-34.sh — the CI form of the acceptance matrix (FIX WP8b F8.8)
#
# Run each case from defi-tests/cases.tsv in default and locked modes.
# The historical script name is retained for existing CI jobs.
# FITSHC can point to a prebuilt compiler.
#
# ENVIRONMENT:
#   FITSHC_FT_ROOT   corpus repository root (required; the checkout that
#                    carries defi-tests/ and fitshc-tests)
#   FITSHC_JUNIT_DIR report directory (default: $PWD/fitshc-reports)
#   CARGO            cargo binary (default: cargo)
#
# EXIT: 0 all runs green; 1 otherwise (every run is attempted).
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

runner=("$CARGO" run --release --locked -p fitshc-tests --bin fitshc --offline --)
if [[ -n "${FITSHC:-}" ]]; then runner=("$(realpath "$FITSHC")"); fi
runner+=(--address-policy 35:0:1:5)
cd "$FT_ROOT" || exit 1

FAIL=0
RUNS=0
total=$((2 * $(wc -l < "$DE/cases.tsv")))
(( total > 0 )) || exit 1
while IFS=$'\t' read -r file st; do
    grp=${file%%/*}
    label=${file##*/}
    label=${label%.test.fitsh}
    for mode in default locked; do
        RUNS=$((RUNS + 1))
        report="$JUNIT_DIR/${grp}__${label//\//_}__${mode}.xml"
        flags=()
        [ "$mode" = "locked" ] && flags+=(--locked)
        printf '[ci-34] %02d/%d %s %s %s\n' "$RUNS" "$total" "$grp" "$label" "$mode"
        if ! "${runner[@]}" \
            test "defi-tests/$file" --state "defi-tests/$st" \
            "${flags[@]}" --junit "$report"; then
            echo "[ci-34] FAILED: $grp $label $mode" >&2
            FAIL=$((FAIL + 1))
        fi
    done
done < "$DE/cases.tsv"

if [ "$FAIL" -ne 0 ]; then
    echo "[ci-34] $FAIL/$total run(s) failed" >&2
    exit 1
fi
echo "[ci-34] ALL GREEN: $RUNS/$total, reports in $JUNIT_DIR"
