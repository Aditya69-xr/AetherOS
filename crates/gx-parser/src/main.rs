#![no_std]
#![no_main]
fn exit(code: usize) -> ! {
    // SAFETY: integer-only exit, no pointers passed back to the kernel.
    unsafe { core::arch::asm!("int 0x80",in("rax") 1usize,in("rdi") code,options(noreturn)) }
}
#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    exit(0)
}
#[no_mangle]
#[link_section = ".text._start"]
pub extern "C" fn _start(ptr: usize, len: usize) -> ! {
    if !(1..=32769).contains(&len) {
        exit(0)
    }
    // SAFETY: worker loader provides an exclusive output page immediately
    // before the read-only input mapping. Neither overlaps the stack.
    let (input, out) = unsafe {
        (
            core::slice::from_raw_parts(ptr as *const u8, len),
            &mut *((ptr - 4096) as *mut [u8; 4096]),
        )
    };
    exit(gx_parser::parse(input, out).map_or(0, |n| n + 1))
}
