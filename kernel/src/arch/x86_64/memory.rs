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
pub const HEAP_BYTES: usize = 48 * 1024 * 1024;
#[global_allocator]
static HEAP: LockedHeap = LockedHeap::empty();

pub fn used() -> usize {
    HEAP.lock().used()
}

// Cover 8 GiB of address space, including RAM remapped above the PCI gap.
struct Pool(Frames<32768>);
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
// The boot stack is 4 MiB; the early frame bitmap is built before the heap exists.
#[allow(clippy::large_unopt_stack_frames)]
pub unsafe fn init(map: &[MemoryRegion], offset: u64) -> Result<Memory, &'static str> {
    let mut pool = Pool(Frames::empty());
    pool.0.initialize(map.iter().map(|r| Region {
        start: r.start,
        end: r.end,
        usable: r.kind == MemoryRegionKind::Usable,
    }))?;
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

impl Memory {
    #[cfg(feature = "storage-lab")]
    pub unsafe fn map_controller(
        &mut self,
        offset: u64,
        bar: u64,
        pages: u64,
    ) -> Result<u64, &'static str> {
        if (!(0xc0000000..0xffff0000).contains(&bar)
            && !(0x2_0000_0000..(1u64 << 46)).contains(&bar))
            || !(1..=2).contains(&pages)
        {
            return Err("storage BAR");
        }
        let offset = VirtAddr::new(offset);
        let root = offset + Cr3::read().0.start_address().as_u64();
        // SAFETY: exclusive startup before the first user page table exists.
        let mut table =
            unsafe { OffsetPageTable::new(&mut *root.as_mut_ptr::<PageTable>(), offset) };
        let start = VirtAddr::new(0x4446_0000_0000);
        let flags = Flags::PRESENT
            | Flags::WRITABLE
            | Flags::NO_EXECUTE
            | Flags::NO_CACHE
            | Flags::WRITE_THROUGH;
        for i in 0..pages {
            let page: Page<Size4KiB> = Page::containing_address(start + i * PAGE);
            let frame = PhysFrame::containing_address(PhysAddr::new(bar + i * PAGE));
            // SAFETY: pinned PCI MMIO in the emulated PCI hole, never user accessible.
            unsafe { table.map_to(page, frame, flags, &mut *self.pool) }
                .map_err(|_| "storage mapping")?
                .flush();
        }
        Ok(start.as_u64() + (bar & 4095))
    }
    /// Only at boot, while this CPU exclusively owns the page tables.
    pub unsafe fn map_video(
        &mut self,
        offset: u64,
        old: *mut u8,
        bytes: usize,
    ) -> Result<u64, &'static str> {
        let offset = VirtAddr::new(offset);
        let root = offset + Cr3::read().0.start_address().as_u64();
        // SAFETY: same loader direct map used by init, after init returned.
        let mut table =
            unsafe { OffsetPageTable::new(&mut *root.as_mut_ptr::<PageTable>(), offset) };
        let phys = table
            .translate_addr(VirtAddr::from_ptr(old))
            .ok_or("no VGA mapping")?;
        let start = VirtAddr::new(0x4445_0000_0000);
        if !phys.is_aligned(PAGE)
            || phys.as_u64() < 0x8000_0000
            || phys.as_u64() + bytes as u64 > 1 << 32
            || bytes > 1920 * 1080 * 4
        {
            return Err("invalid VGA aperture");
        }
        let flags = Flags::PRESENT | Flags::WRITABLE | Flags::NO_EXECUTE;
        for i in 0..(bytes as u64).div_ceil(PAGE) {
            let page: Page<Size4KiB> = Page::containing_address(start + i * PAGE);
            let frame = PhysFrame::containing_address(phys + i * PAGE);
            // SAFETY: exclusive VGA memory outside our frame pool. Use
            // identical cache flags to the now-unused loader mapping.
            unsafe { table.map_to(page, frame, flags, &mut *self.pool) }
                .map_err(|_| "VGA page mapping")?
                .flush();
        }
        Ok(start.as_u64())
    }
}
pub(super) const KERNEL_TEST: u64 = BASE;
struct Owned<'a> {
    offset: u64,
    pool: &'a mut Pool,
    pages: alloc::vec::Vec<aether_memory::PhysicalFrame>,
}
impl Drop for Owned<'_> {
    fn drop(&mut self) {
        // A failed load never installed its root. Success transfers all pages.
        for f in self.pages.drain(..) {
            wipe(self.offset, f);
            self.pool.0.release(f).expect("owned frame");
        }
    }
}
fn wipe(offset: u64, frame: aether_memory::PhysicalFrame) {
    let ptr = (VirtAddr::new(offset) + frame.address()).as_mut_ptr::<u64>();
    // SAFETY: exclusive, allocated frame in the bootloader's direct map.
    for i in 0..512 {
        unsafe { ptr.add(i).write_volatile(0) }
    }
}
// SAFETY: delegates to the same unique frame pool and retains ownership
// of both leaf frames and page tables until after the final CR3 switch.
unsafe impl FrameAllocator<Size4KiB> for Owned<'_> {
    fn allocate_frame(&mut self) -> Option<PhysFrame> {
        let f = self.pool.0.take()?;
        self.pages.push(f);
        Some(PhysFrame::containing_address(PhysAddr::new(f.address())))
    }
}

pub(super) struct Space {
    pub fx: u64,
    pub root: PhysFrame,
    pub ip: u64,
    pub stack: u64,
    pub input: u64,
    #[cfg(feature = "internet")]
    pub output: Option<PhysFrame>,
    #[cfg(feature = "internet")]
    pub surface: alloc::vec::Vec<PhysFrame>,
    pages: alloc::vec::Vec<aether_memory::PhysicalFrame>,
}

impl Memory {
    /// Only after all execution has returned to the boot root.
    pub(super) fn reap(&mut self, offset: u64, space: Space) -> Result<(), &'static str> {
        if Cr3::read().0 == space.root {
            return Err("active root");
        }
        for frame in space.pages {
            wipe(offset, frame);
            #[cfg(feature = "cancel-lab")]
            {
                let p = (VirtAddr::new(offset) + frame.address()).as_ptr::<u64>();
                // SAFETY: same exclusive frame as wipe(), before release.
                if (0..512).any(|i| unsafe { p.add(i).read_volatile() } != 0) {
                    return Err("frame residue");
                }
            }
            self.pool
                .0
                .release(frame)
                .map_err(|_| "invalid frame release")?;
        }
        Ok(())
    }

    pub(super) fn load(
        &mut self,
        offset: u64,
        slot: u64,
        image: &[u8],
        input: &[u8],
    ) -> Result<Space, &'static str> {
        let parser = cfg!(feature = "internet") && slot == 16;
        let large_worker = cfg!(feature = "internet") && matches!(slot, 17..=19 | 21..=24 | 26);
        let (program, init, size) = if large_worker {
            aether_memory::elf::tls_segments(image).ok_or("invalid service ELF")?
        } else {
            let program = if parser {
                aether_memory::elf::parser_text(image)
            } else {
                aether_memory::elf::text(image)
            }
            .ok_or("invalid worker ELF")?;
            (program, &[][..], 0)
        };
        if (large_worker && !(10..=4096).contains(&input.len()))
            || (slot == 20 && input.len() > aether_memory::text_tools::LIMIT)
            || (!large_worker && !parser && slot != 20 && (slot >= 16 || input.len() > 5820))
            || (parser && !(1..=32769).contains(&input.len()))
        {
            return Err("task limit");
        }
        let mut owned = Owned {
            offset,
            pool: &mut self.pool,
            pages: alloc::vec::Vec::with_capacity(8),
        };
        let direct = |f: PhysFrame| VirtAddr::new(offset) + f.start_address().as_u64();
        let mut fresh = || owned.allocate_frame().ok_or("task allocation");
        let root = fresh()?;

        // SAFETY: fresh exclusive frames via loader direct map. Single CPU,
        // interrupts disabled, no mutable reference to the current root.
        let entries = unsafe {
            let dst = direct(root).as_mut_ptr::<PageTable>();
            core::ptr::copy_nonoverlapping(direct(Cr3::read().0).as_ptr::<PageTable>(), dst, 1);
            &mut *dst
        };
        if !entries[64usize].is_unused() {
            return Err("probe overlaps loader");
        }
        for entry in entries.iter_mut().filter(|e| !e.is_unused()) {
            entry.set_flags(entry.flags() & !Flags::USER_ACCESSIBLE);
        }
        // SAFETY: only populate a previously empty subtree in this private root.
        let mut table = unsafe { OffsetPageTable::new(entries, VirtAddr::new(offset)) };
        let ip = aether_memory::elf::ENTRY;
        let stack = if large_worker {
            ip + 0x800000
        } else if parser {
            ip + 0x180000
        } else {
            ip + slot * 0x10000 + 3 * PAGE
        };
        let user = Flags::PRESENT | Flags::USER_ACCESSIBLE;
        let mut map = |addr, flags, content: &[u8], fill| -> Result<PhysFrame, &'static str> {
            let frame = owned.allocate_frame().ok_or("worker frame")?;
            let page = Page::<Size4KiB>::containing_address(VirtAddr::new(addr));
            if content.len() > PAGE as usize {
                return Err("worker page");
            }
            // SAFETY: fresh frame in the inactive private subtree, zeroed or
            // padded with traps before user code can run.
            unsafe {
                let dst = direct(frame).as_mut_ptr::<u8>();
                dst.write_bytes(fill, PAGE as usize);
                core::ptr::copy_nonoverlapping(content.as_ptr(), dst, content.len());
                table
                    .map_to(page, frame, flags, &mut owned)
                    .map_err(|_| "task mapping")?
                    .ignore();
            }
            Ok(frame)
        };
        for (i, chunk) in program.chunks(PAGE as usize).enumerate() {
            map(ip + i as u64 * PAGE, user, chunk, 0xcc)?;
        }
        let rw = user | Flags::WRITABLE | Flags::NO_EXECUTE;
        for i in 0..size.div_ceil(4096) {
            let start = i * 4096;
            map(
                ip + 0x400000 + start as u64,
                rw,
                &init[start.min(init.len())..(start + 4096).min(init.len())],
                0,
            )?;
        }
        for i in 1..=if large_worker {
            128
        } else if parser {
            64
        } else {
            1
        } {
            map(stack - i * PAGE, rw, &[], 0)?;
        }
        #[cfg(feature = "internet")]
        let mut surface = alloc::vec::Vec::new();
        #[cfg(feature = "internet")]
        if matches!(slot, 21 | 23 | 24) {
            use aether_memory::ui;
            for i in 0..ui::HEAP_BYTES as u64 / PAGE {
                map(ui::HEAP + i * PAGE, rw, &[], 0)?;
            }
            for i in 0..ui::SURFACE_BYTES as u64 / PAGE {
                surface.push(map(ui::SURFACE + i * PAGE, rw, &[], 0)?);
            }
        }
        // Keep the guard page above the stack. A parser can return bytes
        // only through this one separate, kernel-owned, non-executable page.
        #[cfg(feature = "internet")]
        let output = if large_worker || parser {
            Some(map(stack + PAGE, rw, &[], 0)?)
        } else {
            None
        };
        let input_base = stack
            + if large_worker || parser {
                2 * PAGE
            } else {
                PAGE
            };
        for (index, chunk) in input.chunks(PAGE as usize).enumerate() {
            let frame = owned.allocate_frame().ok_or("input frame")?;
            let page = Page::<Size4KiB>::containing_address(VirtAddr::new(
                input_base + index as u64 * PAGE,
            ));
            // SAFETY: freshly allocated, exclusive frame. Clear the unused tail
            // before making the mapping visible in this inactive private root.
            unsafe {
                let dst = direct(frame).as_mut_ptr::<u8>();
                dst.write_bytes(0, PAGE as usize);
                core::ptr::copy_nonoverlapping(chunk.as_ptr(), dst, chunk.len());
                table
                    .map_to(page, frame, user | Flags::NO_EXECUTE, &mut owned)
                    .map_err(|_| "input mapping")?
                    .ignore();
            }
        }
        // The kernel owns this page for the lifetime of each floating-point worker.
        // It is never mapped in the user subtree and reap wipes it.
        let fx = if cfg!(feature = "internet") && matches!(slot, 17 | 26) {
            let frame = owned.allocate_frame().ok_or("SIMD state")?;
            let area = direct(frame);
            // SAFETY: exclusive, page-aligned frame. Only the initial control
            // words are nonzero. FXSAVE64 writes only after dispatch.
            unsafe {
                let bytes = area.as_mut_ptr::<u8>();
                bytes.write_bytes(0, PAGE as usize);
                bytes.cast::<u16>().write(0x37f);
                bytes.add(24).cast::<u32>().write(0x1f80);
            }
            area.as_u64()
        } else {
            0
        };
        Ok(Space {
            fx,
            input: input_base,
            #[cfg(feature = "internet")]
            output,
            #[cfg(feature = "internet")]
            surface,
            root,
            ip,
            stack,
            pages: core::mem::take(&mut owned.pages),
        })
    }
}
