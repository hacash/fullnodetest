#!/bin/bash
# Build ACT 4.1 self-checking ELFs for one calc profile (0..3).
#
# Environment expected under fullnodetest/conformance/tools/ (gitignored):
#   riscv/   riscv64-unknown-elf-gcc toolchain (riscv-collab 2026.10.29)
#   sail/    sail-riscv 0.16 prebuilt simulator
#   venv/    python with the ACT framework (act/testgen/covergroupgen CLIs)
#   bin/     portable ruby + bundler wrappers (ruby, gem, bundle)
#   udbcache/  XDG_CACHE_HOME holding the udb gem's espresso/eqntott/must/z3
#
# Usage: run-act.sh <profile 0|1|2|3> [extra make vars...]
#   e.g. run-act.sh 0 EXTENSIONS=I
# Artifacts land in conformance/work/<profile>/ (elfs/ + build/).
set -e
D="$(cd "$(dirname "$0")/.." && pwd)"        # conformance/
T="$D/tools"
P="$1"; shift
case "$P" in 0|1|2|3) ;; *) echo "usage: $0 <0|1|2|3> [make vars]" >&2; exit 2;; esac

export PATH="$T/riscv/bin:$T/sail/bin:$T/venv/bin:$T/bin:$PATH"
export XDG_CACHE_HOME="$T/udbcache"
# The ACT Makefile accepts an activated venv (VIRTUAL_ENV + CLIs on PATH).
export VIRTUAL_ENV="$T/venv"

CONFIG="$D/dut/calc-p$P/test_config.yaml"
WORK="$D/work/calc-p$P"
cd "$D/upstream/riscv-arch-test"

# Apply the documented, idempotent DUT-wiring patches to the local clone
# (see patch-upstream.sh): no-C profiles rewrite the `.option rvc` brackets,
# C profiles keep the upstream env verbatim. The SIGUPD diagnostic-word
# relocation applies to every profile.
if [ "$P" = 0 ] || [ "$P" = 1 ]; then
  "$D/dut/patch-upstream.sh" noc
else
  "$D/dut/patch-upstream.sh"
fi

mkdir -p "$WORK"
CONFIG_FILES="$CONFIG" WORKDIR="$WORK" make "$@"
