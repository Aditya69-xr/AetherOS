use super::{Broker, Result};
use super::{Nic, Socket};
use crate::arch::x86_64::isolation::tls::{Event, Process};
use alloc::vec::Vec;
use core::fmt::Write;
use zeroize::{Zeroize, Zeroizing};

pub struct Session {
    args: Zeroizing<Vec<u8>>,
    worker: Option<Process>,
    pending: Option<Event>,
    ack: Option<usize>,
    sent: usize,
    start: u64,
    clock_read: bool,
    pub response: Vec<u8>,
}
impl Session {
    #[cfg(feature = "cancel-lab")]
    pub fn waiting_for_peer(&self) -> bool {
        matches!(self.pending, Some(Event::Read(_))) && self.response.is_empty()
    }
    pub fn new(url: &str, mode: u8, time: u64) -> Result<Self> {
        let len = 1 + url.len();
        if url.len() > 96 || mode > 2 {
            return Err("LIMIT");
        }
        let mut args = Zeroizing::new(Vec::with_capacity(len));
        args.push(mode);
        args.extend_from_slice(url.as_bytes());
        Ok(Self {
            args,
            worker: None,
            pending: None,
            ack: None,
            sent: 0,
            start: time,
            clock_read: false,
            response: Vec::with_capacity(32600),
        })
    }
    pub fn close(&mut self, broker: &mut Broker<'_>) {
        if let Some(w) = self.worker.take() {
            let status = if w.reap(broker.memory) {
                "TLS_REAP_OK\n"
            } else {
                "TLS_FRAME_DELTA\n"
            };
            let _ = super::Serial.write_str(status);
        }
    }
    pub fn poll(
        &mut self,
        s: &mut Socket,
        dev: &mut Nic,
        broker: &mut Broker<'_>,
        clock: &mut super::http::ClockGuard,
    ) -> Result<bool> {
        if self.worker.is_none() {
            self.worker = Some(Process::spawn(
                broker.memory,
                broker.offset,
                broker.selectors,
                &self.args,
            )?);
            self.args.zeroize();
        }
        let w = self.worker.as_mut().ok_or("TLS_START")?;
        for _ in 0..24 {
            let event = match self.pending.take() {
                Some(e) => e,
                None => w.resume(self.ack.take())?,
            };
            match event {
                Event::Read(n) => {
                    let got = s.read(dev, &mut w.mailbox()[..n])?;
                    if got == 0 {
                        if s.eof() {
                            return Ok(true);
                        }
                        self.pending = Some(event);
                        break;
                    }
                    self.ack = Some(got);
                }
                Event::Send(n) => {
                    self.sent += s.send(dev, &w.mailbox()[self.sent..n])?;
                    if self.sent < n {
                        self.pending = Some(event);
                        break;
                    }
                    self.sent = 0;
                    self.ack = Some(n);
                }
                Event::Clock => {
                    let utc = clock
                        .exchange_time(
                            crate::arch::x86_64::rtc::read(),
                            super::devices::ticks(),
                            self.start,
                        )
                        .ok_or("CLOCK")?;
                    self.clock_read = true;
                    self.ack = Some(utc as usize);
                }
                Event::Plain(n) => {
                    if !self.clock_read {
                        return Err("TLS_CLOCK");
                    }
                    if self.response.len() + n > 32600 {
                        return Err("LIMIT");
                    }
                    self.response.extend_from_slice(&w.mailbox()[..n]);
                    self.ack = Some(n);
                }
                Event::Yield => break,
                Event::Closed => return Ok(true),
            }
        }
        Ok(false)
    }
}
impl Drop for Session {
    fn drop(&mut self) {
        self.response.zeroize()
    }
}
