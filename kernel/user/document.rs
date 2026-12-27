#![no_std]
#![no_main]
#[path = "../../crates/memory/src/document.rs"]
mod document;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! { exit(0) }
fn exit(code:usize)->! {
    // SAFETY: integer-only exit syscall. This task never resumes.
    unsafe {core::arch::asm!("int 0x80",in("rax") 1usize,in("rdi") code,options(noreturn))}
}
#[no_mangle]
#[link_section=".text._start"]
extern "C" fn _start(input:*const u8,len:usize)->!{
    if len==0 || len>5820 {exit(0)}
    // SAFETY: private read-only pages are mapped for the exact input span.
    let data=unsafe{core::slice::from_raw_parts(input,len)};
    exit(document::document_kind(data))
}
