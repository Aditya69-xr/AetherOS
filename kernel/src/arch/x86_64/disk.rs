//! QEMU primary IDE slave only. No general block device API or probing of other drives.
use notebook::{Drive, Result, Sector, DISK_SIZE, SERIAL};
use x86_64::instructions::port::Port;

pub struct NotesDisk(());
fn read8(p: u16) -> u8 {
    // SAFETY: only the primary IDE registers in this driver, foreground task only.
    unsafe { Port::<u8>::new(p).read() }
}
fn write8(p: u16, b: u8) {
    // SAFETY: IRQ14 is masked. No competing IDE driver or other CPU exists.
    unsafe { Port::<u8>::new(p).write(b) }
}
fn delay() {
    for _ in 0..4 {
        read8(0x3f6);
    }
}
fn wait(data: bool) -> Result<()> {
    // Host flush latency can exceed a fixed number of emulated port reads.
    // Poll briefly for the usual fast path, then yield until an IRQ (100 Hz
    // timer or input). Bound the wait even when timer interrupts are masked.
    let start = super::devices::ticks();
    for poll in 0..200_000 {
        if poll > 0 && poll % 512 == 0 && x86_64::instructions::interrupts::are_enabled() {
            if super::devices::ticks().wrapping_sub(start) >= 200 {
                break;
            }
            x86_64::instructions::hlt();
        }
        let s = read8(0x1f7);
        if s == 0 || s == 255 {
            return Err("no notes device");
        }
        if s & 0x80 != 0 {
            continue;
        }
        if s & 0x21 != 0 {
            return Err("IDE device error");
        }
        if (s & 8 != 0) == data {
            return Ok(());
        }
    }
    Err("IDE timeout")
}
fn read_data(out: &mut Sector) -> Result<()> {
    wait(true)?;
    for chunk in out.as_chunks_mut::<2>().0 {
        // SAFETY: DRQ is asserted and exactly 256 words are read from the data port.
        *chunk = unsafe { Port::<u16>::new(0x1f0).read() }.to_le_bytes();
    }
    delay();
    wait(false)
}
impl NotesDisk {
    pub fn identify() -> Result<Self> {
        write8(0x1f6, 0xf0);
        delay();
        for p in 0x1f2..=0x1f5 {
            write8(p, 0)
        }
        write8(0x1f7, 0xec);
        delay();
        let mut b = [0; 512];
        read_data(&mut b)?;
        let serial = &mut b[20..40];
        for word in serial.as_chunks_mut::<2>().0 {
            word.swap(0, 1)
        }
        if core::str::from_utf8(serial).map_err(|_| "serial")?.trim() != SERIAL
            || u32::from_le_bytes(b[120..124].try_into().unwrap()) as u64 != DISK_SIZE / 512
        {
            return Err("unexpected disk");
        }
        Ok(Self(()))
    }
    fn issue(&self, lba: u32, cmd: u8) -> Result<()> {
        if lba > notebook::LAST_LBA || (cmd == 0x30 && lba == 0) {
            return Err("outside note slots");
        }
        write8(0x1f6, 0xf0);
        delay();
        wait(false)?;
        write8(0x1f2, 1);
        write8(0x1f3, lba as u8);
        write8(0x1f4, 0);
        write8(0x1f5, 0);
        write8(0x1f7, cmd);
        delay();
        Ok(())
    }
}
impl Drive for NotesDisk {
    fn read(&mut self, lba: u32, out: &mut Sector) -> Result<()> {
        self.issue(lba, 0x20)?;
        read_data(out)
    }
    fn write(&mut self, lba: u32, data: &Sector) -> Result<()> {
        self.issue(lba, 0x30)?;
        wait(true)?;
        for &bytes in data.as_chunks::<2>().0 {
            // SAFETY: validated notes volume, writable slot, DRQ set, one 512-byte sector.
            unsafe { Port::<u16>::new(0x1f0).write(u16::from_le_bytes(bytes)) }
        }
        delay();
        wait(false)
    }
    fn flush(&mut self) -> Result<()> {
        wait(false)?;
        write8(0x1f7, 0xe7);
        delay();
        wait(false)
    }
}
