//! QEMU standard VGA. The BIOS loader caps its initial VBE mode at 720p.
//! Only switch modes on an explicit opt-in from the Aether VM launcher.
use super::memory::Memory;
use bootloader_api::info::{FrameBuffer, PixelFormat};
use x86_64::instructions::port::Port;

fn select(key: u16) {
    // SAFETY: QEMU pc fw_cfg selector. Only read keys are accepted.
    unsafe { Port::<u16>::new(0x510).write(key) }
}
fn read<const N: usize>() -> [u8; N] {
    // SAFETY: read-only fw_cfg data. Access occurs before enabling interrupts.
    core::array::from_fn(|_| unsafe { Port::<u8>::new(0x511).read() })
}
static READER: core::sync::atomic::AtomicU8 = core::sync::atomic::AtomicU8::new(0);
pub fn resolver() -> Option<&'static str> {
    match READER.load(core::sync::atomic::Ordering::Relaxed) {
        b'R' => Some("Cloudflare"),
        b'G' => Some("Google"),
        _ => None,
    }
}
fn mode() -> Option<(usize, usize)> {
    select(0);
    if &read::<4>() != b"QEMU" {
        return None;
    }
    select(0x19);
    for _ in 0..u32::from_be_bytes(read()).min(256) {
        let len = u32::from_be_bytes(read());
        let key = u16::from_be_bytes(read());
        let _ = read::<2>();
        let name = read::<56>();
        if name.starts_with(b"opt/aether/display\0") && key < 0x4000 && (1..=8).contains(&len) {
            select(key);
            return match read::<1>()[0] {
                flag @ (b'R' | b'G') => {
                    READER.store(flag, core::sync::atomic::Ordering::Relaxed);
                    Some((1600, 900))
                }
                b'9' => Some((1600, 900)),
                b'1' => Some((1920, 1080)),
                _ => None,
            };
        }
    }
    None
}
fn reg(index: u16) -> u16 {
    // SAFETY: exclusive QEMU Bochs DISPI index and data ports at boot.
    unsafe {
        Port::<u16>::new(0x1ce).write(index);
        Port::<u16>::new(0x1cf).read()
    }
}
fn set(index: u16, val: u16) {
    // SAFETY: writes only the validated standard VGA display registers.
    unsafe {
        Port::<u16>::new(0x1ce).write(index);
        Port::<u16>::new(0x1cf).write(val)
    }
}

/// The loader supplies the only framebuffer handle. Replace it only after
/// validating the aperture and getting the requested geometry back from VGA.
pub fn configure(
    fb: &mut FrameBuffer,
    memory: &mut Memory,
    offset: u64,
) -> Result<(), &'static str> {
    let Some((w, h)) = mode() else { return Ok(()) };
    let mut m = fb.info();
    let bytes = w * h * 4;
    if !(0xb0c0..=0xb0c5).contains(&reg(0))
        || reg(10) as usize * 65536 < bytes
        || reg(1) as usize != m.width
        || reg(2) as usize != m.height
        || reg(3) as usize != m.bytes_per_pixel * 8
        || !matches!(m.bytes_per_pixel, 3 | 4)
    {
        return Ok(());
    }
    let old = fb.buffer_mut().as_mut_ptr();
    // SAFETY: the loader mapping begins at the QEMU VRAM base. The advertised
    // aperture contains the entire new buffer and will stay mapped until halt.
    let addr = unsafe { memory.map_video(offset, old, bytes) }?;
    set(4, 0);
    set(1, w as u16);
    set(2, h as u16);
    set(3, 32);
    set(4, 0x41);
    if reg(1) as usize != w
        || reg(2) as usize != h
        || reg(3) != 32
        || reg(6) as usize != w
        || reg(4) & 1 == 0
    {
        return Err("VGA mode rejected");
    }
    m.width = w;
    m.height = h;
    m.stride = w;
    m.bytes_per_pixel = 4;
    m.byte_len = bytes;
    m.pixel_format = PixelFormat::Bgr;
    // SAFETY: all pages cover validated VRAM. No reference into the old
    // framebuffer is live and no code retains or reuses the loader mapping.
    *fb = unsafe { FrameBuffer::new(addr, m) };
    Ok(())
}
