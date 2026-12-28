//! Playback only, fixed Intel AC'97 on the isolated QEMU test PCI bus.
//! The test connects output to a disposable WAV file. No capture descriptors.
use super::dma::Arena;
use core::sync::atomic::{fence, Ordering};
use x86_64::instructions::port::Port;
type Result<T> = core::result::Result<T, &'static str>;
fn pci(reg: u32) -> u32 {
    // SAFETY: fixed test PCI bus 0, slot 6, function 0, single CPU at startup.
    unsafe {
        Port::new(0xcf8).write(0x80003000u32 | reg);
        Port::new(0xcfc).read()
    }
}
struct Output {
    mix: u16,
    bm: u16,
    pages: Arena,
}
impl Output {
    fn open(pages: Arena) -> Result<Self> {
        if pci(0) != 0x24158086 || pci(8) >> 16 != 0x0401 {
            return Err("AC97 controller");
        }
        let mix = pci(16);
        let bm = pci(20);
        if !(0x1001..=0xff01).contains(&mix)
            || mix & 255 != 1
            || !(0x1001..=0xffc1).contains(&bm)
            || bm & 63 != 1
        {
            return Err("AC97 BAR");
        }
        let (mix, bm) = ((mix - 1) as u16, (bm - 1) as u16);
        let cmd = pci(4) as u16;
        // SAFETY: enable I/O and bus mastering only for the checked device.
        unsafe {
            Port::new(0xcfc).write(cmd | 5);
            Port::new(bm + 0x2c).write(2u32);
            if !(0..100000).any(|_| Port::<u32>::new(bm + 0x30).read() & 256 != 0) {
                return Err("AC97 codec");
            }
            Port::new(mix).write(0u16);
            Port::new(mix + 2).write(0u16);
            Port::new(mix + 0x18).write(0x0808u16);
        }
        Ok(Self { mix, bm, pages })
    }
    fn play(&mut self, pcm: &[[i16; 2]]) -> Result<()> {
        if pcm.is_empty() || pcm.len() > 4096 {
            return Err("PCM size");
        }
        let d = &self.pages.buf;
        for (i, [left, right]) in pcm.iter().copied().enumerate() {
            d.put(
                4096 + 4 * i,
                (left as u16 as u32) | ((right as u16 as u32) << 16),
            );
        }
        d.put(0, self.pages.phys + 4096);
        d.put(4, pcm.len() as u32 * 2);
        fence(Ordering::Release);
        let bm = self.bm;
        // SAFETY: only PCM-out registers. One descriptor with a bounded sample
        // count, no interrupts. DMA memory stays reserved even after timeout.
        unsafe {
            Port::new(bm + 0x1b).write(2u8);
            Port::new(bm + 0x10).write(self.pages.phys);
            Port::new(bm + 0x15).write(0u8);
            Port::new(bm + 0x16).write(0x1cu16);
            Port::new(bm + 0x1b).write(1u8);
            let done = (0..2_000_000).any(|_| Port::<u16>::new(bm + 0x16).read() & 4 != 0);
            Port::new(bm + 0x1b).write(0u8);
            Port::new(self.mix + 2).write(0x8000u16);
            if !done {
                return Err("AC97 timeout");
            }
        }
        fence(Ordering::Acquire);
        Ok(())
    }
}
pub fn check(pages: Arena) -> Result<()> {
    let mut out = Output::open(pages)?;
    let mut samples = [[0i16; 2]; 4096];
    for (i, frame) in samples[512..3584].iter_mut().enumerate() {
        let value = if i % 48 < 24 { 2048 } else { -2048 };
        *frame = [value, -value]
    }
    out.play(&samples)
}
