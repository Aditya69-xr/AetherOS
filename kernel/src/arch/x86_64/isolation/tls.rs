//! A connection owns one worker. Only the broker handles socket I/O.
use super::*;
use x86_64::instructions::interrupts::without_interrupts;

pub struct Process {
    task: Task,
    offset: u64,
    remaining: u16,
    free: usize,
}
#[derive(Clone, Copy)]
pub enum Event {
    Read(usize),
    Send(usize),
    Plain(usize),
    Closed,
    Yield,
}

impl Process {
    pub fn spawn(
        memory: &mut Memory,
        offset: u64,
        selectors: (u16, u16),
        input: &[u8],
    ) -> Result<Self, &'static str> {
        let free = memory.free();
        let space = without_interrupts(|| {
            memory.load(offset, 17, include_bytes!(env!("AETHER_TLS")), input)
        })?;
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
        Ok(Self {
            task: Task {
                space,
                context,
                pid: 18,
                slices: 0,
            },
            offset,
            remaining: 512,
            free,
        })
    }
    pub fn resume(&mut self, ack: Option<usize>) -> Result<Event, &'static str> {
        self.remaining = self.remaining.checked_sub(1).ok_or("TLS_LIMIT")?;
        if let Some(n) = ack {
            self.task.context.ax = n as u64
        }
        match without_interrupts(|| self.task.step())? {
            None => Ok(Event::Yield),
            Some(Exit::Service) => match (self.task.context.ax, self.task.context.di) {
                (9, n @ 1..=4096) => Ok(Event::Read(n as usize)),
                (10, n @ 1..=4096) => Ok(Event::Send(n as usize)),
                (11, n @ 1..=4096) => Ok(Event::Plain(n as usize)),
                _ => Err("TLS_IPC"),
            },
            Some(Exit::Code(0)) => Ok(Event::Closed),
            Some(Exit::Code(2)) => Err("CERT"),
            Some(Exit::Code(3)) => Err("TLS"),
            Some(Exit::Budget) => Err("TLS_CPU"),
            Some(Exit::Fault(..)) => Err("TLS_FAULT"),
            Some(Exit::Trap(_)) => Err("TLS_TRAP"),
            _ => Err("TLS_IPC"),
        }
    }
    pub fn mailbox(&mut self) -> &mut [u8; 4096] {
        let frame = self.task.space.output.expect("TLS mailbox");
        let addr = VirtAddr::new(self.offset) + frame.start_address().as_u64();
        // SAFETY: stopped worker, one exclusive frame owned by this process.
        // The mutable borrow ends before the next dispatch or release.
        unsafe { &mut *addr.as_mut_ptr() }
    }
    pub fn reap(self, memory: &mut Memory) -> bool {
        memory
            .reap(self.offset, self.task.space)
            .unwrap_or_else(|s| crate::fail(s));
        memory.free() == self.free
    }
}

/// Check the real worker before the NIC starts. The host length exceeds
/// the supplied argument page contents. No I/O should be requested.
pub(super) fn check(
    memory: &mut Memory,
    offset: u64,
    selectors: (u16, u16),
) -> Result<(), &'static str> {
    for _ in 0..2 {
        let mut p = Process::spawn(memory, offset, selectors, &[255; 10])?;
        let clean = p.mailbox().iter().all(|&b| b == 0);
        p.mailbox().fill(0xa5);
        let rejected = loop {
            match p.resume(None) {
                Ok(Event::Yield) => continue,
                Err("TLS") => break true,
                _ => break false,
            }
        };
        if !p.reap(memory) || !rejected || !clean {
            return Err("TLS process contract");
        }
    }
    Ok(())
}
