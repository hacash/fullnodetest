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

cd "$(dirname "$0")" || exit 2
HERE="$(pwd)"

STATE=""
FITSHC=""
while [ $# -gt 0 ]; do
    case "$1" in
        --state) STATE="$2"; shift 2 ;;
        -h|--help) sed -n '2,18p' "$0"; exit 0 ;;
        *) FITSHC="$1"; shift ;;
    esac
done
FITSHC="${FITSHC:-$HERE/../../target/debug/fitshc}"
if [ ! -x "$FITSHC" ]; then
    echo "fitshc binary not found/executable: $FITSHC" >&2
    echo "build it first: cargo build -p fitshc --bin fitshc" >&2
    exit 2
fi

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
# NOTE: the positive has no .lock file by design — creating one needs
# `--bless`, which corpus authors must not run (the lock is pinned by the
# merge orchestrator after the compiler branch lands). So the runner
# accepts a run whose ONLY problem is the missing-lock notice: every
# section ran green, the compile carried the armed framed checks with
# zero false positives.
run_case c8_pos.test.fitsh >/tmp/c8-gate-pos.log 2>&1
pos_status=$?
sections_green=$(grep -c "\.\.\. ok" /tmp/c8-gate-pos.log)
roots_failed=$(grep -c "\.\.\. FAILED" /tmp/c8-gate-pos.log)
summary_green=$(grep -cE "[0-9]+ passed, 0 failed" /tmp/c8-gate-pos.log)
lock_missing=$(grep -c "no lock file at" /tmp/c8-gate-pos.log)
# The ONLY tolerated nonzero-exit reason is the missing .lock (see NOTE
# above): every root ran green and the summary reports 0 failed.
if [ "$pos_status" -eq 0 ] && [ "$sections_green" -ge 1 ] && [ "$roots_failed" -eq 0 ]; then
    printf 'PASS  %-28s [sections green, checks zero-false-positive]\n' c8-pos
    PASS=$((PASS + 1))
elif [ "$sections_green" -ge 1 ] && [ "$roots_failed" -eq 0 ] && [ "$summary_green" -ge 1 ] && [ "$lock_missing" -ge 1 ]; then
    printf 'PASS  %-28s [sections green; no .lock yet (bless after merge)]\n' c8-pos
    PASS=$((PASS + 1))
else
    printf 'FAIL  %-28s correct caller must compile and pass\n' c8-pos
    head -5 /tmp/c8-gate-pos.log
    FAIL=$((FAIL + 1))
fi

echo "----------------------------------------"
echo "c8-gate: $PASS passed, $FAIL failed"
[ "$FAIL" -eq 0 ]
