#!/usr/bin/env bash
# guard-matrix pack runner -- C7 corpus-level L0–L3 guard matrix (CHANGES C4 three-round registration table)
#
# Usage:
#   run.sh [--bless|--locked] [fitshc path]
#
# Level injection: the _l0.._l3 suffix in each matrix file name declares its level, and this script injects
# it file by file via `fitshc test <file> --guard-level L<N>` (the CHANGES C4/C7 test-track pipeline). The lock-header
# `guard L<N>` line pins the real level -- running a file bare (not through this script, without the flag) runs
# at the default L2; the lock header exposes that faithfully and --locked turns red.
# The G-14 codecall cell (N17) has no level suffix: one file with two roots (good/bad blob), default L2
# anchoring, injected by this script with an explicit `--guard-level L2` (the lock header pins the real level).
#
# Binary requirement: must use a fitshc built from the ht/c7-gmatrix branch (this repo's ../../fullnode relative
# dependency points at the main checkout -- the main checkout's compiler has no test-track --guard-level pipeline
# and reports "unknown flag '--guard-level'", which is exactly the state the C7 fix addresses). The script ships a
# capability probe: binaries lacking the flag are refused outright.
#
# Exit code: non-zero if any file fails.

set -u

cd "$(dirname "$0")" || exit 2
HERE="$(pwd)"

MODE=""
FITSHC=""
for arg in "$@"; do
    case "$arg" in
        --bless|--locked) MODE="$arg" ;;
        -h|--help) sed -n '2,18p' "$0"; exit 0 ;;
        *) FITSHC="$arg" ;;
    esac
done
FITSHC="${FITSHC:-$HERE/../../../target/debug/fitshc}"
if [ ! -x "$FITSHC" ]; then
    echo "fitshc binary not found/executable: $FITSHC" >&2
    echo "build it from the ht/c7-gmatrix fullnode worktree:" >&2
    echo "  cargo build -p fitshc --bin fitshc   # then pass the path here" >&2
    exit 2
fi
# Capability probe: the main-checkout binary lacks the test-track --guard-level (the state the C7 fix addresses).
# Probed via the parse face (a binary without the flag refuses at argument parsing), independent of run results.
probe_err=$("$FITSHC" test --guard-level L2 /nonexistent/gm-probe.test.fitsh 2>&1 >/dev/null || true)
if echo "$probe_err" | grep -q "unknown flag '--guard-level'"; then
    echo "REFUSED: $FITSHC does not support \`fitshc test --guard-level\`." >&2
    echo "This pack needs the ht/c7-gmatrix branch binary (main-checkout compilers" >&2
    echo "predate the C7 test-track pipeline)." >&2
    exit 2
fi

pass=0
fail=0
failed_files=""
for f in $(find as b2b1 entry exit container bool instance splice -name '*_l[0-3].test.fitsh' | sort); do
    case "$f" in
        *_l0.test.fitsh) LVL="L0" ;;
        *_l1.test.fitsh) LVL="L1" ;;
        *_l2.test.fitsh) LVL="L2" ;;
        *_l3.test.fitsh) LVL="L3" ;;
        *) echo "SKIP $f (no level suffix)" >&2; continue ;;
    esac
    if "$FITSHC" test "$f" --guard-level "$LVL" $MODE >/dev/null 2>&1; then
        pass=$((pass + 1))
        echo "PASS [$LVL] $f"
    else
        fail=$((fail + 1))
        failed_files="$failed_files $f"
        echo "FAIL [$LVL] $f"
    fi
done

# G-14 codecall cell (N17): the corpus-pinned form of the N9 decision-9 probe (Splice executes the callee
# entry prelude -- the 17B bad blob is rejected via codecall by the callee's SIZE==16 guard).
# One file with two roots (good/bad blob), default L2 anchoring (no level suffix in the file name, explicit
# injection; the tiered difference face of callee-side construction levels is covered with equivalent semantics
# by the entry cell's four-level matrix, see README).
if "$FITSHC" test codecall/codecall_cc.test.fitsh --guard-level L2 $MODE >/dev/null 2>&1; then
    pass=$((pass + 1))
    echo "PASS [L2] codecall/codecall_cc.test.fitsh"
else
    fail=$((fail + 1))
    failed_files="$failed_files codecall/codecall_cc.test.fitsh"
    echo "FAIL [L2] codecall/codecall_cc.test.fitsh"
fi

echo "----------------------------------------"
echo "guard-matrix: $pass passed, $fail failed"
if [ "$fail" -gt 0 ]; then
    echo "failed:$failed_files" >&2
    exit 1
fi
exit 0
