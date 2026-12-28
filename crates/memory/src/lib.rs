#![no_std]
#![forbid(unsafe_code)]

pub mod document;
pub mod elf;
pub mod fat12;
pub mod service;
pub mod text_tools;
pub mod ui;
pub const PAGE: u64 = 4096;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PhysicalFrame(u64);
impl PhysicalFrame {
    pub fn address(self) -> u64 {
        self.0
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum FreeError {
    Reserved,
    AlreadyFree,
}

/// Exclusive end. Unknown types and holes stay unavailable.
#[derive(Clone, Copy)]
pub struct Region {
    pub start: u64,
    pub end: u64,
    pub usable: bool,
}

/// A fixed-size early allocator. Separate bitmaps distinguish live frames from
/// pages that were never safe to use. Memory above the capacity stays reserved.
pub struct Frames<const WORDS: usize> {
    allowed: [u64; WORDS],
    free: [u64; WORDS],
    hint: usize,
}
impl<const N: usize> Frames<N> {
    pub fn from_map(regions: impl Iterator<Item = Region> + Clone) -> Result<Self, &'static str> {
        let mut pool = Self::empty();
        pool.initialize(regions)?;
        Ok(pool)
    }
    pub const fn empty() -> Self {
        Self {
            allowed: [0; N],
            free: [0; N],
            hint: 0,
        }
    }
    /// Populate the empty boot pool in place. Never reissue frames from a live pool.
    pub fn initialize(
        &mut self,
        regions: impl Iterator<Item = Region> + Clone,
    ) -> Result<(), &'static str> {
        if self.allowed.iter().any(|word| *word != 0) {
            return Err("frame pool already populated");
        }
        if regions.clone().any(|r| r.start > r.end) {
            return Err("inverted memory range");
        }
        let pool = self;
        // First include complete usable frames. Then veto every frame touched by
        // a reserved range, regardless of map ordering or overlapping entries.
        for usable in [true, false] {
            for r in regions.clone().filter(|r| r.usable == usable) {
                if r.start == r.end {
                    continue;
                }
                let (lo, hi) = if usable {
                    (r.start.div_ceil(PAGE), r.end / PAGE)
                } else {
                    (r.start / PAGE, r.end.div_ceil(PAGE))
                };
                for i in lo..hi.min((N as u64) * 64) {
                    let word = &mut pool.allowed[i as usize / 64];
                    let mask = 1u64 << (i % 64);
                    if usable {
                        *word |= mask
                    } else {
                        *word &= !mask
                    }
                }
            }
        }
        if N > 0 {
            pool.allowed[0] &= !1;
        }
        pool.free.copy_from_slice(&pool.allowed);
        pool.hint = 0;
        Ok(())
    }
    pub fn remaining(&self) -> usize {
        self.free.iter().map(|w| w.count_ones() as usize).sum()
    }
    pub fn take(&mut self) -> Option<PhysicalFrame> {
        while self.hint < N {
            let word = &mut self.free[self.hint];
            if *word != 0 {
                let bit = word.trailing_zeros() as usize;
                *word &= *word - 1;
                return Some(PhysicalFrame(((self.hint * 64 + bit) as u64) * PAGE));
            }
            self.hint += 1;
        }
        None
    }
    pub fn release(&mut self, frame: PhysicalFrame) -> Result<(), FreeError> {
        let i = (frame.0 / PAGE) as usize;
        let word = i / 64;
        let mask = 1u64 << (i % 64);
        if word >= N || self.allowed[word] & mask == 0 {
            return Err(FreeError::Reserved);
        }
        if self.free[word] & mask != 0 {
            return Err(FreeError::AlreadyFree);
        }
        self.free[word] |= mask;
        self.hint = self.hint.min(word);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn region(start: u64, end: u64, usable: bool) -> Region {
        Region { start, end, usable }
    }
    #[test]
    fn reservations_win_and_partial_pages_are_excluded() {
        let map = [
            region(PAGE * 3 - 1, PAGE * 3 + 1, false),
            region(1, PAGE * 6 - 1, true),
            region(PAGE * 7 + 1, PAGE * 9, true),
        ];
        let mut p = Frames::<1>::from_map(map.into_iter()).unwrap();
        assert_eq!(p.remaining(), 3);
        for page in [1, 4, 8] {
            assert_eq!(p.take(), Some(PhysicalFrame(page * PAGE)))
        }
        assert_eq!(p.take(), None);
        assert_eq!(p.release(PhysicalFrame(PAGE * 2)), Err(FreeError::Reserved));
    }
    #[test]
    fn exhaustion_reuse_and_double_free() {
        let mut p = Frames::<2>::from_map([region(0, u64::MAX, true)].into_iter()).unwrap();
        assert_eq!(p.remaining(), 127);
        let f = p.take().unwrap();
        for _ in 1..127 {
            assert!(p.take().is_some())
        }
        assert_eq!(p.take(), None);
        p.release(f).unwrap();
        assert_eq!(p.release(f), Err(FreeError::AlreadyFree));
        assert_eq!(p.take(), Some(f));
        assert_eq!(p.take(), None);
    }
    #[test]
    fn initialization_is_atomic_and_cannot_reissue_live_pages() {
        let mut p = Frames::<1>::empty();
        let ram = region(PAGE, 2 * PAGE, true);
        assert!(p
            .initialize([ram, region(3, 2, false)].into_iter())
            .is_err());
        assert_eq!(p.take(), None);
        p.initialize([ram].into_iter()).unwrap();
        assert_eq!(p.take().unwrap().address(), PAGE);
        assert!(p.initialize([ram].into_iter()).is_err());
        assert_eq!(p.take(), None);
    }
    #[test]
    fn malformed_and_empty_ranges() {
        assert!(Frames::<2>::from_map([region(9, 8, true)].into_iter()).is_err());
        let mut p = Frames::<1>::from_map(
            [region(4, 4, true), region(u64::MAX - 10, u64::MAX, true)].into_iter(),
        )
        .unwrap();
        assert_eq!(p.take(), None);
    }
}

#[test]
fn frames_above_one_gib_respect_reserved_holes() {
    let base = 1u64 << 30;
    let mut p = Frames::<8192>::from_map(
        [
            Region {
                start: base,
                end: base + 3 * PAGE,
                usable: true,
            },
            Region {
                start: base + PAGE,
                end: base + PAGE + 1,
                usable: false,
            },
            Region {
                start: 2 * base,
                end: u64::MAX,
                usable: true,
            },
        ]
        .into_iter(),
    )
    .unwrap();
    assert_eq!(p.take().unwrap().address(), base);
    assert_eq!(p.take().unwrap().address(), base + 2 * PAGE);
    assert_eq!(p.take(), None);
}
