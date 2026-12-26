# Single CPU, interrupts disabled until the user IRET. Integer-only workers.
.section .bss
.balign 8
saved_kernel: .quad 0
active_context: .quad 0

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
    mov qword ptr [rip+active_context], 0
    mov rsp, [rip+saved_kernel]
    pop r15
    pop r14
    pop r13
    pop r12
    pop rbp
    pop rbx
    ret
