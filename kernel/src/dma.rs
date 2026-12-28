//! Exclusive DMA memory for the offline device experiments.
use bootloader_api::{info::MemoryRegionKind, BootInfo};
type Result<T> = core::result::Result<T, &'static str>;
const SIZE: usize = 5 * 4096;
pub(super) struct Region {
    pub(super) ptr: *mut u8,
    pub(super) size: usize,
}
impl Region {
    pub(super) fn get(&self, i: usize) -> u32 {
        assert!(i.is_multiple_of(4) && i <= self.size - 4);
        // SAFETY: aligned word in the exclusive MMIO or DMA arena.
        unsafe { self.ptr.add(i).cast::<u32>().read_volatile() }
    }
    pub(super) fn put(&self, i: usize, v: u32) {
        assert!(i.is_multiple_of(4) && i <= self.size - 4);
        // SAFETY: same bounds, address and lifetime as get.
        unsafe { self.ptr.add(i).cast::<u32>().write_volatile(v) }
    }
    pub(super) fn wait(&self, i: usize, mask: u32, v: u32) -> Result<()> {
        for _ in 0..1000000 {
            if self.get(i) & mask == v {
                return Ok(());
            }
            core::hint::spin_loop();
        }
        Err("controller timeout")
    }
}
pub struct Arena {
    pub(super) phys: u32,
    pub(super) buf: Region,
}
impl Arena {
    pub fn reserve(info: &mut BootInfo) -> Result<Self> {
        let direct = info
            .physical_memory_offset
            .into_option()
            .ok_or("no direct map")?;
        for r in info
            .memory_regions
            .iter_mut()
            .filter(|r| r.kind == MemoryRegionKind::Usable)
        {
            let start = r.start.max(0x100000).next_multiple_of(4096);
            if start + SIZE as u64 <= r.end.min(1 << 32) {
                r.start = start + SIZE as u64;
                let ptr = (direct + start) as *mut u8;
                // SAFETY: removed from usable memory before the allocator runs.
                unsafe { ptr.write_bytes(0, SIZE) }
                return Ok(Self {
                    phys: start as u32,
                    buf: Region { ptr, size: SIZE },
                });
            }
        }
        Err("DMA arena")
    }
}
