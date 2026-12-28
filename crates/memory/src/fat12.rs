//! A read-only short-name file reader for the two generated EFI partitions.
//! Relative sector numbers only. No directory descent, writes or allocation.
type Result<T> = core::result::Result<T, &'static str>;
type Sector = [u8; 512];

pub fn read_root(
    count: u32,
    name: &[u8; 11],
    mut read: impl FnMut(u32) -> Result<Sector>,
    mut consume: impl FnMut(&[u8]) -> Result<()>,
) -> Result<u32> {
    let table = match count {
        4096 => 6,
        8192 => 12,
        _ => return Err("FAT geometry"),
    };
    let b = read(0)?;
    if b[510..] != [85, 170]
        || b[11..19] != [0, 2, 2, 1, 0, 2, 0, 2]
        || b[19..21] != (count as u16).to_le_bytes()
        || b[21] != 248
        || b[22..24] != (table as u16).to_le_bytes()
        || &b[54..62] != b"FAT12   "
    {
        return Err("EFI sector");
    }
    let mut fat = [0; 12 * 512];
    for i in 0..table {
        let bytes = read(1 + i)?;
        if bytes != read(1 + i + table)? {
            return Err("FAT mirrors");
        }
        let start = i as usize * 512;
        fat[start..start + 512].copy_from_slice(&bytes);
    }
    if fat[..3] != [0xf8, 255, 255] {
        return Err("FAT signature");
    }
    let root = 1 + 2 * table;
    let data = root + 32;
    let mut found = None;
    'directory: for sector in root..data {
        for row in read(sector)?.as_chunks::<32>().0 {
            if row[0] == 0 {
                break 'directory;
            }
            if &row[..11] != name {
                continue;
            }
            if found.is_some() || row[11] != 0 || row[20..22] != [0, 0] {
                return Err("FAT entry");
            }
            found = Some((
                u16::from_le_bytes([row[26], row[27]]) as u32,
                u32::from_le_bytes(row[28..32].try_into().unwrap()),
            ));
        }
    }
    let (mut cluster, length) = found.ok_or("FAT missing file")?;
    let clusters = (count - data) / 2;
    if length == 0 || length > clusters * 1024 {
        return Err("FAT file size");
    }
    let mut remaining = length;
    let mut seen = [0u8; 512];
    while remaining > 0 {
        if !(2..clusters + 2).contains(&cluster) {
            return Err("FAT cluster");
        }
        let byte = &mut seen[(cluster / 8) as usize];
        let mask = 1 << (cluster % 8);
        if *byte & mask != 0 {
            return Err("FAT cycle");
        }
        *byte |= mask;
        let pos = (cluster * 3 / 2) as usize;
        let pair = u16::from_le_bytes([fat[pos], fat[pos + 1]]);
        let next = ((pair >> (4 * (cluster & 1))) & 4095) as u32;
        if (remaining <= 1024) != (next >= 0xff8) {
            return Err("FAT chain length");
        }
        let lba = data + (cluster - 2) * 2;
        for i in 0..2 {
            if remaining == 0 {
                break;
            }
            let take = remaining.min(512);
            consume(&read(lba + i)?[..take as usize])?;
            remaining -= take;
        }
        cluster = next;
    }
    Ok(length)
}

#[cfg(test)]
mod tests {
    use super::*;
    // Three fragments in deliberately non-monotonic order, with a partial tail.
    fn fixture(lba: u32) -> Result<Sector> {
        let mut b = [0; 512];
        match lba {
            0 => {
                b[510..].copy_from_slice(&[85, 170]);
                b[11..24].copy_from_slice(&[0, 2, 2, 1, 0, 2, 0, 2, 0, 16, 248, 6, 0]);
                b[54..62].copy_from_slice(b"FAT12   ");
            }
            1 | 7 => b[..8].copy_from_slice(&[248, 255, 255, 4, 240, 255, 3, 0]),
            13 => {
                b[..11].copy_from_slice(b"KERNEL~1   ");
                b[26] = 2;
                b[28..32].copy_from_slice(&2055u32.to_le_bytes());
            }
            45..=50 => b.fill(lba as u8),
            _ => (),
        }
        Ok(b)
    }

    #[test]
    fn streams_fragmented_file_with_exact_tail() {
        let mut i = 0;
        let n = read_root(4096, b"KERNEL~1   ", fixture, |chunk| {
            assert_eq!(chunk.len(), if i == 4 { 7 } else { 512 });
            assert!(chunk.iter().all(|&x| x == [45, 46, 49, 50, 47][i]));
            i += 1;
            Ok(())
        });
        assert_eq!((i, n), (5, Ok(2055)));
    }

    #[test]
    fn rejects_bad_geometry_chains_and_duplicates() {
        for case in 0..9 {
            let read = |lba| {
                let mut b = fixture(lba)?;
                match (case, lba) {
                    (0, 0) => b[13] = 128,
                    (1, 7) => b[3] = 0,
                    (2, 1 | 7) => b[3] = 2,
                    (3, 1 | 7) => b[3..5].copy_from_slice(&[255, 255]),
                    (4, 13) => b.copy_within(0..32, 32),
                    (5, 13) => b[27] = 255,
                    (6, 13) => b[31] = 255,
                    (7, 1 | 7) => b[5] = 0,
                    (8, 13) => b[11] = 16,
                    _ => (),
                }
                assert!(lba < 4096);
                Ok(b)
            };
            assert!(
                read_root(4096, b"KERNEL~1   ", read, |_| Ok(())).is_err(),
                "{case}"
            );
        }
    }
}
