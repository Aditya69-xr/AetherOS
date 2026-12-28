#![no_std]
#![no_main]
//! A disposable calculator. Only the first key and the reply mailbox are mapped.
#[global_allocator]
static ALLOC: linked_list_allocator::LockedHeap = linked_list_allocator::LockedHeap::empty();
static mut HEAP: [u8; 65536] = [0; 65536];

fn call(number: usize, arg: usize) -> usize {
    let result;
    // SAFETY: integer-only service, preserves all other registers.
    unsafe { core::arch::asm!("int 0x80", inout("rax")number=>result,in("rdi")arg) }
    result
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
    // SAFETY: one thread, static private heap and a loader-owned input page.
    let mut key = unsafe {
        ALLOC
            .lock()
            .init(core::ptr::addr_of_mut!(HEAP).cast(), 65536);
        *(ptr as *const u8)
    };
    let mut calc = desktop::Calculator::default();
    loop {
        #[cfg(feature = "fault-lab")]
        if key == 255 {
            // The scheduler must refuse the desktop-only network operation.
            call(19, 1);
            panic!()
        }
        let out = calc.step(key);
        // SAFETY: mailbox is a separate page immediately before input.
        unsafe { core::ptr::copy_nonoverlapping(out.as_ptr(), (ptr - 4096) as *mut u8, out.len()) }
        key = call(20, out.len()) as u8;
    }
}
