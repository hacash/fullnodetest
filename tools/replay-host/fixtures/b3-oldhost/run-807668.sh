#!/usr/bin/env bash
# Re-run B3 old-engine compare with frozen_state key coverage.
# Each invocation uses a fresh workspace and a private copy of the frozen
# block store, because the old host adjusts the block cursor.
set -euo pipefail
OLDHOST="$(cd "$(dirname "$0")" && pwd)"
SNAP="${B3_SNAP:-/tmp/hacash-b3-oldcmp/blk-snap}"
TARGET="${CARGO_TARGET_DIR:-/tmp/hacash-b3-oldhost-target}"
PARENT_667="${B3_PARENT_807667:-/tmp/hacash-b3-parent-807667.jsonl}"
SIDE_668="${B3_SIDE_807668:-/tmp/hacash-b3-side-807668.jsonl}"
PARENT_985="${B3_PARENT_807985:-/tmp/hacash-b3-parent-807985.jsonl}"
SIDE_986="${B3_SIDE_807986:-/tmp/hacash-b3-side-807986.jsonl}"
SIDE_987="${B3_SIDE_807987:-/tmp/hacash-b3-side-807987.jsonl}"

need() {
  local path="$1"
  if [[ ! -e "$path" ]]; then
    echo "missing input $path" >&2
    exit 2
  fi
}

"$OLDHOST/prepare-oldsrc.sh"
need "$SNAP"
need "$PARENT_667"
need "$SIDE_668"
need "$PARENT_985"
need "$SIDE_986"
need "$SIDE_987"

RUN=$(mktemp -d "${TMPDIR:-/tmp}/hacash-b3-run.XXXXXX")
echo "run workspace $RUN"
rsync -a --exclude LOCK "$SNAP"/ "$RUN/blk-snap"/

CARGO_TARGET_DIR="$TARGET" CARGO_NET_OFFLINE=true \
  cargo build --manifest-path "$OLDHOST/Cargo.toml" --offline --release
HOST="$TARGET/release/b3-oldhost"

run_one() {
  local work="$1"
  shift
  "$HOST" --block-dir "$RUN/blk-snap" --work-dir "$work" "$@"
}

run_one "$RUN/engine-807668" \
  --parent-dump "$PARENT_667" \
  --expect-dump "$SIDE_668" \
  --out-dump "$RUN/old-side-807668.jsonl" \
  --delta-out "$RUN/delta-807668.txt" \
  --root-height 807667 \
  --root-hash 000000000045a77729e8cd41187a4a5cd8f931e8b9fa7f5bec191c6747a0b9e9 \
  --side-hash 00000000003b961571cc5fef433fd29785f1c40018ff5fd1a646083a620e8998 \
  --tip-hash 00000000003b961571cc5fef433fd29785f1c40018ff5fd1a646083a620e8998

run_one "$RUN/engine-807986" \
  --parent-dump "$PARENT_985" \
  --expect-dump "$SIDE_986" \
  --out-dump "$RUN/old-side-807986.jsonl" \
  --delta-out "$RUN/delta-807986.txt" \
  --root-height 807985 \
  --root-hash 0000000000789579c331dd7447f22a40bc679a224f957a100609cd51c78b4313 \
  --side-hash 0000000000179f294f22a3d9cb082ef079d37e9d9d89a2270757344ab8fcac6a \
  --tip-hash 0000000000179f294f22a3d9cb082ef079d37e9d9d89a2270757344ab8fcac6a

run_one "$RUN/engine-807987" \
  --parent-dump "$PARENT_985" \
  --expect-dump "$SIDE_987" \
  --out-dump "$RUN/old-side-807987.jsonl" \
  --delta-out "$RUN/delta-807987.txt" \
  --root-height 807985 \
  --root-hash 0000000000789579c331dd7447f22a40bc679a224f957a100609cd51c78b4313 \
  --side-hash 0000000000179f294f22a3d9cb082ef079d37e9d9d89a2270757344ab8fcac6a \
  --side-hash 00000000003581895e8c3d82afb2c0a328fb905e1ad2ac61c2bf87586128f6e1 \
  --tip-hash 00000000003581895e8c3d82afb2c0a328fb905e1ad2ac61c2bf87586128f6e1

echo "outputs in $RUN"
