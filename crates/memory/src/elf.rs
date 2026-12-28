//! Deliberately narrow ELF64 profile for built-in user programs.
//! No relocations, dynamic linking, writable code or section processing.
pub const ENTRY: u64 = 0x2000_0000_0000;
pub fn text(image: &[u8]) -> Option<&[u8]> {
    segment(image, 4096, 1)
}
/// A separate size class for the built-in, statically linked web parser.
pub fn parser_text(image: &[u8]) -> Option<&[u8]> {
    segment(image, 128 * 1024, 1)
}
/// A service worker has a second, writable and non-executable segment.
pub fn tls_segments(image: &[u8]) -> Option<(&[u8], &[u8], usize)> {
    let code = segment(image, 4 * 1024 * 1024, 2)?;
    let header = image.get(..176)?;
    let word = |i: usize| u64::from_le_bytes(header[i..i + 8].try_into().unwrap());
    let offset = 4096 + code.len().next_multiple_of(4096);
    let size = usize::try_from(word(160)).ok()?;
    if word(120) != 0x00000006_00000001
        || word(128) != offset as u64
        || word(136) != ENTRY + 0x400000
        || word(144) != word(136)
        || word(152) > word(160)
        || !(1..=2 * 1024 * 1024).contains(&size)
        || word(168) != 4096
    {
        return None;
    }
    Some((code, image.get(offset..offset + word(152) as usize)?, size))
}
fn segment(image: &[u8], limit: usize, count: u8) -> Option<&[u8]> {
    let header = image.get(..120)?;
    let word = |i: usize| u64::from_le_bytes(header[i..i + 8].try_into().unwrap());
    let bytes = usize::try_from(word(96)).ok()?;
    if &header[..16] != b"\x7fELF\x02\x01\x01\0\0\0\0\0\0\0\0\0"
        || word(16) != 0x00000001_003e0002
        || word(24) != ENTRY
        || word(32) != 64
        || word(48) != 0x00380040_00000000
        || header[56..58] != [count, 0]
        || word(64) != 0x00000005_00000001
        || word(72) != 4096
        || word(80) != ENTRY
        || word(88) != ENTRY
        || word(104) != word(96)
        || !(1..=limit).contains(&bytes)
        || word(112) != 4096
    {
        return None;
    }
    image.get(4096..4096 + bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn strict_header_and_bounded_segment() {
        let mut bytes = [0u8; 4097];
        bytes[..7].copy_from_slice(b"\x7fELF\x02\x01\x01");
        for (pos, val) in [
            (16, 0x00000001_003e0002),
            (24, ENTRY),
            (32, 64),
            (48, 0x00380040_00000000),
            (56, 1),
            (64, 0x00000005_00000001),
            (72, 4096),
            (80, ENTRY),
            (88, ENTRY),
            (96, 1),
            (104, 1),
            (112, 4096),
        ] {
            bytes[pos..pos + 8].copy_from_slice(&val.to_le_bytes())
        }
        bytes[4096] = 0xcc;
        assert_eq!(text(&bytes), Some(&[0xcc][..]));
        for i in 0..bytes.len() {
            assert!(text(&bytes[..i]).is_none())
        }
        for i in (0..40).chain(48..58).chain(64..120) {
            for bit in 0..8 {
                bytes[i] ^= 1 << bit;
                assert!(text(&bytes).is_none());
                bytes[i] ^= 1 << bit;
            }
        }
        let mut parser = [0u8; 4096 + 131073];
        parser[..bytes.len()].copy_from_slice(&bytes);
        for size in [4097u64, 131072, 131073] {
            parser[96..104].copy_from_slice(&size.to_le_bytes());
            parser[104..112].copy_from_slice(&size.to_le_bytes());
            assert!(text(&parser).is_none());
            assert_eq!(parser_text(&parser).is_some(), size <= 131072);
            assert!(parser_text(&parser[..4096 + size as usize - 1]).is_none());
        }
        let mut tls = [0u8; 8194];
        tls[..bytes.len()].copy_from_slice(&bytes);
        tls[56] = 2;
        for (i, v) in [
            (120, 0x600000001),
            (128, 8192),
            (136, ENTRY + 0x400000),
            (144, ENTRY + 0x400000),
            (152, 2),
            (160, 1048640),
            (168, 4096),
        ] {
            tls[i..i + 8].copy_from_slice(&v.to_le_bytes());
        }
        assert_eq!(
            tls_segments(&tls),
            Some((&[0xcc][..], &[0, 0][..], 1048640))
        );
        assert!(parser_text(&tls).is_none());
        assert!(tls_segments(&tls[..8193]).is_none());
        for (i, v) in [
            (120, 0x700000001u64),
            (128, 4096),
            (136, ENTRY),
            (144, ENTRY),
            (152, u64::MAX),
            (160, 1),
            (160, 2097153),
            (168, 0),
        ] {
            let mut bad = tls;
            bad[i..i + 8].copy_from_slice(&v.to_le_bytes());
            assert!(tls_segments(&bad).is_none());
        }
        for len in [0u64, 4097, u64::MAX] {
            bytes[96..104].copy_from_slice(&len.to_le_bytes());
            bytes[104..112].copy_from_slice(&len.to_le_bytes());
            assert!(text(&bytes).is_none());
        }
    }
}
