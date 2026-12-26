#![no_std]
#![no_main]
// Read the first byte of boot.txt. Drop the read handle, prove stale
// access is denied and return the byte through the one-word mailbox.
#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! { loop { core::hint::spin_loop() } }
core::arch::global_asm!(r#"
.section .text._start,"ax"
.global _start
_start:
    mov edi, 1
    mov eax, 8
    int 0x80
    cmp rax, 4096
    ja fail
    test rax, rax
    jz fail
    mov rsi, rax
    mov eax, 4
    int 0x80
    cmp rax, -1
    jne fail
    xor esi, esi
    mov eax, 4
    int 0x80
    mov r12, rax
    mov eax, 7
    int 0x80
    test rax, rax
    jne fail
    mov eax, 4
    int 0x80
    cmp rax, -1
    jne fail
    mov edi, 2
    mov rsi, r12
    mov eax, 5
    int 0x80
    test rax, rax
    jne fail
    xor edi, edi
    jmp done
fail:
    mov edi, 1
done:
    mov eax, 1
    int 0x80
    ud2
"#);
