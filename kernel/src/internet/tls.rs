use super::{http, Broker, Result};
use crate::arch::x86_64::isolation::tls::{Event, Process};
use alloc::{string::String, vec::Vec};
use core::fmt::Write;
use smoltcp::socket::tcp;
use zeroize::{Zeroize, Zeroizing};

pub struct Session {
    args: Zeroizing<Vec<u8>>,
    worker: Option<Process>,
    pending: Option<Event>,
    ack: Option<usize>,
    sent: usize,
    pub response: Vec<u8>,
}
impl Session {
    pub fn new(host: &str, request: String) -> Result<Self> {
        let request = Zeroizing::new(request);
        let time = http::epoch(crate::arch::x86_64::rtc::read().ok_or("CLOCK")?).ok_or("CLOCK")?;
        let len = 9 + host.len() + request.len();
        if len > 4096 || host.len() > 255 {
            return Err("LIMIT");
        }
        let mut args = Zeroizing::new(Vec::with_capacity(len));
        args.extend_from_slice(&time.to_le_bytes());
        args.push(host.len() as u8);
        args.extend_from_slice(host.as_bytes());
        args.extend_from_slice(request.as_bytes());
        Ok(Self {
            args,
            worker: None,
            pending: None,
            ack: None,
            sent: 0,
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
    pub fn poll(&mut self, s: &mut tcp::Socket<'_>, broker: &mut Broker<'_>) -> Result<bool> {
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
                    if !s.can_recv() {
                        if s.state() == tcp::State::CloseWait {
                            return Ok(true);
                        }
                        self.pending = Some(event);
                        break;
                    }
                    let got = s.recv_slice(&mut w.mailbox()[..n]).map_err(|_| "RECV")?;
                    if got == 0 {
                        return Err("EOF");
                    }
                    self.ack = Some(got);
                }
                Event::Send(n) => {
                    if s.can_send() {
                        self.sent += s
                            .send_slice(&w.mailbox()[self.sent..n])
                            .map_err(|_| "SEND")?;
                    }
                    if self.sent < n {
                        self.pending = Some(event);
                        break;
                    }
                    self.sent = 0;
                    self.ack = Some(n);
                }
                Event::Plain(n) => {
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
