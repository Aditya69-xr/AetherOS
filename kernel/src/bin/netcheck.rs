//! Test-only boot target for QEMU's isolated NE2000. No desktop, storage,
//! general-purpose networking or interrupt handlers in this image.
#![no_std]
#![no_main]
use bootloader_api::{entry_point, BootInfo};
use x86_64::instructions::port::Port;
entry_point!(boot);

const MAC: [u8; 6] = [0x52, 0x54, 0, 0x12, 0x34, 0x56];
const LOCAL: [u8; 4] = [10, 0, 2, 15];
const ROUTER: [u8; 4] = [10, 0, 2, 2];
fn put(reg: u16, value: u8) {
    // SAFETY: exclusive access to the fixed ISA adapter in the test VM.
    unsafe { Port::<u8>::new(0x300 + reg).write(value) }
}
fn get(reg: u16) -> u8 {
    // SAFETY: same fixed ISA adapter. No competing interrupt handler.
    unsafe { Port::<u8>::new(0x300 + reg).read() }
}
fn finish(status: &str) -> ! {
    for b in status.bytes() {
        // SAFETY: the test harness supplies only debugcon and debug-exit here.
        unsafe { Port::<u8>::new(0xe9).write(b) }
    }
    unsafe { Port::<u32>::new(0xf4).write(1) }
    loop {
        x86_64::instructions::hlt()
    }
}
#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    finish("panic")
}

fn transfer(page: u8, write: bool, frame: &mut [u8; 60]) {
    // Transfer one fixed size frame via the adapter's internal RAM.
    put(0, 0x22);
    put(7, 0x40);
    put(8, 0);
    put(9, page);
    put(10, 60);
    put(11, 0);
    put(0, if write { 0x12 } else { 0x0a });
    for b in frame {
        if write {
            put(16, *b)
        } else {
            *b = get(16)
        }
    }
    if get(7) & 0x40 == 0 {
        finish("transfer failed")
    }
}
fn boot(_: &'static mut BootInfo) -> ! {
    let reset = get(31);
    put(31, reset);
    if get(7) & 0x80 == 0 {
        finish("no adapter")
    }
    // Byte data port, receive ring 0x46..0x80. Mask IRQs and poll once.
    for (reg, v) in [
        (0, 0x21),
        (14, 0x48),
        (10, 0),
        (11, 0),
        (12, 0x20),
        (13, 2),
        (1, 0x46),
        (2, 0x80),
        (3, 0x46),
        (7, 0xff),
        (15, 0),
        (0, 0x61),
        (7, 0x47),
    ] {
        put(reg, v)
    }
    for (i, b) in MAC.iter().enumerate() {
        put(1 + i as u16, *b)
    }
    put(0, 0x22);
    put(13, 0);
    put(12, 0);
    let mut packet = [0u8; 60];
    packet[..6].fill(255);
    packet[6..12].copy_from_slice(&MAC);
    packet[12..22].copy_from_slice(&[8, 6, 0, 1, 8, 0, 6, 4, 0, 1]);
    packet[22..28].copy_from_slice(&MAC);
    packet[28..32].copy_from_slice(&LOCAL);
    packet[38..42].copy_from_slice(&ROUTER);
    transfer(0x40, true, &mut packet);
    put(4, 0x40);
    put(5, 60);
    put(6, 0);
    put(0, 0x26);
    if !(0..100000).any(|_| get(7) & 1 != 0) {
        finish("no reply")
    }
    transfer(0x47, false, &mut packet);
    put(0, 0x21);
    let len = u16::from_le_bytes([packet[2], packet[3]]);
    let f = &packet[4..];
    if packet[0] & 1 != 1
        || packet[1] != 0x48
        || !matches!(len,64|68) // frame length plus the four-byte CRC
        || f[..6] != MAC
        || f[12..22] != [8, 6, 0, 1, 8, 0, 6, 4, 0, 2]
        || f[6..12] != f[22..28]
        || f[28..32] != ROUTER
        || f[32..38] != MAC
        || f[38..42] != LOCAL
    {
        finish("unexpected reply")
    }
    finish("LINK_OK")
}
