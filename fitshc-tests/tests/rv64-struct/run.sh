#!/usr/bin/env bash
# rv64-struct pack runner -- C3 standalone pack (S1 value form / S2 ref / S3 kernel params / S4 containers)
#
# Usage:
#   run.sh [--bless|--locked] [fitshc path]
#
# Level injection: the S1/S2/S4 locks are pinned at the default level (L2), so a bare run
# suffices; S3 (kernel param guard, ruling IV-1) has only the L3 tier armed --
# s3_param.test.fitsh is injected via `fitshc test <file> --guard-level L3`, and the
# lock header `guard L3` pins the real level (run that file bare, without the flag, and it
# executes at the default L2, so --locked fails loudly).
#
# Binary requirement: must be a fitshc built from the ht/c3-b1 branch (this repo's
# ../../fullnode relative dependency points at the main checkout -- that compiler has no
# test-track --guard-level pipeline and yields C3-family visibility errors / "unknown flag
# '--guard-level'" at the struct grammar, exactly the pre-C3/C7-fix status quo). The script
# ships its own capability probe.
#
# Exit code: nonzero if any file fails.

set -u

cd "$(dirname "$0")" || exit 2
HERE="$(pwd)"

MODE=""
FITSHC=""
for arg in "$@"; do
    case "$arg" in
        --bless|--locked) MODE="$arg" ;;
        -h|--help) sed -n '2,20p' "$0"; exit 0 ;;
        *) FITSHC="$arg" ;;
    esac
done
FITSHC="${FITSHC:-$HERE/../../../target/debug/fitshc}"
if [ ! -x "$FITSHC" ]; then
    echo "fitshc binary not found/executable: $FITSHC" >&2
    echo "build it from the ht/c3-b1 fullnode worktree:" >&2
    echo "  cargo build -p fitshc --bin fitshc   # then pass the path here" >&2
    exit 2
fi
# Capability probe: the main-checkout binary has no test-track --guard-level (the pre-C7-fix status quo).
probe_err=$("$FITSHC" test --guard-level L2 /nonexistent/gm-probe.test.fitsh 2>&1 >/dev/null || true)
if echo "$probe_err" | grep -q "unknown flag '--guard-level'"; then
    echo "REFUSED: $FITSHC does not support \`fitshc test --guard-level\`." >&2
    echo "This pack needs the ht/c3-b1 branch binary (main-checkout compilers" >&2
    echo "predate the C7 test-track pipeline)." >&2
    exit 2
fi

pass=0
fail=0
failed_files=""

# S1/S2/S4/S5: default level (the locks pin guard L2 — s2's pre-C4 lock is
# level-headerless and read-only compatible, the C7 four-3 law; S5's body
# `as` decode is full strength at L2+, the N17 s5_ladder corpus)
for f in s1_value.test.fitsh s2_ref_point.test.fitsh s4_container.test.fitsh s5_ladder.test.fitsh s5_addr.test.fitsh; do
    if "$FITSHC" test "$f" $MODE >/dev/null 2>&1; then
        pass=$((pass + 1))
        echo "PASS [L2] $f"
    else
        fail=$((fail + 1))
        failed_files="$failed_files $f"
        echo "FAIL [L2] $f"
    fi
done

# S3: the kernel param guard's only armed tier (ruling IV-1)
if "$FITSHC" test s3_param.test.fitsh --guard-level L3 $MODE >/dev/null 2>&1; then
    pass=$((pass + 1))
    echo "PASS [L3] s3_param.test.fitsh"
else
    fail=$((fail + 1))
    failed_files="$failed_files s3_param.test.fitsh"
    echo "FAIL [L3] s3_param.test.fitsh"
fi

echo "----------------------------------------"
echo "rv64-struct: $pass passed, $fail failed"
if [ "$fail" -gt 0 ]; then
    echo "failed:$failed_files" >&2
    exit 1
fi
exit 0
