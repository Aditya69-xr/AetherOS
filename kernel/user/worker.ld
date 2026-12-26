ENTRY(_start)
PHDRS { text PT_LOAD FLAGS(5); }
SECTIONS {
    . = 0x200000000000;
    .text : { KEEP(*(.text._start)) *(.text .text.* .ltext .ltext.* .rodata .rodata.* .lrodata .lrodata.*) } :text
    /DISCARD/ : { *(.eh_frame*) *(.comment*) }
}
