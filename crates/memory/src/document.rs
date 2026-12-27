//! Stateless validation shared by the isolated task and host tests.
//! Return a protocol tag only. No user pointers or offsets leave the task.
pub fn document_kind(bytes: &[u8]) -> usize {
    if bytes.is_empty() || bytes.len() > 5820 || bytes.iter().any(|b| !(32..=126).contains(b)) {
        return 0;
    }
    if matches!(bytes, b"DENIED" | b"VIDEO_UNAVAILABLE") {
        return 1;
    }
    let lab = bytes.starts_with(b"GX-LAB/1 ");
    let document = if lab {
        let Some((length, body)) = split(&bytes[9..], b' ') else {
            return 0;
        };
        if length.is_empty() || length.len() > 4 || length[0] == b'0' {
            return 0;
        }
        let mut size = 0;
        for &b in length {
            if !b.is_ascii_digit() {
                return 0;
            }
            size = size * 10 + (b - b'0') as usize;
        }
        if body.len() != size {
            return 0;
        }
        body
    } else {
        if bytes.len() > 5800 || !(bytes.starts_with(b"TLSv1.2|") || bytes.starts_with(b"TLSv1.3|"))
        {
            return 0;
        }
        &bytes[8..]
    };
    let mut fields = document.split(|&b| b == b'|');
    let title = fields.next().unwrap_or_default();
    let body = fields.next().unwrap_or_default();
    if !(1..=64).contains(&title.len()) || !(1..=4800).contains(&body.len()) {
        return 0;
    }
    for (n, link) in fields.enumerate() {
        if lab
            || n >= 6
            || !(9..=96).contains(&link.len())
            || !link.starts_with(b"https://")
            || link
                .iter()
                .any(|b| !b.is_ascii_alphanumeric() && !b":/._~-".contains(b))
        {
            return 0;
        }
    }
    if lab {
        2
    } else {
        1
    }
}
fn split(bytes: &[u8], separator: u8) -> Option<(&[u8], &[u8])> {
    let i = bytes.iter().position(|&b| b == separator)?;
    Some((&bytes[..i], &bytes[i + 1..]))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn document_protocols_are_distinct() {
        assert_eq!(document_kind(b"GX-LAB/1 3 A|B"), 2);
        assert_eq!(document_kind(b"TLSv1.3|A|B|https://example.com"), 1);
        for bad in [
            b"GX-LAB/1 4 A|B".as_slice(),
            b"GX-LAB/1 03 A|B",
            b"GX-LAB/1 5 A|B|C",
            b"TLSv1.0|A|B",
            b"TLSv1.3||B",
            b"TLSv1.3|A|B|http://example.com",
            b"TLSv1.2|A|B\n",
            b"TLSv1.2|A|B|https://x|https://x|https://x|https://x|https://x|https://x|https://x",
        ] {
            assert_eq!(document_kind(bad), 0)
        }
    }
    #[test]
    fn bounds_and_mutations() {
        let mut buf = [b'x'; 5821];
        buf[..10].copy_from_slice(b"TLSv1.3|A|");
        assert_eq!(document_kind(&buf[..4810]), 1);
        assert_eq!(document_kind(&buf[..4811]), 0);
        for n in 0..buf.len() {
            let original = buf[n];
            buf[n] = if n % 2 == 0 { 0 } else { 0xff };
            assert_eq!(document_kind(&buf[..=n]), 0);
            buf[n] = original;
        }
    }
}
