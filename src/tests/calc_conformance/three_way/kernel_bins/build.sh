#!/bin/sh
# Rebuild the tier-1 conformance kernel ELFs (g16 fixtures).
# Same recipe as fullnode vm/tests/fixtures/workloads/build.sh: rust-src +
# the riscv64im custom target (no C, no B, no F/D, no A), fully offline.
# Products are copied into ../fixtures/ and committed.
set -e
# Match the compiler used to pin the ELF instruction counts.
export RUSTUP_TOOLCHAIN=1.92.0
export CARGO_TARGET_DIR=target
cd "$(dirname "$0")"
touch src/bin/*.rs src/*.rs
RUSTC_BOOTSTRAP=1 cargo build --locked \
  -Zbuild-std=core,compiler_builtins \
  -Zbuild-std-features=compiler-builtins-mem \
  --release --offline
OUT=target/riscv64im_zicclsm/release
DEST="$(cd .. && pwd)/fixtures"
mkdir -p "$DEST"
for b in asset_codec amm_math stable_asset_math options; do
  cp "$OUT/$b" "$DEST/$b.elf"
done
echo "rebuilt tier-1 elves in $DEST"
