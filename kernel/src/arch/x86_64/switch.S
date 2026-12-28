# Single CPU, interrupts disabled until the user IRET. Only the TLS worker has SSE2 enabled.
.section .bss
.balign 8
saved_kernel: .quad 0
saved_cr0: .quad 0
active_context: .quad 0
saved_cr4: .quad 0
.balign 16
kernel_fx: .zero 512

.section .text
.global dispatch_user
dispatch_user:
    push rbx
    push rbp
    push r12
    push r13
    push r14
    push r15
    mov [rip+saved_kernel], rsp
    mov [rip+active_context], rdi
    # Block x87/SIMD access during integer-only tasks. Restore on every exit.
    mov rax, cr0
    mov [rip+saved_cr0], rax
    mov rdx, [rdi+168]
    test rdx, rdx
    jz integer_task
    # No XSAVE/AVX in the guest ABI. Preserve the caller's control bits.
    and rax, -13
    mov cr0, rax
    mov rax, cr4
    mov [rip+saved_cr4], rax
    and rax, -262145
    or rax, 0x600
    mov cr4, rax
    fxsave64 [rip+kernel_fx]
    fxrstor64 [rdx]
    jmp load_context
integer_task:
    or rax, 8
    mov cr0, rax
load_context:
    mov rsp, rdi
    pop rax
    pop rdi
    pop rsi
    pop rdx
    pop rcx
    pop rbx
    pop rbp
    pop r8
    pop r9
    pop r10
    pop r11
    pop r12
    pop r13
    pop r14
    pop r15
    iretq

.global task_timer
task_timer:
    test byte ptr [rsp+8], 3
    jz kernel_timer
    push 2
    jmp save_context
kernel_timer:
    jmp [rip+{timer}]

.global task_fault
task_fault:
    test byte ptr [rsp+16], 3
    jz kernel_fault
    # CPU already pushed a page fault code. Tag it separately from syscalls.
    or qword ptr [rsp], 256
    jmp save_context
kernel_fault:
    jmp [rip+{fault}]

# Only terminate a user task. Preserve the exact original error-code
# layout for exceptions raised in kernel mode.
.macro trap_gate name, target, vector, error
.global \name
\name:
    test byte ptr [rsp+8+8*\error], 3
    jz 1f
    .if \error
    add rsp, 8
    .endif
    push 512+\vector
    jmp save_context
1:
    jmp [rip+\target]
.endm
trap_gate task_de, {de}, 0, 0
trap_gate task_db, {db}, 1, 0
trap_gate task_np, {np}, 11, 1
trap_gate task_ss, {ss}, 12, 1
trap_gate task_ac, {ac}, 17, 1
trap_gate task_mf, {mf}, 16, 0
trap_gate task_xm, {xm}, 19, 0

.global task_gp
task_gp:
    test byte ptr [rsp+16], 3
    jz kernel_gp
    add rsp, 8
    push 525
    jmp save_context
kernel_gp:
    jmp [rip+{gp}]
.global task_ud
task_ud:
    test byte ptr [rsp+8], 3
    jz kernel_ud
    push 518
    jmp save_context
kernel_ud:
    jmp [rip+{ud}]
.global task_nm
task_nm:
    test byte ptr [rsp+8], 3
    jz kernel_nm
    push 519
    jmp save_context
kernel_nm:
    jmp [rip+{nm}]
.global task_call
task_call:
    push 0
save_context:
    cld
    push r15
    push r14
    push r13
    push r12
    push r11
    push r10
    push r9
    push r8
    push rbp
    push rbx
    push rcx
    push rdx
    push rsi
    push rdi
    push rax
    mov rdi, [rip+active_context]
    mov rsi, rsp
    mov ecx, 15
    rep movsq
    lodsq
    mov ecx, 5
    rep movsq
    mov rdx, cr2
    mov [rdi], rdx
    cmp rax, 2
    jne restore_kernel
    mov al, 32
    out 32, al
    mov eax, 2
restore_kernel:
    mov rdx, [rip+active_context]
    mov rdx, [rdx+168]
    test rdx, rdx
    jz restore_control
    fxsave64 [rdx]
    fxrstor64 [rip+kernel_fx]
    mov rdx, [rip+saved_cr4]
    mov cr4, rdx
restore_control:
    mov rdx, [rip+saved_cr0]
    mov cr0, rdx
    mov qword ptr [rip+active_context], 0
    mov rsp, [rip+saved_kernel]
    pop r15
    pop r14
    pop r13
    pop r12
    pop rbp
    pop rbx
    ret
