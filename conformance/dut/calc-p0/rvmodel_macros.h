# rvmodel_macros.h
# DUT-specific macro definitions for the Hacash calc micro-VM (RV64 consensus
# container engine). Four ISA profiles share this header; the profile byte is
# a property of the packed container, not of the test env.
#
# calc contract (fullnode vm/src/calc/SPEC.md):
#   - entry register state is the LP64 extern "C" four-argument ABI
#     (a0=input_ptr a1=input_len a2=output_ptr a3=output_cap, sp=stack_top);
#   - `ecall` with a7=0 is HALT: a0 is the exit code (0 = success, nonzero =
#     Trap-class abort), a1 is the output length;
#   - there is no MMIO console, no CLINT, no CSR file, no tohost: printing is
#     a no-op and interrupts do not exist;
#   - FENCE is a nop; every load/store runs at any alignment (Zicclsm).
#
# The ACT framework compiles the Sail signature build with tests/env/
# sail_macros.h included AFTER this header, which overrides termination to
# the HTIF `tohost` mechanism Sail understands. This header therefore only
# has to be correct for the self-checking ELF that runs on the DUT itself.
# The `tohost`/`fromhost` symbols still exist in .data so both builds agree
# on every data address.

#ifndef _RVMODEL_MACROS_H
#define _RVMODEL_MACROS_H

#define RVMODEL_DATA_SECTION \
        .pushsection .tohost,"aw",@progbits;                \
        .balign 8; .global tohost; tohost: .dword 0;         \
        .balign 8; .global fromhost; fromhost: .dword 0;     \
        .popsection

##### TERMINATION #####

# calc HALT: a7=0 ecall. a0 carries the exit code: 0 passes, nonzero is the
# Trap receipt. ACT4 failure diagnostics (failing testcase, register values,
# expected/actual) are stored by RVTEST_FAILURE_CODE into the
# begin_failure_scratch memory region before the halt, so the campaign diffs
# full guest memory against the Sail reference rather than decoding a0.
#define RVMODEL_HALT_PASS \
  li a7, 0                ;\
  li a0, 0                ;\
  li a1, 0                ;\
  ecall                   ;\
1: j 1b

#define RVMODEL_HALT_FAIL \
  li a7, 0                ;\
  li a0, 1                ;\
  li a1, 0                ;\
  ecall                   ;\
1: j 1b

##### IO #####

# No console: consume nothing, clobber nothing.
#define RVMODEL_IO_WRITE_STR(_R1, _R2, _R3, _STR_PTR)

#endif /* _RVMODEL_MACROS_H */
