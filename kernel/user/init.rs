#![no_std]
#![no_main]
// Handle 1 launches exactly one service. Handle 2 receives its result.
#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! { loop { core::hint::spin_loop() } }
core::arch::global_asm!(r#"
.section .text._start,"ax"
.global _start
_start:
    mov edi, 1
    mov eax, 3
    int 0x80
    cmp eax, 1
    jne fail
    mov eax, 3
    int 0x80
    cmp rax, -1
    jne fail
    mov eax, 4
    mov edi, 2
    xor esi, esi
    int 0x80
    cmp rax, -1
    jne fail
wait_message:
    mov eax, 6
    mov edi, 2
    int 0x80
    cmp rax, -1
    je wait_message
    cmp eax, 65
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
