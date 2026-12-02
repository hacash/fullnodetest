#!/bin/bash
# Idempotent patches to the local riscv-arch-test clone (act4 @ locked
# commit) that wire the suite to the calc container format. Every patch is
# applied IDENTICALLY to the Sail reference build and the DUT self-check
# build (they only differ through tests/env/sail_macros.h, which the
# framework itself includes after the DUT macros), so the Sail `.sig`
# reference and the DUT ELF stay directly comparable. No executed
# instruction, signature value, or expectation is changed.
#
#  1. tests/env/{rvtest_setup,rvtest_trap_handler,utils}.h — no-C profiles:
#     `.option rvc` brackets are rewritten to `.option norvc` so the
#     assembler neither emits compressed padding nor sets EF_RISCV_RVC on
#     profiles whose container byte has no C (profiles 2/3 keep the upstream
#     headers verbatim; run-act.sh restores tests/env before each run).
#     Same accommodation the ACT 2.x harness (fullnode vm/tests/archtest)
#     made.
#  2. tests/env/signature.h — RVTEST_SIGUPD embeds two RVTEST_WORD_PTR
#     diagnostic words (failing-case label + string pointer) in the middle
#     of the executable stream, jumped over on the pass path. calc admission
#     requires every RX byte to decode as a whitelisted instruction, so the
#     never-executed words are relocated to `.data.sigupd` (a writable data
#     input section the calc link script places in the RW segment). The
#     pass path, the signature region, and the self-check comparisons are
#     byte-identical; only failure-path diagnostics (which the calc env
#     no-ops anyway) read from a different location.
set -e
ACT="$(cd "$(dirname "$0")/../upstream/riscv-arch-test" && pwd)"
cd "$ACT"

# (1) no-C accommodation, argument: "noc" rewrites, anything else restores.
if [ "$1" = "noc" ]; then
  sed -i 's/^  \.option rvc$/  .option norvc/' tests/env/rvtest_setup.h
  sed -i 's/^\.option rvc.*allow compress.*$/.option norvc/' tests/env/rvtest_trap_handler.h
  sed -i 's/^    \.option rvc     ;\\$/    .option norvc    ;\\/' tests/env/utils.h
else
  git checkout -- tests/env/rvtest_setup.h tests/env/rvtest_trap_handler.h tests/env/utils.h
fi

# (2) SIGUPD diagnostic words -> .data.sigupd (idempotent).
python3 - <<'PY'
import re, pathlib

def relocate_macro_quads(f):
    p = pathlib.Path(f)
    src = p.read_text()
    old = """    RVTEST_WORD_PTR _INST_PTR                              ;\\
    RVTEST_WORD_PTR _STR_PTR                               ;\\
"""
    new = """    .pushsection .data.sigupd,"aw",@progbits              ;\\
    .balign 8                                              ;\\
    RVTEST_WORD_PTR _INST_PTR                              ;\\
    RVTEST_WORD_PTR _STR_PTR                               ;\\
    .popsection                                            ;\\
"""
    if old in src:
        p.write_text(src.replace(old, new))
        print(f"{f}: SIGUPD macro diagnostic words relocated")
    else:
        print(f"{f}: macro sites already patched")

def relocate_bare_words(f):
    """Wrap every bare in-stream RVTEST_WORD_PTR/.word directive."""
    p = pathlib.Path(f)
    lines = p.read_text().splitlines(keepends=True)
    out, n = [], 0
    for line in lines:
        m = re.match(r"^(\s*)(RVTEST_WORD_PTR\s+\w+|\.word\s+CSR_\w+)\s*$", line)
        if m:
            out.append(f"{m.group(1)}.pushsection .data.sigupd,\"aw\",@progbits\n")
            out.append(f"{m.group(1)}.balign 8\n")
            out.append(line)
            out.append(f"{m.group(1)}.popsection\n")
            n += 1
        else:
            out.append(line)
    if n:
        p.write_text("".join(out))
    print(f"{f}: {n} bare diagnostic words relocated")

relocate_macro_quads("tests/env/signature.h")
relocate_bare_words("tests/env/rvtest_setup.h")
relocate_bare_words("tests/env/rvtest_failure_code.h")
relocate_bare_words("tests/env/rvtest_trap_handler.h")
PY
