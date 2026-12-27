/* Where the added code goes, and Mountain's routines it calls (dial program, version 24). */
stock_redraw = 0x9280 + 1;
stock_turned = 0x77c4 + 1;
stock_pressed = 0x7050 + 1;
stock_menu = 0x76f8 + 1;
stock_draw = 0x980c + 1;
stock_draw_stored = 0x978c + 1;
stock_divide = 0x3cf8 + 1;
stock_fetch = 0x7fac + 1;
ENTRY(dash)
SECTIONS {
  . = 0x10aec;
  .added : { *(.text.dash) *(.text*) *(.rodata*) }
  .memory : { *(.data*) *(.bss*) *(COMMON) }
  ASSERT(SIZEOF(.memory) == 0, "the dash must not have memory of its own")
  /DISCARD/ : { *(.ARM.*) *(.comment) *(.note*) }
}
