#![no_std]
#![no_main]
//! Only the embedded sample is accessible. No device, socket or file interface.
extern crate alloc;
use gx_video as codec;
mod run;

#[global_allocator]
static ALLOC: linked_list_allocator::LockedHeap = linked_list_allocator::LockedHeap::empty();
const SIZE: usize = 1536 * 1024;
static mut HEAP: [u8; SIZE] = [0; SIZE];

fn call(op: usize, arg: usize) -> usize {
    let value;
    // SAFETY: syscall accepts scalar arguments and accesses the fixed mailbox.
    unsafe { core::arch::asm!("int 0x80",inout("rax") op=>value,in("rdi") arg) }
    value
}
#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    call(1, 1);
    loop {
        core::hint::spin_loop()
    }
}
#[no_mangle]
#[link_section = ".text._start"]
pub extern "C" fn _start(ptr: usize, len: usize) -> ! {
    assert_eq!(len, 10);
    // SAFETY: this process has one entry point and its own RW data segment.
    unsafe {
        ALLOC
            .lock()
            .init(core::ptr::addr_of_mut!(HEAP).cast(), SIZE)
    }
    run::play(|pixels| {
        assert!(pixels.len() <= 1024);
        // SAFETY: the loader places a page-aligned 4096-byte output mailbox
        // one page below the read-only input. The kernel copies before ACK.
        unsafe {
            core::ptr::copy_nonoverlapping(pixels.as_ptr(), (ptr - 4096) as *mut u32, pixels.len())
        }
        assert_eq!(call(15, pixels.len()), pixels.len());
    });
    call(1, 0);
    loop {
        core::hint::spin_loop()
    }
}
