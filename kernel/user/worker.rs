//! Integer-only built-in M4 acceptance program. No pointers from the host.
#![no_std]
#![no_main]
#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! { loop {core::hint::spin_loop()} }

core::arch::global_asm!(r#"
.section .text._start,"ax"
.global _start
_start:
    mov eax, 2
    int 0x80
    cmp eax, 14
    je exception_test
    cmp eax, 15
    je input_write
    cmp eax, 16
    je input_execute
    cmp eax, 11
    je bad_opcode
    cmp eax, 12
    je privileged
    cmp eax, 13
    je floating
    cmp eax, 1
    je worker
    cmp eax, 4
    je spinner
    cmp eax, 5
    je invalid
    cmp eax, 6
    je nx
    cmp eax, 7
    je readonly
    mov al, [rdi]
    jmp fail
exception_test:
    test edi, edi
    jnz debug_test
    xor ecx, ecx
    div ecx
    jmp fail
debug_test:
    pushfq
    or qword ptr [rsp], 0x100
    popfq
    nop
    jmp fail
input_write:
    mov byte ptr [rdi], 0
    jmp fail
input_execute:
    jmp rdi
bad_opcode:
    ud2
privileged:
    cli
    jmp fail
floating:
    fld1
    jmp fail
spinner:
    pause
    jmp spinner
invalid:
    mov eax, 255
    int 0x80
    jmp fail
nx:
    lea rax, [rsp-8]
    jmp rax
readonly:
    mov byte ptr [rip+_start], 0
fail:
    mov edi, 1
    mov eax, 1
    int 0x80
    ud2
worker:
    mov r12d, 40
    push r12
    xor eax, eax
    int 0x80
    cmp r12, [rsp]
    jne fail
    add r12, 2
    xor eax, eax
    int 0x80
    pop rbx
    cmp rbx, 40
    jne fail
    mov rdi, r12
    mov eax, 1
    int 0x80
    ud2
"#);
