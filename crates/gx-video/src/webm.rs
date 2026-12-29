//! Fixed-profile WebM demux for the 320x180, 20 fps embedded VP8 clip.
//! Known sizes only. One bounded cluster buffer, no recursion or reference following.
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

extern crate alloc;
const LIMIT: usize = 512 * 1024;
const WINDOW: usize = 128 * 1024;

// Parse only a complete element prefix. A missing byte is distinct from an
// invalid width or a forbidden unknown-size VINT.
fn prefix(input: &[u8]) -> Check<Option<(u64, usize, usize)>> {
    let mut rest = input;
    let mut values = [0; 2];
    for (i, value) in values.iter_mut().enumerate() {
        let Some(first) = rest.first() else {
            return Ok(None);
        };
        let width = first.leading_zeros() as usize + 1;
        if width > if i == 0 { 4 } else { 8 } {
            return Err(());
        }
        if rest.len() < width {
            return Ok(None);
        }
        *value = vint(&mut rest, i == 0)?;
    }
    Ok(Some((
        values[0],
        input.len() - rest.len(),
        usize::try_from(values[1]).map_err(|_| ())?,
    )))
}

#[derive(Default)]
pub struct Stream {
    buffer: alloc::vec::Vec<u8>,
    received: usize,
    header: bool,
    header_size: usize,
    end: Option<usize>,
    info: bool,
    video: bool,
    count: u64,
    failed: bool,
}
impl Stream {
    pub fn push(&mut self, bytes: &[u8], mut send: impl FnMut(&[u8])) -> Check<()> {
        if self.failed {
            return Err(());
        }
        self.failed = true;
        self.received = self.received.checked_add(bytes.len()).ok_or(())?;
        if self.received > self.end.unwrap_or(LIMIT) {
            return Err(());
        }
        for chunk in bytes.chunks(4096) {
            self.buffer.extend_from_slice(chunk);
            // Temporarily move the allocation out so callbacks only borrow complete elements.
            let mut storage = core::mem::take(&mut self.buffer);
            let mut rest = &storage[..];
            while let Some((kind, head, size)) = prefix(rest)? {
                if self.header && self.end.is_none() {
                    if kind != 0x18538067 {
                        return Err(());
                    }
                    let end = self
                        .header_size
                        .checked_add(head)
                        .and_then(|v| v.checked_add(size))
                        .ok_or(())?;
                    if end > LIMIT || end < self.received {
                        return Err(());
                    }
                    self.end = Some(end);
                    rest = &rest[head..];
                    continue;
                }
                let total = head.checked_add(size).ok_or(())?;
                if total > WINDOW {
                    return Err(());
                }
                if rest.len() < total {
                    break;
                }
                let data = &rest[head..total];
                if !self.header {
                    if kind != 0x1a45dfa3 || one(data, 0x4282)? != b"webm" {
                        return Err(());
                    }
                    self.header = true;
                    self.header_size = total;
                } else {
                    self.process(kind, data, &mut send)?;
                }
                rest = &rest[total..];
            }
            let consumed = storage.len() - rest.len();
            if consumed > 0 {
                storage.copy_within(consumed.., 0);
                storage.truncate(storage.len() - consumed);
            }
            self.buffer = storage;
        }
        self.failed = false;
        Ok(())
    }
    pub fn finish(self) -> Check<()> {
        if self.failed
            || self.end != Some(self.received)
            || !self.buffer.is_empty()
            || self.count != 160
        {
            return Err(());
        }
        Ok(())
    }
    fn process(&mut self, kind: u64, mut data: &[u8], send: &mut impl FnMut(&[u8])) -> Check<()> {
        match kind {
            0x114d9b74 | 0xec | 0x1254c367 | 0x1c53bb6b => (),
            0x1549a966 if !self.info && uint(one(data, 0x2ad7b1)?)? == 1_000_000 => {
                self.info = true
            }
            0x1654ae6b if !self.video => {
                tracks(data)?;
                self.video = true;
            }
            0x1f43b675 if self.video && self.info => {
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
                        || self.count >= 160
                        || !(3..=65536).contains(&frame.len())
                    {
                        return Err(());
                    }
                    let delta = i16::from_be_bytes([h[1], h[2]]);
                    let key = frame[0] & 1 == 0;
                    if start.checked_add_signed(i64::from(delta)) != Some(self.count * 50)
                        || key != (h[3] == 128)
                        || (first && !key)
                    {
                        return Err(());
                    }
                    if key && frame.get(3..10) != Some(&[0x9d, 1, 0x2a, 0x40, 1, 0xb4, 0][..]) {
                        return Err(());
                    }
                    send(frame);
                    self.count += 1;
                    first = false;
                }
            }
            _ => return Err(()),
        }

        Ok(())
    }
}

pub fn frames(mut input: &[u8], mut send: impl FnMut(&[u8])) -> Check<()> {
    // The embedded sample has a known total size, so reject truncation before playback.
    let full = input;
    element(&mut input)?;
    let (kind, _) = element(&mut input)?;
    if !input.is_empty() || kind != 0x18538067 || full.len() > LIMIT {
        return Err(());
    }
    let mut stream = Stream::default();
    for chunk in full.chunks(4096) {
        stream.push(chunk, &mut send)?;
    }
    stream.finish()
}
