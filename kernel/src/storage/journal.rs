//! Offline QEMU fixture only. No user-supplied paths, offsets or data.
use super::{Arena, Op, Result, Serial, DATA};
use core::fmt::Write;
use notebook::{Drive, Notebook, Sector, LAST_LBA, VOLUME};

const BASE: u32 = 6144;
const SIGNATURE: &[u8] = b"AETHER-DISPOSABLE-JOURNAL-V1";
const ALPHA: &str = "Aether test alpha";
const BETA: &str = "Aether test beta";

pub(super) fn valid_tail(t: &[u8]) -> bool {
    t[..16] == *b"AETHER-LAB-TYPE1"
        && t[16..32] == *b"AETHER-LAB-UUID1"
        && t[32..40] == u64::from(BASE).to_le_bytes()
        && t[40..48] == 8191u64.to_le_bytes()
        && t[48..].iter().all(|&x| x == 0)
}

struct Disk<'a, F> {
    arena: &'a Arena,
    command: F,
    enabled: bool,
    interrupt: bool,
}

impl<F: FnMut(Op, u32) -> Result<()>> Drive for Disk<'_, F> {
    fn read(&mut self, lba: u32, out: &mut Sector) -> Result<()> {
        if lba > LAST_LBA {
            return Err("journal read bounds");
        }
        (self.command)(Op::Read, BASE + lba)?;
        for (i, part) in out.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            *part = self.arena.buf.get(DATA + i * 4).to_le_bytes();
        }
        Ok(())
    }
    fn write(&mut self, lba: u32, data: &Sector) -> Result<()> {
        if !self.enabled || !(1..=LAST_LBA).contains(&lba) {
            return Err("journal write bounds");
        }
        for (i, part) in data.as_chunks::<4>().0.iter().enumerate() {
            self.arena.buf.put(DATA + i * 4, u32::from_le_bytes(*part));
        }
        (self.command)(Op::Write, BASE + lba)
    }
    fn flush(&mut self) -> Result<()> {
        if !self.enabled {
            return Err("journal readonly");
        }
        (self.command)(Op::Flush, 0)?;
        if self.interrupt {
            // Host kills the VM after payload flush and before header commit.
            let _ = writeln!(Serial, "JOURNAL_CUT_READY");
            crate::halt()
        }
        Ok(())
    }
}

pub(super) fn run(a: &Arena, command: impl FnMut(Op, u32) -> Result<()>) -> Result<()> {
    let mut disk = Disk {
        arena: a,
        command,
        enabled: false,
        interrupt: false,
    };
    let mut marker = [0; 512];
    disk.read(0, &mut marker)?;
    let stage = marker[64];
    let mut trusted = [0; 512];
    trusted[..VOLUME.len()].copy_from_slice(VOLUME);
    trusted[32..32 + SIGNATURE.len()].copy_from_slice(SIGNATURE);
    trusted[64] = stage;
    if marker != trusted || !(1..=5).contains(&stage) {
        return Err("journal marker");
    }
    disk.enabled = matches!(stage, 1..=3);
    disk.interrupt = stage == 2;
    let (mut book, notes) = Notebook::mount(disk)?;
    let expected = match stage {
        1 => None,
        4 => Some(BETA),
        _ => Some(ALPHA),
    };
    if notes[0].as_deref() != expected || notes[1..].iter().any(Option::is_some) {
        return Err("journal recovery");
    }
    match stage {
        1 => book.save(0, ALPHA)?,
        2 | 3 => book.save(0, BETA)?,
        _ => (),
    }
    let _ = writeln!(Serial, "JOURNAL_OK {stage}");
    Ok(())
}
