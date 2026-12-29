//! Fixed little-endian ABI shared by the desktop and its supervisor.
//! No process pointers, enums, references or allocator metadata cross the ABI.
pub const HEAP: u64 = crate::elf::ENTRY + 0x1000000;
pub const HEAP_BYTES: usize = 32 * 1024 * 1024;
pub const SURFACE: u64 = crate::elf::ENTRY + 0x4000000;
pub const SURFACE_BYTES: usize = 8 * 1024 * 1024;
pub const FRAME: u64 = 16;
pub const ADDRESS: u64 = 17;
pub const TEXT: u64 = 18;
pub const REQUEST: u64 = 19;
pub const CALC: u64 = 20;
pub const SCRIPT: u64 = 21;
pub const WEB: u32 = 22;
pub const SHELL: u32 = 24;
pub const EDITOR: u32 = 25;
pub const FILE_VIEW: u32 = 26;
pub const RESUMED: u32 = 8;
pub const CLEAR_LOCAL: u32 = 16;
pub fn app_service(pid: u64, op: u64) -> bool {
    match pid as u32 {
        WEB if pid == WEB as u64 => matches!(op, FRAME | ADDRESS | REQUEST | SCRIPT),
        SHELL if pid == SHELL as u64 => matches!(op, FRAME | TEXT | CALC),
        EDITOR if pid == EDITOR as u64 => matches!(op, FRAME | CALC),
        _ => false,
    }
}
pub const LOST: u32 = 1;
pub const VIDEO: u32 = 2;
pub const VIDEO_FAILED: u32 = 4;
pub const EVENT_BASE: usize = 96;
pub const MAX_INPUT: usize = 256;
pub fn put(buf: &mut [u8], at: usize, n: u32) {
    buf[at..at + 4].copy_from_slice(&n.to_le_bytes());
}
pub fn get(buf: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(buf[at..at + 4].try_into().unwrap())
}
pub fn put64(buf: &mut [u8], at: usize, n: u64) {
    buf[at..at + 8].copy_from_slice(&n.to_le_bytes());
}
pub fn get64(buf: &[u8], at: usize) -> u64 {
    u64::from_le_bytes(buf[at..at + 8].try_into().unwrap())
}

#[derive(Debug, PartialEq)]
pub struct Surface {
    pub cursor: (usize, usize),
    pub rect: [usize; 4],
    pub video: Option<(u64, bool)>,
    pub ids: [u32; 4],
}
impl Surface {
    pub fn parse(b: &[u8; 4096], w: usize, h: usize) -> Option<Self> {
        let cursor = (get(b, 0) as usize, get(b, 4) as usize);
        let rect = core::array::from_fn(|i| get(b, 8 + 4 * i) as usize);
        let [x, y, dx, dy] = rect;
        if !(640..=1920).contains(&w)
            || !(400..=1080).contains(&h)
            || cursor.0 >= w
            || cursor.1 >= h
            || x.checked_add(dx)? > w
            || y.checked_add(dy)? > h
            || (dx == 0) != (dy == 0)
        {
            return None;
        }
        let id = get64(b, 24);
        let video = match (id, get(b, 32)) {
            (0, 0) => None,
            (1.., p @ 0..=1) => Some((id, p == 1)),
            _ => return None,
        };
        let ids = core::array::from_fn(|i| get(b, 36 + i * 4));
        if video.is_some() && ids != [0; 4] {
            return None;
        }
        Some(Self {
            cursor,
            rect,
            video,
            ids,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn mutate_surface_header_at_display_limits() {
        for (width, height) in [(640, 400), (1280, 800), (1920, 1080)] {
            let mut b = [0; 4096];
            put(&mut b, 0, width - 1);
            put(&mut b, 4, height - 1);
            put(&mut b, 16, width);
            put(&mut b, 20, height);
            let (w, h) = (width as usize, height as usize);
            assert!(Surface::parse(&b, w, h).is_some());
            for at in 0..52 {
                let old = b[at];
                for byte in 0..=255 {
                    b[at] = byte;
                    if let Some(s) = Surface::parse(&b, w, h) {
                        let [x, y, dx, dy] = s.rect;
                        assert!(s.cursor.0 < w && s.cursor.1 < h);
                        assert!(x <= w && y <= h && dx <= w - x && dy <= h - y);
                        assert_eq!(dx == 0, dy == 0);
                        if dy != 0 {
                            assert!(4 * ((y + dy - 1) * w + x + dx) <= SURFACE_BYTES);
                        }
                        if s.video.is_some() {
                            assert_eq!(s.ids, [0; 4]);
                        }
                    }
                }
                b[at] = old;
            }
        }
    }
    #[test]
    fn application_capabilities_are_disjoint() {
        for pid in [WEB, SHELL, EDITOR] {
            for op in 3..=32 {
                let allowed = match op {
                    FRAME => true,
                    TEXT => pid == SHELL,
                    CALC => pid != WEB,
                    ADDRESS | REQUEST | SCRIPT => pid == WEB,
                    _ => false,
                };
                assert_eq!(app_service(pid.into(), op), allowed);
            }
        }
        assert!(!app_service(23, REQUEST));
        assert!(!app_service((1_u64 << 32) + WEB as u64, FRAME));
    }
    #[test]
    fn bounds_and_exclusive_sessions() {
        let mut b = [0; 4096];
        put(&mut b, 16, 1920);
        put(&mut b, 20, 1080);
        assert!(Surface::parse(&b, 1920, 1080).is_some());
        for field in [0, 4, 8, 12, 16, 20, 32] {
            let mut bad = b;
            put(&mut bad, field, u32::MAX);
            assert!(Surface::parse(&bad, 1920, 1080).is_none());
        }
        put64(&mut b, 24, 1);
        put(&mut b, 36, 1);
        assert!(Surface::parse(&b, 1920, 1080).is_none());
    }
}
