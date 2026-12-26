//! Immutable boot files and process-local rights. No user pointers in this ABI.
pub const FILES: [(&str, &str); 2] = [
    ("/system/boot.txt", include_str!("../../../system/boot.txt")),
    (
        "/system/guide.txt",
        include_str!("../../../system/guide.txt"),
    ),
];
pub fn read(path: &str) -> Option<&'static str> {
    FILES
        .iter()
        .find(|(name, _)| *name == path)
        .map(|(_, body)| *body)
}
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Right {
    Launch,
    Read(usize),
    Send,
    Receive,
}
#[derive(Default)]
pub struct Table([Option<Right>; 4]);
impl Table {
    // Slots are never recycled over the lifetime of a task.
    pub fn new(rights: &[Right]) -> Option<Self> {
        let mut table = Self::default();
        for (i, &r) in rights.iter().enumerate() {
            *table.0.get_mut(i)? = Some(r)
        }
        Some(table)
    }
    pub fn get(&self, h: u64) -> Option<Right> {
        *self.0.get(usize::try_from(h.checked_sub(1)?).ok()?)?
    }
    pub fn revoke(&mut self, h: u64) -> Option<Right> {
        let r = self.get(h)?;
        self.0[h as usize - 1] = None;
        Some(r)
    }
    pub fn byte(&self, h: u64, at: u64) -> Option<u8> {
        let Right::Read(i) = self.get(h)? else {
            return None;
        };
        FILES
            .get(i)?
            .1
            .as_bytes()
            .get(usize::try_from(at).ok()?)
            .copied()
    }
}
#[derive(Default)]
pub struct Mailbox(Option<u32>);
impl Mailbox {
    pub fn send(&mut self, t: &Table, h: u64, value: u64) -> bool {
        if t.get(h) != Some(Right::Send) || self.0.is_some() {
            return false;
        }
        self.0 = u32::try_from(value).ok();
        self.0.is_some()
    }
    pub fn take(&mut self, t: &Table, h: u64) -> Option<u32> {
        if t.get(h) != Some(Right::Receive) {
            return None;
        }
        self.0.take()
    }
}
#[test]
fn rights_are_local_bounded_and_revocable() {
    use Right::*;
    let mut a = Table::new(&[Read(0), Send]).unwrap();
    let b = Table::new(&[Receive]).unwrap();
    assert!(Table::new(&[Send; 5]).is_none());
    assert_eq!(a.byte(1, 0), Some(b'A'));
    assert_eq!(b.byte(1, 0), None);
    for bad in [0, 3, 5, u64::MAX] {
        assert_eq!(a.revoke(bad), None)
    }
    assert_eq!(a.byte(1, u64::MAX), None);
    assert_eq!(a.revoke(1), Some(Read(0)));
    assert_eq!(a.byte(1, 0), None);
    assert!(read("/system/../boot.txt").is_none());
    let mut m = Mailbox::default();
    assert!(!m.send(&b, 1, 5));
    assert!(!m.send(&a, 2, u64::MAX));
    assert!(m.send(&a, 2, 123));
    assert!(!m.send(&a, 2, 456));
    assert_eq!(m.take(&a, 2), None);
    assert_eq!(m.take(&b, 1), Some(123));
    assert_eq!(m.take(&b, 1), None);
}
