#![no_std]
#![no_main]
#![deny(unsafe_op_in_unsafe_fn)]

mod arch;
use arch::x86_64::{halt, start, Serial};
use bootloader_api::{entry_point, info::PixelFormat, BootInfo};
use core::fmt::Write;
use framebuffer::{Format, Screen};

entry_point!(boot);

fn fail(reason: &str) -> ! {
    // No lock, formatting of PanicInfo, heap access or retry on a dead port.
    let _ = Serial.write_str("AETHER_FAIL ");
    let _ = Serial.write_str(reason);
    let _ = Serial.write_str("\n");
    halt()
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo<'_>) -> ! {
    fail("panic")
}

fn boot(info: &'static mut BootInfo) -> ! {
    start();
    if Serial.write_str("BOOT_ENTRY\nSERIAL_OK\n").is_err() {
        fail("serial timeout");
    }
    let Some(fb) = info.framebuffer.as_mut() else {
        fail("no framebuffer")
    };
    let m = fb.info();
    let format = match m.pixel_format {
        PixelFormat::Rgb => Format::Rgb,
        PixelFormat::Bgr => Format::Bgr,
        _ => Format::Unsupported,
    };
    let mut screen = match Screen::new(
        fb.buffer_mut(),
        m.width,
        m.height,
        m.stride,
        m.bytes_per_pixel,
        format,
    ) {
        Ok(screen) => screen,
        Err(reason) => fail(reason),
    };
    if writeln!(Serial, "FRAMEBUFFER_OK {}x{}", m.width, m.height).is_err() {
        fail("serial timeout");
    }
    if let Err(reason) = screen.splash(env!("CARGO_PKG_VERSION")) {
        fail(reason);
    }
    if Serial.write_str("AETHER_READY\n").is_err() {
        fail("serial timeout");
    }
    halt()
}
