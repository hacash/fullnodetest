#!/usr/bin/env bash
# ============================================================================
# coverage.sh — D1 line/branch coverage runner (HARDENING H15).
#
# Runs `cargo llvm-cov --branch` over the FULLNODE workspace packages
#   -p fitsh-compiler -p fitshc
# producing lcov.info + an HTML report under
#   <fullnode>/target/coverage/<YYYY-MM-DD>/
#
# D1 thresholds (plan §0 / §4):
#   compiler core  (compiler/src/fitshc/**, compiler/src/lang/**, compiler/src/ir/**, fitshc/src/**)
#       line >= 95%, branch >= 90%
#   everything else in those two packages ("glue": CLI/IO/runtime shells)
#       line >= 80%
# Thresholds are parameterized; enforcement only happens with --enforce.
# Without it the script is a baseline collector: real numbers in, verdict out.
#
# Root resolution: works from the ft worktree root, the ft main checkout, or
# anywhere — locates itself via $0:
#   FT_ROOT  = directory containing scripts/  (fullnodetest checkout)
#   FN_ROOT  = HARDENING_FULLNODE_ROOT env override, else FT_ROOT/..
#
# Usage:
#   bash scripts/coverage.sh [--enforce] [--core-line 95] [--core-branch 90]
#                            [--glue-line 80] [--no-html]
# Exit: 0 green (or report-only), 1 threshold violation, 2 setup error.
# ============================================================================
set -u -o pipefail

ENFORCE=0
CORE_LINE=95
CORE_BRANCH=90
GLUE_LINE=80
HTML=1
JOBS=3
while [ $# -gt 0 ]; do
  case "$1" in
    --enforce) ENFORCE=1; shift ;;
    --core-line) CORE_LINE="${2:?}"; shift ;;
    --core-branch) CORE_BRANCH="${2:?}"; shift ;;
    --glue-line) GLUE_LINE="${2:?}"; shift ;;
    --no-html) HTML=0; shift ;;
    *) echo "coverage.sh: unknown arg: $1" >&2; exit 2 ;;
  esac
done

SCRIPT_DIR=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd) || exit 2
FT_ROOT=$(cd "$SCRIPT_DIR/.." && pwd) || exit 2
FN_ROOT=$(cd "${HARDENING_FULLNODE_ROOT:-$FT_ROOT/..}/fitshc" && pwd) || exit 2
if [ ! -f "$FN_ROOT/compiler/Cargo.toml" ]; then
  echo "coverage.sh: $FN_ROOT does not look like the fitshc workspace" >&2
  echo "  (set HARDENING_FULLNODE_ROOT to the next checkout)" >&2
  exit 2
fi
command -v cargo-llvm-cov >/dev/null 2>&1 || { echo "coverage.sh: cargo-llvm-cov not installed" >&2; exit 2; }

DATE=$(date +%Y-%m-%d)
OUT="$FN_ROOT/target/coverage/$DATE"
mkdir -p "$OUT" || exit 2

echo "======================================================================"
echo " coverage.sh (D1 baseline)  FT_ROOT=$FT_ROOT"
echo "                            FN_ROOT=$FN_ROOT"
echo " enforce=$ENFORCE thresholds: core ${CORE_LINE}%/${CORE_BRANCH}% glue ${GLUE_LINE}%"
echo " output: $OUT"
echo "======================================================================"

# CONVENTIONS: shared 8-core box -> -j3 build jobs; offline (no network).
# NOTE: --branch implies `-Z coverage-options=branch`, nightly-only — the run
# therefore pins `+nightly` (llvm-tools component must be installed there).
# A stable-toolchain fallback without --branch would lose D1's branch half, so
# we fail loudly instead of silently downgrading the metric.
# NOTE: no `-- <args>` passthrough — everything after -- goes to the test
# harness (libtest), which does not understand cargo flags.
# NOTE: 0.9.x refuses "--html together with --lcov", so lcov comes from the
# main run and HTML is regenerated from the saved profdata via `report`
# (no second test run).
start=$(date +%s)
cd "$FN_ROOT" || exit 2
# --skip rustc_pin_probe_accepts_local_and_rejects_bumped_version:
# fitshc/src/rustbuild.rs's toolchain probe parses `parts[2].parse::<u32>()`,
# which assumes a stable x.y.z rustc. Branch coverage REQUIRES a nightly
# compiler (`-Z coverage-options=branch`), whose version is 1.101.0-nightly —
# the probe panics on the "-nightly" suffix. This is a documented
# environment incompatibility, NOT a compiler defect; the plain (stable)
# gate stage fn_vm_fitshc_tests still runs the probe for real. The skip is
# applied to all libtest binaries; the name matches nothing elsewhere.
env CARGO_BUILD_JOBS=3 CARGO_NET_OFFLINE=true \
  timeout -k 60 2400 \
  cargo +nightly llvm-cov --branch -p fitsh-compiler -p fitshc \
    --lcov --output-path "$OUT/lcov.info" \
    -j "$JOBS" -- \
    --skip rustc_pin_probe_accepts_local_and_rejects_bumped_version
rc=$?
if [ "$rc" -eq 0 ] && [ "$HTML" -eq 1 ]; then
  env CARGO_BUILD_JOBS=3 CARGO_NET_OFFLINE=true \
    cargo +nightly llvm-cov report --html --output-dir "$OUT/html" \
      -p fitsh-compiler -p fitshc || echo "coverage.sh: html report pass failed (lcov.info still valid)" >&2
fi
elapsed=$(( $(date +%s) - start ))
if [ "$rc" -ne 0 ]; then
  echo "coverage.sh: cargo llvm-cov failed rc=$rc (instrumented build + tests, wall ${elapsed}s)" >&2
  exit "$rc"
fi
echo " llvm-cov run green (wall ${elapsed}s); lcov.info: $(wc -l <"$OUT/lcov.info") lines"

# ---------------------------------------------------------------------------
# Aggregate lcov.info into core/glue line+branch numbers.
#   core: compiler/src/fitshc/** compiler/src/lang/** compiler/src/ir/** fitshc/src/**
#   glue: the rest of vm/src (sandbox/gas/vm0 shells...) — fitshc has no glue.
# (v1 classification is path-prefix based; refine if D1 review wants finer
#  grain, e.g. separating fitshc CLI main.rs from compile path.)
# ---------------------------------------------------------------------------
SUMMARY="$OUT/summary.txt"
python3 - "$OUT/lcov.info" >"$SUMMARY" <<'PYEOF'
import sys, collections
core = collections.Counter(); glue = collections.Counter()
cur = None
def is_core(path):
    # SF: paths may be relative (compiler/src/...) or absolute (/.../compiler/src/...);
    # match on the distinctive interior segments.
    for p in ("/compiler/src/fitshc/", "/compiler/src/lang/", "/compiler/src/ir/", "/fitshc/src/"):
        if p in path:
            return True
    return path.startswith(("compiler/src/fitshc/", "compiler/src/lang/", "compiler/src/ir/", "src/"))
for line in open(sys.argv[1]):
    if line.startswith("SF:"):
        cur = core if is_core(line[3:].strip()) else glue
    elif cur is not None:
        if line.startswith("LF:"): cur["LF"] += int(line[3:])
        elif line.startswith("LH:"): cur["LH"] += int(line[3:])
        elif line.startswith("BRF:"): cur["BRF"] += int(line[4:])
        elif line.startswith("BRH:"): cur["BRH"] += int(line[4:])
        elif line.startswith("end_of_record"): cur = None
def pct(h, t):
    return (100.0 * h / t) if t else 0.0
def show(name, c):
    lp = pct(c["LH"], c["LF"]); bp = pct(c["BRH"], c["BRF"])
    print(f"{name}: lines {c['LH']}/{c['LF']} = {lp:.2f}%   branches {c['BRH']}/{c['BRF']} = {bp:.2f}%")
    print(f"{name}_LINE_PCT={lp:.4f}")
    print(f"{name}_BRANCH_PCT={bp:.4f}")
show("CORE ", core)
show("GLUE ", glue)
PYEOF
clp=$(sed -n 's/^CORE_LINE_PCT=//p' "$SUMMARY" | head -1)
cbp=$(sed -n 's/^CORE_BRANCH_PCT=//p' "$SUMMARY" | head -1)
glp=$(sed -n 's/^GLUE_LINE_PCT=//p' "$SUMMARY" | head -1)
verdict=$(awk -v cl="$clp" -v cb="$cbp" -v gl="$glp" \
  -v CL="$CORE_LINE" -v CB="$CORE_BRANCH" -v GL="$GLUE_LINE" \
  'BEGIN { print (cl>=CL && cb>=CB && gl>=GL) ? "PASS" : "FAIL" }')
{
  echo "ENFORCE thresholds: core_line>=$CORE_LINE core_branch>=$CORE_BRANCH glue_line>=$GLUE_LINE"
  echo "ENFORCE verdict=$verdict"
} >>"$SUMMARY"
cat "$SUMMARY"
echo " summary: $SUMMARY ; HTML: $OUT/html/index.html"
# TODO(ft-merge, non-blocking): this is the fullnode-side-only v1 baseline
# (unit tests of vm + fitshc). The ft workspace's fitshc-tests CLI suite also
# exercises the same binaries from a separate workspace; merging that profdata
# in would need a shared LLVM_PROFILE_FILE directory + llvm-profdata merge
# across two cargo invocations. Deferred by design this round.

if [ "$ENFORCE" -eq 1 ]; then
  if [ "$verdict" != "PASS" ]; then
    echo " --enforce: D1 thresholds violated (see $SUMMARY)" >&2
    exit 1
  fi
  echo " --enforce: D1 thresholds met"
fi
exit 0
