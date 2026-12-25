use aether_memory::{Frames, Region, PAGE};
use bootloader_api::info::{MemoryRegion, MemoryRegionKind};
use linked_list_allocator::LockedHeap;
use x86_64::{
    registers::control::Cr3,
    structures::paging::{
        FrameAllocator, Mapper, OffsetPageTable, Page, PageTable, PageTableFlags as Flags,
        PhysFrame, Size4KiB, Translate,
    },
    PhysAddr, VirtAddr,
};

const BASE: u64 = 0x4444_0000_0000;
pub const HEAP_BYTES: usize = 24 * 1024 * 1024;
#[global_allocator]
static HEAP: LockedHeap = LockedHeap::empty();

pub fn used() -> usize {
    HEAP.lock().used()
}

struct Pool(Frames<4096>);
// SAFETY: a single pool is constructed once from the bootloader's usable map.
// Every bit is cleared on allocation, and no mapped frame is returned to it.
unsafe impl FrameAllocator<Size4KiB> for Pool {
    fn allocate_frame(&mut self) -> Option<PhysFrame> {
        PhysFrame::from_start_address(PhysAddr::new(self.0.take()?.address())).ok()
    }
}

pub struct Memory {
    pool: alloc::boxed::Box<Pool>,
    pub usable: usize,
}
impl Memory {
    pub fn free(&self) -> usize {
        self.pool.0.remaining() * PAGE as usize
    }
}

/// Called exactly once, with interrupts disabled and exclusive page-table access.
pub unsafe fn init(map: &[MemoryRegion], offset: u64) -> Result<Memory, &'static str> {
    let mut pool = Pool(Frames::from_map(map.iter().map(|r| Region {
        start: r.start,
        end: r.end,
        usable: r.kind == MemoryRegionKind::Usable,
    }))?);
    let usable = pool.0.remaining() * PAGE as usize;
    if usable < HEAP_BYTES + 16 * PAGE as usize {
        return Err("not enough usable memory");
    }
    let offset = VirtAddr::new(offset);
    let l4 = offset + Cr3::read().0.start_address().as_u64();
    // SAFETY: the loader maps physical RAM at offset. The active root comes
    // from CR3. This is the only mutable view of its page tables.
    let mut table = unsafe { OffsetPageTable::new(&mut *l4.as_mut_ptr::<PageTable>(), offset) };
    let base = VirtAddr::new(BASE);
    let end = base + HEAP_BYTES as u64;
    if table.translate_addr(base - PAGE).is_some() || table.translate_addr(end).is_some() {
        return Err("heap guard overlaps mapping");
    }
    let flags = Flags::PRESENT | Flags::WRITABLE | Flags::NO_EXECUTE;
    for i in 0..HEAP_BYTES as u64 / PAGE {
        let page: Page<Size4KiB> = Page::containing_address(base + i * PAGE);
        let frame = pool.allocate_frame().ok_or("out of frames")?;
        // SAFETY: fresh exclusive RAM, no user access, no existing mapping
        // replaced. map_to rejects conflicts. The physical alias stays unused.
        unsafe { table.map_to(page, frame, flags, &mut pool) }
            .map_err(|_| "heap map failed")?
            .flush();
        if table.translate_addr(page.start_address()) != Some(frame.start_address()) {
            return Err("heap translation");
        }
    }
    // SAFETY: this range is mapped, writable, page aligned and exclusively
    // owned by the allocator for the rest of this boot.
    unsafe { HEAP.lock().init(base.as_mut_ptr(), HEAP_BYTES) }
    let mut test = alloc::vec::Vec::<u64>::new();
    test.try_reserve_exact(1024)
        .map_err(|_| "heap allocation")?;
    test.resize(1024, 0xabcdef);
    if test[1023] != 0xabcdef || test.try_reserve_exact(HEAP_BYTES).is_ok() {
        return Err("heap bounds");
    }
    drop(test);
    if used() != 0 {
        return Err("heap release");
    }
    Ok(Memory {
        pool: alloc::boxed::Box::new(pool),
        usable,
    })
}
