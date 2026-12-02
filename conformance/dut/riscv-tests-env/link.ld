/* Link script for riscv-tests on the calc micro-VM: base 0x1000, one RX
 * segment for code, one RW segment for data (bss extends memsz), stack
 * inside the RW PT_LOAD so no unmapped hole sits under sp. */

OUTPUT_ARCH( "riscv" )
ENTRY(_start)

PHDRS
{
  text PT_LOAD FLAGS(5); /* R+X */
  data PT_LOAD FLAGS(6); /* R+W */
}

SECTIONS
{
  . = 0x1000;
  .text.init : { *(.text.init) } :text
  .text : SUBALIGN(4) { *(.text) *(.text.*) } :text

  . = ALIGN(16);
  .data : { *(.tohost) *(.rodata*) *(.data) *(.data.*) *(.sdata*) } :data
  .bss (NOLOAD) : {
    . = ALIGN(16);
    __bss_start = .;
    *(.sbss) *(.sbss.*) *(.bss) *(.bss.*) *(COMMON)
    . = ALIGN(16);
    __bss_end = .;
  } :data
  .stack (NOLOAD) : {
    . = ALIGN(16);
    __stack_bottom = .;
    . += 0x800;
    __stack_top = .;
  } :data

  . = ALIGN(16);
  _end = .;
}
