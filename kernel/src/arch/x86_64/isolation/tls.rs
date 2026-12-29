//! A connection owns one worker. Only the broker handles socket I/O.
use super::*;
use x86_64::instructions::interrupts::without_interrupts;

pub use super::service::Process;
#[derive(Clone, Copy)]
pub enum Event {
    Read(usize),
    Send(usize),
    Plain(usize),
    Clock,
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
        Self::launch(
            memory,
            offset,
            selectors,
            input,
            18,
            include_bytes!(env!("AETHER_TLS")),
            512,
        )
    }
    pub fn resume(&mut self, ack: Option<usize>) -> Result<Event, &'static str> {
        self.remaining = self.remaining.checked_sub(1).ok_or("TLS_LIMIT")?;
        if let Some(n) = ack {
            self.task.context.ax = n as u64
        }
        match without_interrupts(|| self.task.step())? {
            None => Ok(Event::Yield),
            Some(Exit::Service) => match (self.task.context.ax, self.task.context.di) {
                (21, 0) => Ok(Event::Clock),
                (9, n @ 1..=4096) => Ok(Event::Read(n as usize)),
                (10, n @ 1..=4096) => Ok(Event::Send(n as usize)),
                (11, n @ 1..=4096) => Ok(Event::Plain(n as usize)),
                _ => Err("TLS_IPC"),
            },
            Some(Exit::Code(0)) => Ok(Event::Closed),
            Some(Exit::Code(2)) => Err("CERT"),
            Some(Exit::Code(3)) => Err("TLS"),
            Some(Exit::Code(5)) => Err("TLS_TEST"),
            Some(Exit::Budget) => Err("TLS_CPU"),
            Some(Exit::Fault(..)) => Err("TLS_FAULT"),
            Some(Exit::Trap(_)) => Err("TLS_TRAP"),
            _ => Err("TLS_IPC"),
        }
    }
}
/// Check the real worker before the NIC starts. The host length exceeds
/// the supplied argument page contents. No I/O should be requested.
pub(super) fn check(
    memory: &mut Memory,
    offset: u64,
    selectors: (u16, u16),
) -> Result<(), &'static str> {
    for (byte, expected) in [(255, "TLS"), (254, "TLS_TEST")] {
        let mut p = Process::spawn(memory, offset, selectors, &[byte; 10])?;
        let clean = p.mailbox().iter().all(|&b| b == 0);
        p.mailbox().fill(0xa5);
        let rejected = loop {
            match p.resume(None) {
                Ok(Event::Yield) => continue,
                Err(e) if e == expected => break true,
                _ => break false,
            }
        };
        if !p.reap(memory) || !rejected || !clean {
            return Err("TLS process contract");
        }
    }
    Ok(())
}
