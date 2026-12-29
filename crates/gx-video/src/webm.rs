//! Fixed-profile WebM demux for the 320x180, 20 fps embedded VP8 clip.
//! Known sizes only, no recursion, no allocations or reference following.
#![forbid(unsafe_code)]
type Check<T> = Result<T, ()>;

fn uint(bytes: &[u8]) -> Check<u64> {
    if !(1..=8).contains(&bytes.len()) {
        return Err(());
    }
    Ok(bytes.iter().fold(0, |value, b| value << 8 | u64::from(*b)))
}

fn vint(input: &mut &[u8], id: bool) -> Check<u64> {
    let width = input.first().ok_or(())?.leading_zeros() as usize + 1;
    if width > if id { 4 } else { 8 } {
        return Err(());
    }
    let (field, rest) = input.split_at_checked(width).ok_or(())?;
    let value = uint(field)?;
    let mask = (1u64 << (7 * width)) - 1;
    if value & mask == mask {
        return Err(());
    }
    *input = rest;
    Ok(if id { value } else { value & mask })
}

fn element<'a>(input: &mut &'a [u8]) -> Check<(u64, &'a [u8])> {
    let id = vint(input, true)?;
    let len = usize::try_from(vint(input, false)?).map_err(|_| ())?;
    let (payload, rest) = input.split_at_checked(len).ok_or(())?;
    *input = rest;
    Ok((id, payload))
}

fn one(mut input: &[u8], wanted: u64) -> Check<&[u8]> {
    let mut result = None;
    while !input.is_empty() {
        let (id, bytes) = element(&mut input)?;
        if id == wanted && result.replace(bytes).is_some() {
            return Err(());
        }
    }
    result.ok_or(())
}

fn tracks(mut bytes: &[u8]) -> Check<()> {
    let (id, track) = element(&mut bytes)?;
    if id != 0xae || !bytes.is_empty() {
        return Err(());
    }
    let video = one(track, 0xe0)?;
    if uint(one(track, 0xd7)?)? != 1
        || uint(one(track, 0x83)?)? != 1
        || one(track, 0x86)? != b"V_VP8"
        || uint(one(track, 0x23e383)?)? != 50_000_000
        || uint(one(video, 0xb0)?)? != 320
        || uint(one(video, 0xba)?)? != 180
    {
        return Err(());
    }
    let mut rest = track;
    while !rest.is_empty() {
        if element(&mut rest)?.0 == 0x6d80 {
            return Err(());
        }
    }
    Ok(())
}

pub fn frames<'a>(mut input: &'a [u8], mut send: impl FnMut(&'a [u8])) -> Check<()> {
    if input.len() > 512 * 1024 {
        return Err(());
    }
    let (id, header) = element(&mut input)?;
    if id != 0x1a45dfa3 || one(header, 0x4282)? != b"webm" {
        return Err(());
    }
    let (id, mut segment) = element(&mut input)?;
    if id != 0x18538067 || !input.is_empty() {
        return Err(());
    }
    let (mut info, mut video, mut count) = (false, false, 0u64);
    while !segment.is_empty() {
        let (kind, mut data) = element(&mut segment)?;
        match kind {
            0x114d9b74 | 0xec | 0x1254c367 | 0x1c53bb6b => (),
            0x1549a966 if !info && uint(one(data, 0x2ad7b1)?)? == 1_000_000 => info = true,
            0x1654ae6b if !video => {
                tracks(data)?;
                video = true;
            }
            0x1f43b675 if video && info => {
                let (id, time) = element(&mut data)?;
                let start = uint(time)?;
                if id != 0xe7 || data.is_empty() {
                    return Err(());
                }
                let mut first = true;
                while !data.is_empty() {
                    let (id, block) = element(&mut data)?;
                    let (h, frame) = block.split_at_checked(4).ok_or(())?;
                    if id != 0xa3
                        || h[0] != 0x81
                        || !matches!(h[3], 0 | 128)
                        || count >= 160
                        || !(3..=65536).contains(&frame.len())
                    {
                        return Err(());
                    }
                    let delta = i16::from_be_bytes([h[1], h[2]]);
                    let key = frame[0] & 1 == 0;
                    if start.checked_add_signed(i64::from(delta)) != Some(count * 50)
                        || key != (h[3] == 128)
                        || (first && !key)
                    {
                        return Err(());
                    }
                    if key && frame.get(3..10) != Some(&[0x9d, 1, 0x2a, 0x40, 1, 0xb4, 0][..]) {
                        return Err(());
                    }
                    send(frame);
                    count += 1;
                    first = false;
                }
            }
            _ => return Err(()),
        }
    }
    if count != 160 {
        return Err(());
    }
    Ok(())
}
