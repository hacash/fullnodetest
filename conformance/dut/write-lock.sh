#!/bin/bash
# Write conformance.lock: every upstream commit, tool version, and the
# sha256 of each generated official ELF and its Sail `.sig`. The lock file
# is committed; the ELFs themselves are not.
set -e
D="$(cd "$(dirname "$0")/.." && pwd)"
LOCK="$D/../conformance.lock"

{
echo "# fullnodetest calc launch-conformance lock"
echo "# generated: $(date -u +%Y-%m-%dT%H:%M:%SZ) by conformance/dut/write-lock.sh"
echo
echo "[upstream]"
echo "riscv-arch-test = $(git -C "$D/upstream/riscv-arch-test" rev-parse HEAD) (act4)"
echo "riscv-tests     = $(git -C "$D/upstream/riscv-tests" rev-parse HEAD)"
echo "riscv-test-env  = $(git -C "$D/upstream/riscv-test-env" rev-parse HEAD)"
echo "sail-riscv      = 0.16 (prebuilt Linux x86_64 release tarball)"
echo "riscv-gnu-toolchain = 2026.10.29 riscv64-elf ($("$D/tools/riscv/bin/riscv64-unknown-elf-gcc" --version | head -1 | awk '{print $NF}'))"
echo
echo "[upstream-patches]"
echo "# applied to the local clones by dut/patch-upstream.sh (idempotent,"
echo "# identical for the Sail reference build and the DUT build):"
echo "#  1. no-C profiles: .option rvc -> .option norvc in tests/env"
echo "#     {rvtest_setup,rvtest_trap_handler,utils}.h"
echo "#  2. tests/env/signature.h + rvtest_setup.h + rvtest_failure_code.h:"
echo "#     never-executed RVTEST_WORD_PTR diagnostic words relocated from the"
echo "#     instruction stream into .data.sigupd"
echo
echo "[artifacts]"
} > "$LOCK"

# ACT: work/calc-p<N>/calc-p{0..3}/elfs/**.elf with build/**.sig
for p in 0 1 2 3; do
  W="$D/work/calc-p$p/calc-p$p"
  [ -d "$W/elfs" ] || continue
  ( cd "$W"
    find elfs -name '*.elf' | sort | while read -r e; do
      sig="build/${e#elfs/}"; sig="${sig%.elf}.sig"
      if [ -f "$sig" ]; then
        printf 'act p%s %-30s elf=%s sig=%s\n' "$p" "$(basename "$e" .elf)" \
          "$(sha256sum "$e" | cut -d" " -f1)" "$(sha256sum "$sig" | cut -d" " -f1)"
      else
        printf 'act p%s %-30s elf=%s sig=-\n' "$p" "$(basename "$e" .elf)" \
          "$(sha256sum "$e" | cut -d" " -f1)"
      fi
    done )
done >> "$LOCK"

# riscv-tests: riscv-tests/<group>-p<N>/<test>.elf
( cd "$D"
  find riscv-tests -name '*.elf' | sort | while read -r e; do
    printf 'riscv-tests %-36s elf=%s\n' "${e#riscv-tests/}" "$(sha256sum "$e" | cut -d" " -f1)"
  done ) >> "$LOCK"

echo "wrote $LOCK: $(grep -c 'elf=' "$LOCK") artifacts"
