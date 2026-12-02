#!/bin/bash
# Rebuild the riscv-tests corpus (set 2) from the locked upstream clones into
# calc-shaped self-check ELFs. Fresh compile per the campaign rules — the
# 176 ELF fixtures committed under fullnode vm/tests are reference-only.
#
# Output layout (consumed by src/tests/calc_conformance/common.rs):
#   conformance/riscv-tests/<suite>-p<profile>/<test>.elf
#
# Groups:
#   p0: rv64ui rv64um                @ -march=rv64im
#   p1: rv64uzba/uzbb/uzbs/uzbc      @ -march=rv64im_zba_zbb_zbs_zbc
#   p2: rv64ui rv64um                @ -march=rv64imc   (compressed I/M)
#   p3: rv64uzba/uzbb/uzbs/uzbc      @ -march=rv64imc_zba_zbb_zbs_zbc
#                                     (one instruction stream with BOTH
#                                     compressed and bitmanip encodings)
#
# Exclusions (registered, never silent):
#   - fence_i.S: Zifencei, out of profile.
#   - ma_data.S: expects misaligned traps; the machine is Zicclsm and must
#     execute them.
#   - the rv64uc/rvc.S data-in-executable case: the whole rv64uc suite is
#     out of scope (compressed coverage comes from ACT Zca + per-form
#     kernels); the embedded-data case would be rejected by admission.
#   - all ua/uf/ud/si/mi suites: out of profile.
set -e
D="$(cd "$(dirname "$0")/.." && pwd)"
T="$D/tools"
SRC="$D/upstream/riscv-tests"
OUT="$D/riscv-tests"
GCC="$T/riscv/bin/riscv64-unknown-elf-gcc"
ENV="$D/dut/riscv-tests-env"

cp "$D/upstream/riscv-test-env/encoding.h" "$ENV/encoding.h"

COMMON=(-mabi=lp64 -mcmodel=medany -static -nostdlib -nostartfiles
        -mno-relax -O1 -I "$ENV" -I "$SRC/isa/macros/scalar"
        -T "$ENV/link.ld" -Wl,--no-warn-rwx-segments -Wl,-n)

build_group() { # suite profile march
  local suite="$1" p="$2" march="$3"
  local dir="$OUT/$suite-p$p"
  rm -rf "$dir"; mkdir -p "$dir"
  local n=0 skipped=0
  for src in "$SRC"/isa/$suite/*.S; do
    local base
    base="$(basename "$src" .S)"
    case "$base" in
      fence_i|ma_data)
        echo "EXCLUDE $suite/$base: $([ $base = fence_i ] && echo 'Zifencei out of profile' || echo 'expects misaligned traps; machine is Zicclsm')"
        skipped=$((skipped+1)); continue;;
    esac
    "$GCC" "${COMMON[@]}" -march="$march" "$src" -o "$dir/$suite-$base.elf" 2>"$dir/.${base}.log" \
      || { echo "COMPILE-FAIL $suite/$base:"; cat "$dir/.${base}.log"; exit 1; }
    rm -f "$dir/.${base}.log"
    n=$((n+1))
  done
  echo "$suite-p$p ($march): $n ELFs, $skipped excluded"
}

rm -rf "$OUT"; mkdir -p "$OUT"
build_group rv64ui 0 rv64im
build_group rv64um 0 rv64im
build_group rv64ui 1 "rv64im_zba_zbb_zbs_zbc"
build_group rv64um 1 "rv64im_zba_zbb_zbs_zbc"
build_group rv64uzba 1 "rv64im_zba_zbb_zbs_zbc"
build_group rv64uzbb 1 "rv64im_zba_zbb_zbs_zbc"
build_group rv64uzbs 1 "rv64im_zba_zbb_zbs_zbc"
build_group rv64uzbc 1 "rv64im_zba_zbb_zbs_zbc"
build_group rv64ui 2 rv64imc
build_group rv64um 2 rv64imc
build_group rv64ui 3 "rv64imc_zba_zbb_zbs_zbc"
build_group rv64um 3 "rv64imc_zba_zbb_zbs_zbc"
build_group rv64uzba 3 "rv64imc_zba_zbb_zbs_zbc"
build_group rv64uzbb 3 "rv64imc_zba_zbb_zbs_zbc"
build_group rv64uzbs 3 "rv64imc_zba_zbb_zbs_zbc"
build_group rv64uzbc 3 "rv64imc_zba_zbb_zbs_zbc"

# Repo per-form compressed/trap kernels (fullnode vm/tests fixtures, build
# only — never committed as new vm/tests cases): C form coverage +
# c.ebreak/c.unimp trap probes, deployed on both compressed profiles.
for p in 2 3; do
  mkdir -p "$OUT/rvc-p$p"
  for k in rvc_forms rvc_ebreak rvc_unimp; do
    cp "$D/upstream/rvc-kernels/$k.elf" "$OUT/rvc-p$p/$k.elf"
  done
done

# Hand-written kernels (dut/calc-kernels, committed): shortest
# per-form probes for whitelist forms the official corpora never emit.
mkdir -p "$OUT/calc-kernels-p2"
for src in "$D"/dut/calc-kernels/*.S; do
  base="$(basename "$src" .S)"
  "$GCC" "${COMMON[@]}" -march=rv64imc "$src" -o "$OUT/calc-kernels-p2/$base.elf"
done

echo "riscv-tests corpus built under $OUT"
