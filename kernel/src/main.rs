#![no_std]
#![no_main]
#![deny(unsafe_op_in_unsafe_fn)]
use bootloader_api::{entry_point, BootInfo, info::PixelFormat};
use core::{arch::asm, fmt::Write};
use framebuffer::Screen;
entry_point!(boot);

fn out(port:u16, byte:u8) {
    // SAFETY: ring 0, single CPU, only the virtual COM1 port range is used.
    unsafe {asm!("out dx, al",in("dx") port,in("al") byte,options(nomem,nostack));}
}
fn init_uart(){
    for (port,b) in [(1,0),(3,128),(0,1),(1,0),(3,3),(2,199),(4,11)] { out(0x3f8+port,b); }
}
struct Log;
impl core::fmt::Write for Log {
    fn write_str(&mut self,s:&str)->core::fmt::Result {
        for byte in s.bytes(){
            for _ in 0..10000 {
                let flags:u8;
                // SAFETY: read the emulated COM1 line status register only.
                unsafe {asm!("in al, dx", in("dx") 0x3fdu16,out("al") flags,options(nomem,nostack));}
                if flags & 32 != 0 {out(0x3f8,byte);break;}
            }
        }
        Ok(())
    }
}
fn halt()->! {
    // SAFETY: single-core milestone with no installed interrupt handlers.
    loop {unsafe {asm!("cli","hlt",options(nomem,nostack));}}
}
fn fail(reason:&str)->! {let _=writeln!(Log,"AETHER_FAIL {}",reason);halt()}
#[panic_handler]
fn panic(_: &core::panic::PanicInfo<'_>)->! {fail("panic")}
fn boot(info:&'static mut BootInfo)->! {
    // SAFETY: do not receive maskable IRQs before installing an IDT.
    unsafe {asm!("cli",options(nomem,nostack));}
    init_uart();
    let _=writeln!(Log,"BOOT_ENTRY\nSERIAL_OK");
    let Some(fb)=info.framebuffer.as_mut() else {fail("no framebuffer")};
    let m=fb.info();
    let bgr=match m.pixel_format { PixelFormat::Rgb=>false,PixelFormat::Bgr=>true,_=>fail("pixel format") };
    if m.width<360 || m.height<180 {fail("resolution")}
    let Some(mut screen)=Screen::new(fb.buffer_mut(),m.width,m.height,m.stride,m.bytes_per_pixel,bgr)
        else {fail("bad framebuffer layout")};
    let _=writeln!(Log,"FRAMEBUFFER_OK {}x{}",m.width,m.height);
    screen.clear();
    let _=write!(screen,"AETHER OS\nV{}\n{} X {}\nREADY",env!("CARGO_PKG_VERSION"),m.width,m.height);
    let _=writeln!(Log,"AETHER_READY");
    halt()
}
