//! Typed local addresses only. No console, allocator, storage or network ABI.
#![no_std]
#![no_main]

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    exit(0)
}

fn exit(code: usize) -> ! {
    // SAFETY: Aether exit accepts an integer and never resumes the task.
    unsafe { core::arch::asm!("int 0x80", in("rax") 1usize, in("rdi") code, options(noreturn)) }
}

#[no_mangle]
#[link_section = ".text._start"]
extern "C" fn _start(data: *const u8, len: usize) -> ! {
    if len > 96 {
        exit(0);
    }
    // SAFETY: the loader places the bounded address at the bottom of this
    // task's private stack page, separately from the stack top.
    let address = unsafe { core::slice::from_raw_parts(data, len) };
    let code = match address {
        b"aether://home" => 1,
        b"aether://terminal" => 2,
        b"aether://privacy" => 3,
        b"aether://kernel" => 4,
        b"aether://keys" => 5,
        b"aether://lab" => 7,
        s if s.starts_with(b"https://") => 6,
        _ => 0,
    };
    exit(code)
}
