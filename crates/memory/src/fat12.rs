//! Read-only short-name traversal for the generated EFI partitions.
//! A boot pass consumes disjoint chains once, including directory clusters.
type Result<T> = core::result::Result<T, &'static str>;
type Sector = [u8; 512];

pub struct BootVolume<F> {
    read: F,
    root: u32,
    clusters: u32,
    fat: [u8; 12 * 512],
    seen: [u8; 512],
}

impl<F: FnMut(u32) -> Result<Sector>> BootVolume<F> {
    pub fn open(count: u32, mut read: F) -> Result<Self> {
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
        Ok(Self {
            read,
            root,
            clusters: (count - root - 32) / 2,
            fat,
            seen: [0; 512],
        })
    }

    // Return the two-sector cluster offset and its checked successor. A bit
    // remains set for the whole boot pass, detecting cross-linked boot files.
    fn take_cluster(&mut self, cluster: u32) -> Result<(u32, u32)> {
        if !(2..self.clusters + 2).contains(&cluster) {
            return Err("FAT cluster");
        }
        let byte = &mut self.seen[(cluster / 8) as usize];
        let mask = 1 << (cluster % 8);
        if *byte & mask != 0 {
            return Err("FAT reused cluster");
        }
        *byte |= mask;
        let pos = (cluster * 3 / 2) as usize;
        let pair = u16::from_le_bytes([self.fat[pos], self.fat[pos + 1]]);
        let next = ((pair >> (4 * (cluster & 1))) & 4095) as u32;
        if next < 0xff8 && !(2..self.clusters + 2).contains(&next) {
            return Err("FAT successor");
        }
        Ok((self.root + 32 + (cluster - 2) * 2, next))
    }

    fn find(
        &mut self,
        mut directory: Option<u32>,
        name: &[u8; 11],
        folder: bool,
    ) -> Result<(u32, u32)> {
        if matches!(name[0], 0 | 0xe5 | b'.' | b' ') {
            return Err("FAT component");
        }
        let mut found = None;
        let mut end = false;
        loop {
            let (lba, sectors) = if let Some(id) = directory {
                let (start, next) = self.take_cluster(id)?;
                directory = (next < 0xff8).then_some(next);
                (start, 2)
            } else {
                (self.root, 32)
            };
            for sector in lba..lba + sectors {
                if end {
                    break;
                }
                for row in (self.read)(sector)?.as_chunks::<32>().0 {
                    if row[0] == 0 {
                        end = true;
                        break;
                    }
                    if &row[..11] != name {
                        continue;
                    }
                    let length = u32::from_le_bytes(row[28..32].try_into().unwrap());
                    if found.is_some()
                        || row[11] != if folder { 16 } else { 0 }
                        || row[20..22] != [0, 0]
                        || (length == 0) != folder
                    {
                        return Err("FAT entry");
                    }
                    found = Some((u16::from_le_bytes([row[26], row[27]]) as u32, length));
                }
            }
            // Even past a directory terminator, claim all linked clusters.
            if directory.is_none() {
                break;
            }
        }
        found.ok_or("FAT missing entry")
    }

    pub fn stream(
        &mut self,
        path: &[&[u8; 11]],
        mut consume: impl FnMut(&[u8]) -> Result<()>,
    ) -> Result<u32> {
        if !(1..=8).contains(&path.len()) {
            return Err("FAT depth");
        }
        let (name, parents) = path.split_last().ok_or("FAT path")?;
        let mut folder = None;
        for parent in parents {
            folder = Some(self.find(folder, parent, true)?.0);
        }
        let (mut cluster, length) = self.find(folder, name, false)?;
        if length > self.clusters * 1024 {
            return Err("FAT file size");
        }
        let mut remaining = length;
        while remaining > 0 {
            let (lba, next) = self.take_cluster(cluster)?;
            if (remaining <= 1024) != (next >= 0xff8) {
                return Err("FAT chain length");
            }
            for i in 0..2 {
                if remaining == 0 {
                    break;
                }
                let take = remaining.min(512);
                consume(&(self.read)(lba + i)?[..take as usize])?;
                remaining -= take;
            }
            cluster = next;
        }
        Ok(length)
    }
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
        let n = BootVolume::open(4096, fixture)
            .unwrap()
            .stream(&[b"KERNEL~1   "], |chunk| {
                assert_eq!(chunk.len(), if i == 4 { 7 } else { 512 });
                assert!(chunk.iter().all(|&x| x == [45, 46, 49, 50, 47][i]));
                i += 1;
                Ok(())
            });
        assert_eq!((i, n), (5, Ok(2055)));
    }

    #[test]
    fn nested_path_checks_directory_chains_and_shared_clusters() {
        let path: &[&[u8; 11]] = &[b"EFI        ", b"BOOT       ", b"BOOTX64 EFI"];
        for case in 0..6 {
            let read = |lba| {
                let mut b = fixture(lba)?;
                match lba {
                    1 | 7 => {
                        // EFI directory 5 -> 6, BOOT directory 7, file 8.
                        b[7..14].copy_from_slice(&[0x60, 0, 255, 255, 255, 255, 15]);
                        if case == 1 {
                            b[9] = 5;
                            b[10] = 0xf0;
                        }
                    }
                    13 => {
                        b[32..43].copy_from_slice(path[0]);
                        b[43] = 16;
                        b[58] = 5;
                        if case == 2 {
                            b[43] = 0;
                        }
                    }
                    51 | 52 => b.fill(0xe5),
                    53 => {
                        b[..11].copy_from_slice(path[1]);
                        b[11] = 16;
                        b[26] = 7;
                        if case == 3 {
                            b[26] = 6;
                        }
                    }
                    55 => {
                        b[..11].copy_from_slice(path[2]);
                        b[26] = if case == 4 { 2 } else { 8 };
                        b[28] = 4;
                        if case == 5 {
                            b.copy_within(0..32, 32);
                        }
                    }
                    57 => b[..4].copy_from_slice(b"test"),
                    _ => (),
                }
                Ok(b)
            };
            let mut v = BootVolume::open(4096, read).unwrap();
            v.stream(&[b"KERNEL~1   "], |_| Ok(())).unwrap();
            let res = v.stream(path, |b| {
                assert_eq!(b, b"test");
                Ok(())
            });
            assert_eq!(res.is_ok(), case == 0, "{case}");
            assert!(v.stream(&[b"..         "], |_| Ok(())).is_err());
            assert!(v.stream(&[], |_| Ok(())).is_err());
        }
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
                BootVolume::open(4096, read)
                    .and_then(|mut v| v.stream(&[b"KERNEL~1   "], |_| Ok(())))
                    .is_err(),
                "{case}"
            );
        }
    }
}
