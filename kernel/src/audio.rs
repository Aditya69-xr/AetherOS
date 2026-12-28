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
            Port::new(mix + 0x18).write(0u16);
        }
        Ok(Self { mix, bm, pages })
    }

    /// Four reusable 20 ms PCM blocks feed the controller's 32-entry ring.
    /// Only replace a block after the device advances past its descriptor.
    fn queue(&self, sequence: usize, pcm: &[[i16; 2]; FRAMES]) {
        let d = &self.pages.buf;
        let base = 4096 + (sequence % DEPTH) * 4096;
        for (i, [l, r]) in pcm.iter().copied().enumerate() {
            d.put(
                base + 4 * i,
                u32::from(l as u16) | (u32::from(r as u16) << 16),
            );
        }
        let entry = (sequence % 32) * 8;
        d.put(entry, self.pages.phys + base as u32);
        d.put(entry + 4, (2 * FRAMES) as u32);
        fence(Ordering::Release);
    }

    fn play(
        &mut self,
        blocks: usize,
        mut fill: impl FnMut(usize, &mut [[i16; 2]; FRAMES]),
    ) -> Result<()> {
        if !(DEPTH..=BLOCKS + 2).contains(&blocks) {
            return Err("PCM block count");
        }
        let mut pcm = [[0i16; 2]; FRAMES];
        let bm = self.bm;
        // SAFETY: checked playback registers only. Descriptor and sample
        // memory remains reserved even if a timeout stops the test early.
        unsafe {
            Port::new(bm + 0x1b).write(2u8);
            if !(0..100_000).any(|_| Port::<u8>::new(bm + 0x1b).read() & 2 == 0) {
                return Err("AC97 reset");
            }
            for seq in 0..DEPTH {
                fill(seq, &mut pcm);
                self.queue(seq, &pcm);
            }
            Port::new(bm + 0x10).write(self.pages.phys);
            Port::new(bm + 0x15).write((DEPTH - 1) as u8);
            Port::new(bm + 0x16).write(0x1cu16);
            Port::new(bm + 0x1b).write(1u8);
        }
        let result = (|| {
            let mut produced = DEPTH;
            let mut current = 0;
            let mut idle = 0;
            loop {
                // SAFETY: one exclusive PCM-out channel. CIV is the index
                // currently owned by hardware, modulo 32.
                let (status, civ) = unsafe {
                    (
                        Port::<u16>::new(bm + 0x16).read(),
                        Port::<u8>::new(bm + 0x14).read() as usize,
                    )
                };
                if status & 16 != 0 || civ >= 32 {
                    return Err("AC97 FIFO");
                }
                if status & 4 != 0 {
                    return if produced == blocks && civ == (blocks - 1) % 32 {
                        Ok(())
                    } else {
                        Err("AC97 underrun")
                    };
                }
                let advance = (civ + 32 - current % 32) % 32;
                if advance == 0 {
                    idle += 1;
                    if idle > 2_000_000 {
                        return Err("AC97 timeout");
                    }
                    core::hint::spin_loop();
                    continue;
                }
                if current + advance >= produced {
                    return Err("AC97 cursor");
                }
                idle = 0;
                current += advance;
                fence(Ordering::Acquire);
                while produced < blocks && produced - current < DEPTH {
                    fill(produced, &mut pcm);
                    self.queue(produced, &pcm);
                    // SAFETY: publish only after all descriptor stores.
                    unsafe { Port::new(bm + 0x15).write((produced % 32) as u8) };
                    produced += 1;
                }
            }
        })();
        // SAFETY: always stop playback and mute before returning.
        unsafe {
            Port::new(bm + 0x1b).write(0u8);
            Port::new(self.mix + 2).write(0x8000u16);
        }
        result
    }
}
const DEPTH: usize = 4;
const FRAMES: usize = 960;
const BLOCKS: usize = 400;
pub fn check(pages: Arena) -> Result<()> {
    let mut out = Output::open(pages)?;
    // Sequence-coded diagnostic waveform, equal duration to the VP8 demo.
    // Drain the host sink with two extra silent blocks before muting.
    out.play(BLOCKS + 2, |seq, pcm| {
        if seq >= BLOCKS {
            pcm.fill([0; 2]);
            return;
        }
        for (i, frame) in pcm.iter_mut().enumerate() {
            let level = 2048 + seq as i16;
            let value = if i % 48 < 24 { level } else { -level };
            *frame = [value, -value];
        }
    })
}
