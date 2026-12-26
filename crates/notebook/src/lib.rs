#![no_std]
#![forbid(unsafe_code)]
extern crate alloc;
use alloc::string::String;

pub const VOLUME: &[u8] = b"AETHER-NOTES-V1";
pub const SERIAL: &str = "AETHERNOTES01";
pub const DISK_SIZE: u64 = 1024 * 1024;
pub const RECORDS: usize = 5;
pub const LAST_LBA: u32 = 34 * RECORDS as u32;
pub const LIMIT: usize = 8192;
pub type Sector = [u8; 512];
pub type Result<T> = core::result::Result<T, &'static str>;
pub trait Drive {
    fn read(&mut self, lba: u32, out: &mut Sector) -> Result<()>;
    fn write(&mut self, lba: u32, data: &Sector) -> Result<()>;
    fn flush(&mut self) -> Result<()>;
}

// Each note has two slots. The first sector is the commit record, followed
// by 16 sectors of data. The current slot is never written during a save.
fn sector(id: usize, slot: u32) -> u32 {
    1 + (id as u32 * 2 + slot) * 17
}
fn checksum(bytes: &[u8]) -> u32 {
    let mut crc = !0_u32;
    for &b in bytes {
        crc ^= b as u32;
        for _ in 0..8 {
            crc = (crc >> 1) ^ (0xedb88320 & 0u32.wrapping_sub(crc & 1));
        }
    }
    !crc
}
pub fn valid(text: &str) -> bool {
    text.len() <= LIMIT && text.bytes().all(|b| b == b'\n' || (32..=126).contains(&b))
}

pub struct Notebook<D> {
    disk: D,
    versions: [u64; RECORDS],
}
impl<D: Drive> Notebook<D> {
    pub fn mount(mut disk: D) -> Result<(Self, [Option<String>; RECORDS])> {
        let mut buf = [0; 512];
        disk.read(0, &mut buf)?;
        if !buf.starts_with(VOLUME) {
            return Err("unrecognised volume");
        }
        let mut journal = Self {
            disk,
            versions: [0; RECORDS],
        };
        let mut notes = core::array::from_fn(|_| None);
        for (id, note) in notes.iter_mut().enumerate() {
            let mut invalid = false;
            for slot in 0..2 {
                let addr = sector(id, slot);
                journal.disk.read(addr, &mut buf)?;
                if buf == [0; 512] {
                    continue;
                }
                if let Some((n, text)) = journal.decode(id, addr, &buf)? {
                    if n > journal.versions[id] {
                        journal.versions[id] = n;
                        *note = Some(text)
                    }
                } else {
                    invalid = true
                }
            }
            if id != 3 && invalid && note.is_none() {
                return Err("no valid note generation");
            }
        }
        Ok((journal, notes))
    }
    fn decode(&mut self, id: usize, addr: u32, h: &Sector) -> Result<Option<(u64, String)>> {
        let n = u64::from_le_bytes(h[8..16].try_into().unwrap());
        let len = u32::from_le_bytes(h[16..20].try_into().unwrap()) as usize;
        if &h[..7] != b"AETHNT1"
            || h[7] != id as u8
            || len > LIMIT
            || n == 0
            || sector(id, (n % 2) as u32) != addr
            || checksum(&h[..24]).to_le_bytes() != h[24..28]
        {
            return Ok(None);
        }
        let mut bytes = [0; LIMIT];
        for (j, b) in bytes
            .as_chunks_mut::<512>()
            .0
            .iter_mut()
            .take(len.div_ceil(512))
            .enumerate()
        {
            self.disk.read(addr + 1 + j as u32, b)?;
        }
        if checksum(&bytes[..len]).to_le_bytes() != h[20..24] {
            return Ok(None);
        }
        let Ok(s) = core::str::from_utf8(&bytes[..len]) else {
            return Ok(None);
        };
        Ok(valid(s).then(|| (n, String::from(s))))
    }
    pub fn save(&mut self, id: usize, text: &str) -> Result<()> {
        if id >= RECORDS || !valid(text) {
            return Err("invalid note");
        }
        let n = self.versions[id]
            .checked_add(1)
            .ok_or("generation overflow")?;
        let addr = sector(id, (n % 2) as u32);
        for (j, chunk) in text.as_bytes().chunks(512).enumerate() {
            let mut b = [0; 512];
            b[..chunk.len()].copy_from_slice(chunk);
            self.disk.write(addr + 1 + j as u32, &b)?;
        }
        self.disk.flush()?;
        let mut h = [0; 512];
        h[..7].copy_from_slice(b"AETHNT1");
        h[7] = id as u8;
        h[8..16].copy_from_slice(&n.to_le_bytes());
        h[16..20].copy_from_slice(&(text.len() as u32).to_le_bytes());
        h[20..24].copy_from_slice(&checksum(text.as_bytes()).to_le_bytes());
        let crc = checksum(&h[..24]);
        h[24..28].copy_from_slice(&crc.to_le_bytes());
        self.disk.write(addr, &h)?;
        self.disk.flush()?;
        let mut readback = [0; 512];
        self.disk.read(addr, &mut readback)?;
        if self
            .decode(id, addr, &readback)?
            .as_ref()
            .is_none_or(|(v, s)| *v != n || s != text)
        {
            return Err("note readback failed");
        }
        self.versions[id] = n;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::{vec, vec::Vec};
    #[derive(Clone)]
    struct Mock {
        data: Vec<Sector>,
        writes: usize,
    }
    impl Mock {
        fn new() -> Self {
            let mut data = vec![[0; 512]; LAST_LBA as usize + 1];
            data[0][..VOLUME.len()].copy_from_slice(VOLUME);
            Self { data, writes: 200 }
        }
    }
    impl Drive for Mock {
        fn read(&mut self, l: u32, out: &mut Sector) -> Result<()> {
            *out = self.data[l as usize];
            Ok(())
        }
        fn write(&mut self, l: u32, b: &Sector) -> Result<()> {
            if self.writes == 0 {
                return Err("simulated power loss");
            }
            self.writes -= 1;
            self.data[l as usize] = *b;
            Ok(())
        }
        fn flush(&mut self) -> Result<()> {
            Ok(())
        }
    }
    #[test]
    fn mutate_record_fields_and_all_payload_octets() {
        let (mut book, _) = Notebook::mount(Mock::new()).unwrap();
        book.save(0, "fallback").unwrap();
        book.save(0, "x").unwrap();
        let pos = sector(0, 0) as usize;
        for bit in 0..28 * 8 {
            let mut disk = book.disk.clone();
            disk.data[pos][bit / 8] ^= 1 << (bit % 8);
            assert_eq!(
                Notebook::mount(disk).unwrap().1[0].as_deref(),
                Some("fallback")
            );
        }
        // Generate internally consistent checksums so malformed bytes reach
        // the actual UTF-8 and text policy checks.
        for byte in 0..=255u8 {
            let mut disk = book.disk.clone();
            disk.data[pos + 1][0] = byte;
            let h = &mut disk.data[pos];
            h[20..24].copy_from_slice(&checksum(&[byte]).to_le_bytes());
            let crc = checksum(&h[..24]);
            h[24..28].copy_from_slice(&crc.to_le_bytes());
            let notes = Notebook::mount(disk).unwrap().1;
            let expected = if byte == 10 || (32..=126).contains(&byte) {
                String::from(byte as char)
            } else {
                String::from("fallback")
            };
            assert_eq!(notes[0].as_ref(), Some(&expected));
        }
        for len in [8193, 65535, u32::MAX] {
            let mut disk = book.disk.clone();
            let h = &mut disk.data[pos];
            h[16..20].copy_from_slice(&len.to_le_bytes());
            let crc = checksum(&h[..24]);
            h[24..28].copy_from_slice(&crc.to_le_bytes());
            assert_eq!(
                Notebook::mount(disk).unwrap().1[0].as_deref(),
                Some("fallback")
            );
        }
    }
    #[test]
    fn home_journal_recovers_without_touching_older_notes() {
        let (mut j, _) = Notebook::mount(Mock::new()).unwrap();
        j.save(0, "original").unwrap();
        j.save(4, "initial").unwrap();
        for cut in 0..=16 {
            let (mut trial, _) = Notebook::mount(j.disk.clone()).unwrap();
            trial.disk.writes = cut;
            assert!(trial.save(4, &"a".repeat(LIMIT)).is_err());
            let (_, mounted) = Notebook::mount(trial.disk).unwrap();
            assert_eq!(mounted[0].as_deref(), Some("original"));
            assert_eq!(mounted[4].as_deref(), Some("initial"));
        }
    }
    #[test]
    fn interrupted_multisector_writes_preserve_last_good_note() {
        let (mut j, _) = Notebook::mount(Mock::new()).unwrap();
        j.save(0, "first").unwrap();
        j.save(0, "second").unwrap();
        let full = "a".repeat(8192);
        for cut in 0..=16 {
            let (mut trial, _) = Notebook::mount(j.disk.clone()).unwrap();
            trial.disk.writes = cut;
            assert!(trial.save(0, &full).is_err());
            assert_eq!(
                Notebook::mount(trial.disk).unwrap().1[0].as_deref(),
                Some("second")
            );
        }
    }
    #[test]
    fn restarts_and_corrupt_latest_slot() {
        let (mut j, _) = Notebook::mount(Mock::new()).unwrap();
        j.save(0, "old").unwrap();
        j.save(0, "new").unwrap();
        j.save(1, "build\nnext").unwrap();
        j.save(2, &"x".repeat(LIMIT)).unwrap();
        let (mut j, notes) = Notebook::mount(j.disk).unwrap();
        assert_eq!(notes[0].as_deref(), Some("new"));
        assert_eq!(notes[2].as_ref().unwrap().len(), LIMIT);
        j.disk.data[2][0] ^= 1;
        let (mut j, notes) = Notebook::mount(j.disk).unwrap();
        assert_eq!(notes[0].as_deref(), Some("old"));
        assert_eq!(notes[1].as_deref(), Some("build\nnext"));
        j.save(0, "").unwrap();
        assert_eq!(Notebook::mount(j.disk).unwrap().1[0].as_deref(), Some(""));
    }
    #[test]
    fn rejects_wrong_volume_and_invalid_payloads() {
        let (mut j, _) = Notebook::mount(Mock::new()).unwrap();
        assert!(j.save(RECORDS, "x").is_err());
        assert!(j.save(0, "\0").is_err());
        assert!(j.save(1, &"x".repeat(LIMIT + 1)).is_err());
        j.disk.data[0] = [0; 512];
        assert!(Notebook::mount(j.disk).is_err());
    }
}
