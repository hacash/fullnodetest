#!/usr/bin/env bash
# ============================================================================
# mutants.sh — D3 mutation-testing baseline runner (HARDENING H15).
#
# Runs `cargo mutants` against the compiler core modules of the FULLNODE
# workspace (the ft integration workspace cannot see the compiler crates'
# internals, so mutation testing lives on the fullnode side):
#
#   default target files (override with MUTANT_FILES="a b c"):
#     compiler/src/fitshc/compiler.rs      (compiler core, 3.2k lines)
#     src/burn_wire.rs        (burn wire path, 0.8k lines)
#
# Behaviour:
#   - mutants run in parallel `-j3`, whole run timeboxed by --minutes (default
#     30). A timebox kill records a PARTIAL baseline: results so far are kept
#     and the survivor list is written out anyway.
#   - everything lands in <fullnode>/target/mutants/<YYYY-MM-DD>/ so batch
#     trends can be compared day over day.
#   - D3 ("<5% survival") is only ENFORCED with --enforce; the default run
#     just reports the numbers (baseline collection round).
#
# Root resolution: works from the ft worktree root, the ft main checkout, or
# anywhere really — the script locates itself via $0 and derives:
#   FT_ROOT  = directory containing scripts/  (fullnodetest checkout)
#   FN_ROOT  = HARDENING_FULLNODE_ROOT env override, else FT_ROOT/..
#              (the fitshc workspace the ft checkout is nested in)
#
# Usage:
#   bash scripts/mutants.sh [--enforce] [--minutes 30] [--jobs 3] [--files "f1 f2"]
# Exit: 0 green (or report-only), 1 failures/threshold violation, 2 setup error.
# ============================================================================
set -u -o pipefail

ENFORCE=0
MINUTES=30
JOBS=3
FILES="${MUTANT_FILES:-compiler/src/fitshc/compiler.rs src/burn_wire.rs}"
while [ $# -gt 0 ]; do
  case "$1" in
    --enforce) ENFORCE=1; shift ;;
    --minutes) MINUTES="${2:?}"; shift ;;
    --jobs)    JOBS="${2:?}"; shift ;;
    --files)   FILES="${2:?}"; shift ;;
    *) echo "mutants.sh: unknown arg: $1" >&2; exit 2 ;;
  esac
done

SCRIPT_DIR=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd) || exit 2
FT_ROOT=$(cd "$SCRIPT_DIR/.." && pwd) || exit 2
FN_ROOT=$(cd "${HARDENING_FULLNODE_ROOT:-$FT_ROOT/..}/fitshc" && pwd) || exit 2
if [ ! -f "$FN_ROOT/compiler/Cargo.toml" ]; then
  echo "mutants.sh: $FN_ROOT does not look like the fitshc workspace" >&2
  echo "  (set HARDENING_FULLNODE_ROOT to the next checkout)" >&2
  exit 2
fi
for f in $FILES; do
  [ -f "$FN_ROOT/$f" ] || { echo "mutants.sh: target file missing: $FN_ROOT/$f" >&2; exit 2; }
done
command -v cargo-mutants >/dev/null 2>&1 || { echo "mutants.sh: cargo-mutants not installed" >&2; exit 2; }
# --in-place applies mutations in the working tree and reverts them afterwards;
# it can only do that safely on a clean tree. Refuse loudly otherwise.
if [ -n "$(git -C "$FN_ROOT" status --porcelain 2>/dev/null)" ]; then
  echo "mutants.sh: fullnode worktree is dirty — commit or stash before mutating" >&2
  exit 2
fi

DATE=$(date +%Y-%m-%d)
OUT="$FN_ROOT/target/mutants/$DATE"
mkdir -p "$OUT" || exit 2

echo "======================================================================"
echo " mutants.sh (D3 baseline)  FT_ROOT=$FT_ROOT"
echo "                            FN_ROOT=$FN_ROOT"
echo " files: $FILES"
echo " jobs=$JOBS timebox=${MINUTES}min enforce=$ENFORCE output=$OUT"
echo "======================================================================"

# NOTE: constraints per CONVENTIONS (shared 8-core box):
#   CARGO_BUILD_JOBS=3 keeps each mutant's cargo build at -j3.
#   --in-place keeps the seeded target/ cache hot (a fresh copy per mutant
#   would rebuild the world). cargo-mutants reverts every mutation it applies.
#   cargo-mutants 27.x FORBIDS --jobs together with --in-place (mutants then
#   run sequentially) — the -j/--jobs flag is accepted but unused in this
#   mode; per-mutant wall time is dominated by the shared-box anyway.
rc=0
start=$(date +%s)
cd "$FN_ROOT" || exit 2
env CARGO_BUILD_JOBS=3 CARGO_NET_OFFLINE=true \
  timeout -k 60 "$((MINUTES * 60))" \
  cargo mutants \
    $(printf -- '--file %s ' $FILES) \
    --in-place \
    --output "$OUT" \
    --no-times >"$OUT/run.log" 2>&1
mrc=$?
cat "$OUT/run.log"
end=$(date +%s)
elapsed=$((end - start))

PARTIAL=0
if [ "$mrc" -eq 124 ] || [ "$mrc" -eq 137 ]; then
  echo " mutants.sh: TIMEBOX (${MINUTES}min) hit — PARTIAL baseline recorded"
  PARTIAL=1
elif [ "$mrc" -ne 0 ]; then
  echo " mutants.sh: cargo mutants exited rc=$mrc (see $OUT/*.log)" >&2
  rc=1
fi

# ---------------------------------------------------------------------------
# Summarize outcomes into a baseline record.
# Primary source: mutants.out/outcomes.json. When the timebox SIGTERM'd the
# run before outcomes.json was flushed (observed on v27), fall back to the
# per-verdict lines the CLI prints on stdout (saved in $OUT/run.log).
# ---------------------------------------------------------------------------
SUMMARY="$OUT/summary.txt"
python3 - "$OUT" >"$SUMMARY" <<'PYEOF'
import json, sys, os, re
out = sys.argv[1]
candidates = [os.path.join(out, "outcomes.json"),
              os.path.join(out, "mutants.out", "outcomes.json")]
oc = next((c for c in candidates if os.path.exists(c)), None)
s = {"caught": 0, "missed": 0, "timeout": 0, "unviable": 0}
source = None
if oc is not None:
    try:
        data = json.load(open(oc))
        def walk(node):
            if isinstance(node, dict):
                sc = node.get("score")
                if isinstance(sc, dict):
                    for k in ("caught", "missed", "timeout", "unviable"):
                        s[k] += int(sc.get(k) or 0)
                for v in node.values():
                    walk(v)
            elif isinstance(node, list):
                for v in node:
                    walk(v)
        walk(data)
        if s["caught"] + s["missed"] + s["timeout"] > 0:
            source = "outcomes.json"
    except Exception:
        pass
if source is None:
    runlog = os.path.join(out, "run.log")
    if os.path.exists(runlog):
        for line in open(runlog, errors="replace"):
            if line.startswith("CAUGHT"): s["caught"] += 1
            elif line.startswith("MISSED"): s["missed"] += 1
            elif line.startswith("TIMEOUT"): s["timeout"] += 1
        source = "run.log"
den = s["caught"] + s["missed"] + s["timeout"]
rate = (100.0 * s["missed"] / den) if den else 0.0
print(f"source={source}")
print(f"MUTANTS caught={s['caught']} survived={s['missed']} timeout={s['timeout']} verdicted={den} unviable={s['unviable']}")
print(f"MUTANTS survival_rate={rate:.2f}%  D3 threshold=<5.00%  verdict={'PASS' if rate < 5.0 else 'FAIL'}")
PYEOF
cat "$SUMMARY"

# Survivor list (the thing later batches must justify one by one).
{
  awk '/^MISSED/ {print substr($0, 8)}' "$OUT/run.log" 2>/dev/null
} >"$OUT/survivors.txt"
echo " survivors: $(wc -l <"$OUT/survivors.txt") (list in $OUT/survivors.txt)"

{
  echo "date=$DATE files=[$FILES] seconds=$elapsed partial=$PARTIAL enforce=$ENFORCE"
  cat "$SUMMARY"
} >"$OUT/baseline.env"
echo " baseline record: $OUT/baseline.env (wall ${elapsed}s)"

if [ "$ENFORCE" -eq 1 ]; then
  rate=$(grep -o 'survival_rate=[0-9.]*%' "$SUMMARY" | head -1 | tr -d 'survival_rate=%')
  if [ -z "$rate" ]; then
    echo " --enforce: no survival number available — FAIL" >&2
    exit 1
  fi
  awk -v r="$rate" 'BEGIN { exit !(r < 5.0) }' \
    && echo " --enforce: survival $rate% < 5% — D3 PASS" \
    || { echo " --enforce: survival $rate% >= 5% — D3 FAIL" >&2; exit 1; }
fi
# TODO(ft-merge, non-blocking): cargo-mutants here only sees fullnode-side unit
# tests. The ft workspace (fitshc-tests CLI contract suite) detects many of the
# same mutations but lives in a separate workspace; cross-workspace mutation
# runs would need a fused runner (copy ft suite into the mutants harness or
# drive both cargo invocations per mutant). Deferred by design this round —
# the fullnode-side number is the v1 baseline.
exit "$rc"
