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
#   2. All DeFi tests and their state files from defi-tests/cases.tsv.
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
# Usage:  cd next/fullnodetest && bash scripts/bless-all.sh
# ============================================================================
set -euo pipefail

FT_ROOT=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
cd "$FT_ROOT"

CORPUS_DIR=fitshc-tests/tests/golden
MATRIX=defi-tests/cases.tsv

# Build on the host toolchain. Only the Rust kernel needs the pinned toolchain.
if [[ -z "${FITSHC:-}" ]]; then
  cargo build --quiet --offline --locked -p fitshc-tests --bin fitshc
  FITSHC="${CARGO_TARGET_DIR:-target}/debug/fitshc"
fi

echo "======================================================================"
echo " bless-all: corpus golden pack + DEFITEST entries (FT_ROOT = $FT_ROOT)"
echo "======================================================================"

# ---------------------------------------------------------------------------
# 1. Corpus golden pack: rebuild artifacts, then bless the seven lock entries
# ---------------------------------------------------------------------------
echo "-- [1/2] corpus golden pack: build --all (release + debug), then bless"
"$FITSHC" --address-policy 35:0:1:5 build --all "$CORPUS_DIR"
"$FITSHC" --address-policy 35:0:1:5 build --all "$CORPUS_DIR" --debug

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
  if [[ "$e" == kernel.test.fitsh ]]; then
    RUSTUP_TOOLCHAIN="${FITSHC_TEST_TOOLCHAIN:-1.92.0}" "$FITSHC" --address-policy 35:0:1:5 test "$CORPUS_DIR/$e" --bless
  else
    "$FITSHC" --address-policy 35:0:1:5 test "$CORPUS_DIR/$e" --bless
  fi
done
echo "-- bless $CORPUS_DIR/release.test.fitsh (--release)"
"$FITSHC" --address-policy 35:0:1:5 test "$CORPUS_DIR/release.test.fitsh" --release --bless
echo "-- corpus golden pack: 7/7 entries blessed"

# ---------------------------------------------------------------------------
# 2. Use the same suite and states as the read-only gate.
echo "-- [2/2] DEFITEST entries from $MATRIX"
[[ -s "$MATRIX" ]] || exit 1
while IFS=$'\t' read -r f st; do
  echo "-- bless defi-tests/$f (state defi-tests/$st)"
  "$FITSHC" --address-policy 35:0:1:5 test "defi-tests/$f" --state "defi-tests/$st" --bless
done < "$MATRIX"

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
