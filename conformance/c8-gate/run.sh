#!/usr/bin/env bash
# conformance/c8-gate runner -- CHANGES C8 (D8-a) direct run of the gating corpus
#
# Usage:
#   run.sh [--state <state.json>] [fitshc path]
#
# Scenario (CHANGES C8 / D8-a): a caller carrying no struct/container signature of
# its own x a same-file callee that has a typed signature -- with the master switch
# off (fitshc default, no --header-check), the framed checks (nominal /
# fingerprint / container-exact) must be armed purely from the caller's
# parent/library tables (in-file block merging):
#   - the three negatives must fail at compile time, with the anchor text in stderr;
#   - the positive must compile clean and pass every section (zero false positives,
#     zero byte drift).
#
# Independent of the compile-fail manifest (a plain build cannot give `library [X]`
# an address, so this runs directly via the test frontend's placeholder-address
# path); not registered in the golden pack either. Exit code: nonzero on any FAIL.

set -u

HERE="$(cd "$(dirname "$0")" && pwd)" || exit 2

STATE=""
FITSHC=""
while [ $# -gt 0 ]; do
    case "$1" in
        --state) STATE="$(realpath "$2")" || exit 2; shift 2 ;;
        -h|--help) sed -n '2,18p' "$0"; exit 0 ;;
        *) FITSHC="$(realpath "$1")" || exit 2; shift ;;
    esac
done
FITSHC="${FITSHC:-$HERE/../../target/debug/fitshc}"
if [ ! -x "$FITSHC" ]; then
    echo "fitshc binary not found/executable: $FITSHC" >&2
    echo "build it first: cargo build -p fitshc-tests --bin fitshc" >&2
    exit 2
fi

cd "$HERE" || exit 2

run_case() { # file...  (extra args passed through)
    if [ -n "$STATE" ]; then
        "$FITSHC" --address-policy 35:0:1:5 test "$@" --state "$STATE"
    else
        "$FITSHC" --address-policy 35:0:1:5 test "$@"
    fi
}

PASS=0; FAIL=0

# --- negatives: compile must FAIL with the anchored text -------------------
check_neg() { # file expect-substring label
    local file="$1" needle="$2" label="$3"
    local err
    err=$(run_case "$file" 2>&1 >/dev/null)
    if [ $? -eq 0 ]; then
        printf 'FAIL  %-28s compiled successfully (framed check did not arm)\n' "$label"
        FAIL=$((FAIL + 1))
        return
    fi
    if printf '%s' "$err" | grep -qF -- "$needle"; then
        printf 'PASS  %-28s [%s]\n' "$label" "$needle"
        PASS=$((PASS + 1))
    else
        printf 'FAIL  %-28s stderr missing expect=%s\n' "$label" "$needle"
        printf '      actual stderr: %s\n' "$err" | head -3
        FAIL=$((FAIL + 1))
    fi
}

check_neg c8_nominal_neg.test.fitsh "cross-nominal struct mismatch" c8-nominal-neg
check_neg c8_fingerprint_neg.test.fitsh "layout fingerprint" c8-fingerprint-neg
check_neg c8_container_neg.test.fitsh "require exact match with no covariance" c8-container-neg

# --- positive: compiles clean and every section passes ---------------------
STATE="${STATE:-$HERE/c8_pos.state.json}"
if output=$(run_case c8_pos.test.fitsh --locked 2>&1) &&
    grep -qF 'C8Pos::probe ... ok' <<<"$output"; then
    printf 'PASS  %-28s [locked probe passed]\n' c8-pos
    PASS=$((PASS + 1))
else
    printf 'FAIL  %-28s correct caller must compile and pass\n' c8-pos
    printf '%s\n' "$output"
    FAIL=$((FAIL + 1))
fi

echo "----------------------------------------"
echo "c8-gate: $PASS passed, $FAIL failed"
[ "$FAIL" -eq 0 ]
