/* ACT link script for the Hacash calc micro-VM.
 *
 * calc memory model (fullnode vm/src/calc/SPEC.md §1/§3):
 *   - CODE_BASE = 0x1000: guest image starts here (TEST_BASE = 0x1000);
 *   - ONLY PT_LOAD segments are mapped; holes between segments are unmapped
 *     for load, store AND fetch — so unlike the sample ACT script the stack
 *     must live INSIDE a PT_LOAD (a NOLOAD section that extends the RW
 *     segment's memsz), never in a bare location-counter gap;
 *   - W^X is enforced at admission: RX (.text*), R (.rodata), RW
 *     (.data/.bss/.tohost/.stack) — three PT_LOADs, linked with -n so
 *     nothing is padded to page boundaries;
 *   - .text.rvmodel stays LAST (ACT requirement: variable-size model code
 *     must not move test data addresses) and is a second RX segment; the
 *     entry jump to rvmodel_boot is an explicit jalr, never fall-through.
 *
 * The production L1 window is 64 KiB total (mem_kib <= 64) and the stored
 * image is capped at SpaceCap::calc_image_max (16383 bytes + u16 prefix <=
 * 65535). Images that exceed that are still built — RAM_LENGTH below is the
 * Sail-side ceiling — but the campaign registers them as EXCLUDED_OVER_CAP;
 * only images whose packed container admits under SpaceCap::new(0) go
 * through the chain gates.
 *
 * RAM_LENGTH and the sail.json memory.regions entry must stay in sync
 * (ACT README): both are 16 MiB here so big images still build and run on
 * Sail under the engine ceiling.
 */

RAM_ORIGIN = 0x1000;
RAM_LENGTH = 0x1000000;
TEST_BASE = RAM_ORIGIN;
NUM_HARTS = 1;

/* C tests use the linker stack; asm tests override to 128 bytes via
 * -Wl,--defsym=__stack_size=128. 2 KiB is ample for the ACT C runtime and
 * keeps C-test images inside the production window. */
STACK_SIZE = 0x800;

OUTPUT_ARCH( "riscv" )
ENTRY(rvtest_entry_point)

/* Explicit program headers: calc admission is W^X per PT_LOAD, and without
 * these GNU ld merges .text.rvmodel (RX) into the RW data segment. */
PHDRS
{
  text    PT_LOAD FLAGS(5); /* R+X */
  data    PT_LOAD FLAGS(6); /* R+W */
  rvmodel PT_LOAD FLAGS(5); /* R+X */
}

MEMORY
{
  ram (rwx) : ORIGIN = RAM_ORIGIN, LENGTH = RAM_LENGTH
}

PROVIDE(__stack_size = STACK_SIZE);
PROVIDE(__num_harts = NUM_HARTS);

SECTIONS
{
  ASSERT(TEST_BASE >= ORIGIN(ram) && TEST_BASE < ORIGIN(ram) + LENGTH(ram), "TEST_BASE is outside RAM; update TEST_BASE and RAM_ORIGIN/RAM_LENGTH in link.ld, and the matching memory.regions entry in sail.json")

  /* RX segment 1: test code. Entry is on a 4-byte (or 2-byte on C profiles)
   * instruction boundary at TEST_BASE. */
  .text.init   TEST_BASE : { *(.text.init) } > ram :text
  /* SUBALIGN(4): the env aligns .text.rvtest to 2^12 (RVTEST_CODE_END
   * fresh-page alignment); without this the linker zero-fills up to a
   * 4096-byte boundary and the padding words are not decodable. */
  .text.rvtest . : SUBALIGN(4) { *(.text.rvtest) *(.text.rvtest.*) } > ram :text

  /* Read-only data shares the RX segment (R is a subset of RX; calc
   * admission only forbids W^X). An empty .rodata must not create a
   * degenerate zero-address PT_LOAD. ALIGN(0x4000) from the sample is reduced to
   * 16: page-size holes would burn the 64 KiB production window. */
  . = ALIGN(16);
  .rodata . : { *(.rodata) *(.rodata.*) *(.srodata) *(.srodata.*) } > ram :text

  /* RW segment: .tohost (HTIF symbols for the Sail build; plain zeros on
   * calc), writable data, bss, then the stack as a NOLOAD section so the
   * whole span [data start, stack top) is one PT_LOAD: filesz covers
   * .data+.tohost, memsz extends through .bss and .stack, and the
   * memsz-filesz tail is zero-filled at container load (SPEC §1). */
  . = ALIGN(16);
  .data . : {
    *(.data) *(.data.*) *(.sdata) *(.sdata.*)
    *(.tohost) *(.tohost.*)
    *(.results) *(.results.*)
  } > ram :data

  .bss (NOLOAD) : {
    . = ALIGN(16);
    __bss_start = .;
    *(.sbss) *(.sbss.*) *(.bss) *(.bss.*) *(COMMON)
    . = ALIGN(16);
    __bss_end = .;
  } > ram :data

  .stack (NOLOAD) : {
    . = ALIGN(16);
    __stack_bottom = .;
    . += __stack_size * __num_harts;
    __stack_top = .;
  } > ram :data

  /* RX segment 2: model code, after data and stack (ACT requirement). */
  . = ALIGN(16);
  .text.rvmodel . : SUBALIGN(4) { *(.text.rvmodel) *(.text.rvmodel.*) *(.text) *(.text.*) } > ram :rvmodel

  . = ALIGN(16);
  _end = .;

  ASSERT(_end <= ORIGIN(ram) + LENGTH(ram), "ACT ELF exceeds RAM; increase RAM_LENGTH in link.ld and the matching memory.regions size in sail.json")
}
