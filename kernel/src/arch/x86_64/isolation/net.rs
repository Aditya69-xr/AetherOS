//! Synchronous RPC to a disposable TCP process. Only a tick, abort or send
//! may emit a frame. An error invalidates the session until it is reaped.
use super::{service::Process, Exit, Memory};
use crate::nic::Nic;
use gx_net::Flow;
use smoltcp::{
    phy::{Device, RxToken, TxToken},
    time::Instant,
};
use x86_64::instructions::interrupts::without_interrupts;
type Result<T> = core::result::Result<T, &'static str>;

pub struct Socket {
    worker: Process,
    flow: Flow,
    valid: bool,
    closed: bool,
}
impl Socket {
    pub fn open(
        memory: &mut Memory,
        offset: u64,
        selectors: (u16, u16),
        flow: Flow,
        seed: u64,
    ) -> Result<Self> {
        let mut args = [0; 20];
        args[..6].copy_from_slice(&flow.mac);
        args[6..10].copy_from_slice(&flow.remote);
        args[10..12].copy_from_slice(&flow.port.to_be_bytes());
        args[12..].copy_from_slice(&seed.to_le_bytes());
        let worker = Process::launch(
            memory,
            offset,
            selectors,
            &args,
            19,
            include_bytes!(env!("AETHER_NET")),
            32768,
        )?;
        Ok(Self {
            worker,
            flow,
            valid: false,
            closed: false,
        })
    }
    fn exchange(&mut self, dev: &mut impl Device, cmd: usize) -> Result<usize> {
        self.valid = false;
        let p = &mut self.worker;
        if cmd != 0 {
            p.task.context.ax = cmd as u64
        }
        for _ in 0..48 {
            p.remaining = p.remaining.checked_sub(1).ok_or("TCP_LIMIT")?;
            match without_interrupts(|| p.task.step())? {
                None => continue,
                Some(Exit::Service) => (),
                Some(Exit::Budget) => return Err("TCP_CPU"),
                _ => return Err("TCP_FAULT"),
            }
            let op = p.task.context.ax;
            let n = p.task.context.di as usize;
            let page = p.mailbox();
            let reply = match (op, n) {
                (14, _) => {
                    self.valid = true;
                    return Ok(n);
                }
                (12, 0) if cmd & 255 == 1 => {
                    let mut got = 0;
                    for _ in 0..8 {
                        let Some((rx, _)) = dev.receive(Instant::ZERO) else {
                            break;
                        };
                        got = rx.consume(|frame| {
                            if !self.flow.permits(frame, false) {
                                return 0;
                            }
                            page[..frame.len()].copy_from_slice(frame);
                            frame.len()
                        });
                        if got != 0 {
                            break;
                        }
                    }
                    got
                }
                (13, 42..=1514) if matches!(cmd & 255, 1 | 2 | 4) => {
                    let frame = &page[..n];
                    if !self.flow.permits(frame, true) || (cmd == 4 && !self.flow.reset_only(frame))
                    {
                        return Err("TCP_POLICY");
                    }
                    dev.transmit(Instant::ZERO)
                        .ok_or("TCP_DEVICE")?
                        .consume(n, |dst| dst.copy_from_slice(frame));
                    n
                }
                _ => return Err("TCP_IPC"),
            };
            p.task.context.ax = reply as u64;
        }
        Err("TCP_BUDGET")
    }
    pub fn poll(&mut self, dev: &mut Nic, ticks: u64) -> Result<bool> {
        if !self.valid && self.exchange(dev, 0)? != 0 {
            return Err("TCP_START");
        }
        match self.exchange(dev, ((ticks as usize * 10) << 8) | 1)? {
            0 => Ok(false),
            state @ 1..=2 => {
                self.closed = state == 2;
                Ok(true)
            }
            _ => Err("CLOSED"),
        }
    }
    pub fn read(&mut self, dev: &mut Nic, dst: &mut [u8]) -> Result<usize> {
        let n = self.exchange(dev, (dst.len() << 8) | 3)?;
        if n > dst.len() || n > 4096 {
            return Err("TCP_READ");
        }
        dst[..n].copy_from_slice(&self.worker.mailbox()[..n]);
        Ok(n)
    }
    pub fn eof(&self) -> bool {
        self.closed
    }
    pub fn send(&mut self, dev: &mut Nic, src: &[u8]) -> Result<usize> {
        if src.len() > 4096 {
            return Err("TCP_BUFFER");
        }
        self.worker.mailbox()[..src.len()].copy_from_slice(src);
        let n = self.exchange(dev, (src.len() << 8) | 2)?;
        if n > src.len() {
            return Err("TCP_WRITE");
        }
        Ok(n)
    }
    // Revocation takes the worker away without another dispatch or a NIC handle.
    pub fn revoke(self, memory: &mut Memory) -> bool {
        self.worker.reap(memory)
    }
    pub fn close(mut self, dev: &mut Nic, memory: &mut Memory) -> bool {
        if self.valid {
            let _ = self.exchange(dev, 4);
        }
        self.worker.reap(memory)
    }
}
// Boot acceptance uses a memory-only device. No traffic can reach the NIC.
struct Sink(usize);
struct Discard<'a>(&'a mut usize);
impl TxToken for Discard<'_> {
    fn consume<R, F: FnOnce(&mut [u8]) -> R>(self, n: usize, f: F) -> R {
        *self.0 += 1;
        f(&mut [0; 1514][..n])
    }
}
impl RxToken for Sink {
    fn consume<R, F: FnOnce(&[u8]) -> R>(self, f: F) -> R {
        f(&[])
    }
}
impl Device for Sink {
    type RxToken<'a> = Sink;
    type TxToken<'a> = Discard<'a>;
    fn capabilities(&self) -> smoltcp::phy::DeviceCapabilities {
        Default::default()
    }
    fn transmit(&mut self, _: Instant) -> Option<Discard<'_>> {
        Some(Discard(&mut self.0))
    }
    fn receive(&mut self, _: Instant) -> Option<(Sink, Discard<'_>)> {
        None
    }
}
pub(super) fn check(memory: &mut Memory, offset: u64, selectors: (u16, u16)) -> Result<()> {
    let mut sink = Sink(0);
    for i in 0..2 {
        let flow = Flow {
            mac: [82, 84, 0, 18, 52, 86],
            remote: [192, 0, 2, 1],
            port: 50000,
        };
        let mut s = Socket::open(memory, offset, selectors, flow, 1)?;
        let clean = s.worker.mailbox().iter().all(|&b| b == 0);
        let ready = s.exchange(&mut sink, 0) == Ok(0);
        // Force a worker panic with an invalid command. The second worker
        // must still start and issue exactly one permitted gateway request.
        let ok = if i == 0 {
            s.exchange(&mut sink, 255) == Err("TCP_FAULT")
        } else {
            s.exchange(&mut sink, 1) == Ok(0) && sink.0 == 1
        };
        if !s.worker.reap(memory) || !clean || !ready || !ok {
            return Err("TCP process contract");
        }
    }
    Ok(())
}
