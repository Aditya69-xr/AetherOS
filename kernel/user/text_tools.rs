//! Read-only terminal job. The kernel copies only the file selected by the user.
#![no_std]
#![no_main]
#[path = "../../crates/memory/src/text_tools.rs"]
#[allow(dead_code)]
mod text_tools;

fn exit(code: u64) -> ! {
    // SAFETY: integer-only exit. This context never resumes.
    unsafe { core::arch::asm!("int 0x80",in("rax")1usize,in("rdi")code,options(noreturn)) }
}
#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    exit(0)
}

#[no_mangle]
#[link_section = ".text._start"]
extern "C" fn _start(ptr: *const u8, len: usize) -> ! {
    if len > text_tools::LIMIT {
        exit(0)
    }
    // SAFETY: the launcher maps the supplied bytes read-only in this root.
    let bytes = if len == 0 {
        &[][..]
    } else {
        unsafe { core::slice::from_raw_parts(ptr, len) }
    };
    exit(text_tools::scan(bytes))
}
