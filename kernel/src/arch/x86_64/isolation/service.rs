use super::*;
use x86_64::instructions::interrupts::without_interrupts;
pub struct Process {
    pub(super) task: Task,
    pub(super) offset: u64,
    pub(super) remaining: u16,
    allocated: usize,
}
impl Process {
    pub(super) fn launch(
        memory: &mut Memory,
        offset: u64,
        selectors: (u16, u16),
        input: &[u8],
        pid: u64,
        image: &[u8],
        remaining: u16,
    ) -> Result<Self, &'static str> {
        let free = memory.free();
        let space = without_interrupts(|| memory.load(offset, pid - 1, image, input))?;
        let mut context = Context {
            ip: space.ip,
            sp: space.stack - 8,
            cs: selectors.0.into(),
            ss: selectors.1.into(),
            flags: 0x202,
            di: space.input,
            ..Context::default()
        };
        context.remaining[0] = input.len() as u64;
        // Track the allocation delta, since independent foreground clients
        // may be retired in a different order than they were launched.
        let allocated = free.checked_sub(memory.free()).expect("frame allocation");
        Ok(Self {
            task: Task {
                space,
                context,
                pid,
                slices: 0,
            },
            offset,
            remaining,
            allocated,
        })
    }
    pub fn mailbox(&mut self) -> &mut [u8; 4096] {
        let frame = self.task.space.output.expect("service mailbox");
        let addr = VirtAddr::new(self.offset) + frame.start_address().as_u64();
        // SAFETY: stopped worker, one exclusive frame owned by this process.
        // The mutable borrow ends before the next dispatch or release.
        unsafe { &mut *addr.as_mut_ptr() }
    }
    pub fn reap(self, memory: &mut Memory) -> bool {
        let before = memory.free();
        memory
            .reap(self.offset, self.task.space)
            .unwrap_or_else(|s| crate::fail(s));
        memory.free().checked_sub(before) == Some(self.allocated)
    }
}
