OUTPUT_ARCH(riscv)
ENTRY(rvtest_entry_point)
MEMORY
{
  /* The standalone test harness sizes its own guest, up to 16384 KiB.
     build.sh checks the remaining space for the stack and output window. */
  IMAGE (rwx) : ORIGIN = 0x1000, LENGTH = 16M
}
PHDRS
{
  text PT_LOAD FLAGS(5);
  data PT_LOAD FLAGS(6);
}
SECTIONS
{
  . = ORIGIN(IMAGE);
  .text : {
    *(.text.init)
    *(.text .text.*)
  } :text
  . = ALIGN(16);
  .data : {
    *(.rodata .rodata.*)
    *(.srodata .srodata.*)
    *(.data .data.*)
    *(.sdata .sdata.*)
    *(.bss .sbss .sbss.*)
    *(COMMON)
  } :data
  PROVIDE(__global_pointer$ = . + 0x800);
}
