pub mod devices;
pub mod display;
pub mod isolation;
pub mod memory;
#[cfg(not(feature = "internet"))]
pub mod reader;
pub mod rtc;
use core::arch::asm;

const COM1: u16 = 0x3f8;

pub fn start() {
    // SAFETY: ring 0, single CPU. Mask IRQs until a future kernel installs an IDT.
    unsafe {
        asm!("cli", options(nostack));
    }
    // Disable UART interrupts, select 115200 8N1, clear FIFOs and enable DTR/RTS.
    for (register, byte) in [(1, 0), (3, 128), (0, 1), (1, 0), (3, 3), (2, 199), (4, 3)] {
        out(register, byte);
    }
}

fn out(register: u16, byte: u8) {
    // SAFETY: private callers only address the emulated COM1 registers in ring 0.
    unsafe {
        asm!("out dx, al", in("dx") COM1 + register, in("al") byte, options(nostack));
    }
}

pub struct Serial;
impl core::fmt::Write for Serial {
    fn write_str(&mut self, s: &str) -> core::fmt::Result {
        for byte in s.bytes() {
            let mut ready = false;
            for _ in 0..10_000 {
                let flags: u8;
                // SAFETY: read only the virtual UART line status register.
                unsafe {
                    asm!("in al, dx", in("dx") COM1 + 5, out("al") flags, options(nostack));
                }
                if flags != 0xff && flags & 0x20 != 0 {
                    ready = true;
                    break;
                }
                core::hint::spin_loop();
            }
            if !ready {
                return Err(core::fmt::Error);
            }
            out(0, byte);
        }
        Ok(())
    }
}

pub fn halt() -> ! {
    loop {
        // SAFETY: no runnable work and no interrupt handlers. Stay idle on wake.
        unsafe {
            asm!("cli", "hlt", options(nostack));
        }
    }
}
#[cfg(not(feature = "internet"))]
pub mod disk;
