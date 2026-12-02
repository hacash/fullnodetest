# Hand-written calc kernel: executes the c.sw whitelist form through a real
# store round-trip. Runs through the same campaign path as every other image
# (pack_elf_min_mem -> gates A/B -> ledger PC trace).
# c.sw/c.lw q0 forms address rs1'/rs2'/rd' in x8..x15 only, so all operands
# use the s/a registers; the probe value stays within the 12-bit immediate.
    .option norvc
    .section .text.init
    .globl _start
_start:
    .option rvc
    li      a0, 0x549           # probe value
    addi    a1, sp, -64         # non-sp base inside the stack region
    c.sw    a0, 8(a1)           # target form: c.sw (quadrant 0, funct3 110)
    c.lw    a2, 8(a1)           # read it back compressed
    xori    a2, a2, 0x549
    bnez    a2, fail
    li      a7, 0               # HALT ecall: pass
    li      a0, 0
    li      a1, 0
    ecall
1:  j 1b
fail:
    li      a7, 0               # HALT ecall: fail
    li      a0, 1
    li      a1, 0
    ecall
1:  j 1b
