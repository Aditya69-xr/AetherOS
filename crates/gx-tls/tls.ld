ENTRY(_start)
PHDRS { text PT_LOAD FLAGS(5); data PT_LOAD FLAGS(6); }
SECTIONS {
    . = 0x200000000000;
    .text : { KEEP(*(.text._start)) *(.text .text.* .ltext .ltext.* .rodata .rodata.* .lrodata .lrodata.* .data.rel.ro* .got .got.*) } :text
    . = 0x200000400000;
    .data : { BYTE(0) *(.data .data.* .ldata .ldata.*) } :data
    .bss (NOLOAD) : { *(.bss .bss.* .lbss .lbss.* COMMON) } :data
    /DISCARD/ : { *(.eh_frame*) *(.comment*) }
}
