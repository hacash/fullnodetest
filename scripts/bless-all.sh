#!/usr/bin/env bash
# ============================================================================
# bless-all.sh -- single unified bless entry for both lock families.
#
# This script ONLY blesses. It never renders a gate verdict: the pass/fail
# gate stays exclusively with defi-tests/run-all.sh. After a green gate run,
# bless is an idempotent rewrite (lock bytes unchanged); after an intended
# behavior change, bless records the new canonical lock bytes.
#
# Families covered:
#   1. Corpus golden pack (fitshc-tests/tests/golden/, protocol per
#      fitshc-tests/tests/golden/README.md):
#        - rebuild the checked-in build artifacts first (`build --all`,
#          release + debug flavors) so source-hash bearing *.build.json stay
#          coherent with the tree before any lock is rewritten;
#        - then bless all seven lock entries: contract / p2sh / harness /
#          design / sections / kernel (debug flavor) and release.test.fitsh
#          (its own --release flavored lock file).
#   2. DEFITEST entries (defi-tests/): every "group|label|file|state" line of
#      the NEW_ENTRIES matrix is parsed straight out of run-all.sh, so this
#      bless list can never drift from the gate (m0 included automatically).
#      Command shape mirrors run-all.sh exactly:
#        cargo run --release -p fitshc-runner --offline -- \
#          test defi-tests/<file> --state defi-tests/<state> --bless
#
# Bless semantics (fitshc --bless, plain form = MERGE): entries belonging to
# roots that failed this run are preserved verbatim from the old lock and the
# run exits non-zero, so a partial failure aborts this script (set -e) rather
# than silently shrinking a lock. (--bless --prune would be a full overwrite
# and is deliberately NOT used here.)
#
# Attribution: the script ends with `git diff --stat` restricted to *.lock,
# plus a raw porcelain listing, as the change-attribution summary. Every
# listed lock MUST be reviewed by hand before commit.
#
# Usage:  cd /media/jji/data/repo/hacash/rust/fullnodetest && bash scripts/bless-all.sh
# ============================================================================
set -euo pipefail

FT_ROOT=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
cd "$FT_ROOT"

CORPUS_DIR=fitshc-tests/tests/golden
RUN_ALL=defi-tests/run-all.sh

C_FITSHC=(cargo run --quiet -p fitshc-tests --bin fitshc --offline --)
D_FITSHC=(cargo run --release --quiet -p fitshc-runner --offline --)

echo "======================================================================"
echo " bless-all: corpus golden pack + DEFITEST entries (FT_ROOT = $FT_ROOT)"
echo "======================================================================"

# ---------------------------------------------------------------------------
# 1. Corpus golden pack: rebuild artifacts, then bless the seven lock entries
# ---------------------------------------------------------------------------
echo "-- [1/2] corpus golden pack: build --all (release + debug), then bless"
"${C_FITSHC[@]}" build --all "$CORPUS_DIR"
"${C_FITSHC[@]}" build --all "$CORPUS_DIR" --debug

# Six debug-flavor entries; release.test.fitsh is the seventh with its own
# --release flavored lock. kernel.test.fitsh rebuilds the rust kernel on
# every run by design (no cache), so this step is the slow one.
CORPUS_ENTRIES=(
  contract.test.fitsh
  p2sh.test.fitsh
  harness.test.fitsh
  design.test.fitsh
  sections.test.fitsh
  kernel.test.fitsh
)
for e in "${CORPUS_ENTRIES[@]}"; do
  echo "-- bless $CORPUS_DIR/$e"
  "${C_FITSHC[@]}" test "$CORPUS_DIR/$e" --bless
done
echo "-- bless $CORPUS_DIR/release.test.fitsh (--release)"
"${C_FITSHC[@]}" test "$CORPUS_DIR/release.test.fitsh" --release --bless
echo "-- corpus golden pack: 7/7 entries blessed"

# ---------------------------------------------------------------------------
# 2. DEFITEST entries: parse the entry matrix out of run-all.sh and bless
# ---------------------------------------------------------------------------
echo
echo "-- [2/2] DEFITEST entries: bless matrix lines parsed from $RUN_ALL"
mapfile -t DEFI_LINES < <(grep -oE '"[^"]+\|[^"]+\|[^"]+\|[^"]+"' "$RUN_ALL" | tr -d '"')
echo "-- ${#DEFI_LINES[@]} entries found in $RUN_ALL"
if [ "${#DEFI_LINES[@]}" -eq 0 ]; then
  echo "ERROR: entry matrix parse produced zero lines; run-all.sh format changed?" >&2
  exit 1
fi
for line in "${DEFI_LINES[@]}"; do
  IFS='|' read -r grp label f st <<<"$line"
  echo "-- bless defi-tests/$f (state defi-tests/$st)"
  "${D_FITSHC[@]}" test "defi-tests/$f" --state "defi-tests/$st" --bless
done
echo "-- DEFITEST: ${#DEFI_LINES[@]}/${#DEFI_LINES[@]} entries blessed"

# ---------------------------------------------------------------------------
# 3. Attribution summary: lock files only. REVIEW BY HAND before commit.
# ---------------------------------------------------------------------------
echo
echo "======================================================================"
echo " Attribution summary (git diff --stat, lock files only)"
echo "======================================================================"
git diff --stat -- '*.lock'
echo "---- porcelain (untracked/modified locks) ----"
git status --porcelain -- '*.lock'
echo
echo "Reminder: bless is a write, not a gate. Inspect the lock diffs above"
echo "and attribute every change before committing; the gate verdict comes"
echo "exclusively from bash defi-tests/run-all.sh."
