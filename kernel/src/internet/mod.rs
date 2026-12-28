//! Opt-in VirtualBox NAT guest. All public requests originate here.
mod http;
mod tls;
use super::{devices, nic::Nic, Serial};
use crate::arch::x86_64::isolation::net::Socket;
use alloc::string::String;
use core::fmt::Write;
#[derive(Clone)]
struct Site {
    url: zeroize::Zeroizing<String>,
    host: String,
}
type Result<T> = core::result::Result<T, &'static str>;

pub struct Broker<'a> {
    pub memory: &'a mut crate::arch::x86_64::memory::Memory,
    pub offset: u64,
    pub selectors: (u16, u16),
}
impl Broker<'_> {
    fn authorize(&mut self, url: String) -> Option<Site> {
        let url = zeroize::Zeroizing::new(url);
        if url.len() > 96 {
            return None;
        }
        let mut data = zeroize::Zeroizing::new([0u8; 97]);
        data[0] = 6;
        data[1..=url.len()].copy_from_slice(url.as_bytes());
        let mut out = zeroize::Zeroizing::new([0; 4096]);
        let n = self.parse(&data[..1 + url.len()], &mut out)?;
        // The process may approve or reject, but cannot substitute a host.
        let host = url.strip_prefix("https://")?.split('/').next()?;
        if n == 0 || host.as_bytes() != &out[..n] {
            return None;
        }
        Some(Site {
            host: host.into(),
            url,
        })
    }
    fn parse(&mut self, data: &[u8], out: &mut [u8; 4096]) -> Option<usize> {
        use crate::arch::x86_64::isolation;
        let n = isolation::parse_web(self.memory, self.offset, self.selectors, data, out)?;
        if matches!(data[0], 2 | 3) && n != 0 {
            let text = core::str::from_utf8(&out[..n]).ok()?;
            if !isolation::document(self.memory, self.offset, self.selectors, text, false) {
                return None;
            }
        }
        Some(n)
    }
}
struct Exchange {
    site: Site,
    lookup: bool,
    tls: tls::Session,
    socket: Socket,
    deadline: u64,
    id: u32,
    last: usize,
}
pub struct Reader {
    dev: Nic,
    active: Option<Exchange>,
    ready: bool,
    google: bool,
}
fn random() -> Result<u64> {
    let mut b = [0; 8];
    getrandom::fill(&mut b).map_err(|_| "ENTROPY")?;
    Ok(u64::from_le_bytes(b))
}
impl Reader {
    pub fn new(dev: Nic) -> Self {
        let ready = random().is_ok();
        if !ready {
            let _ = Serial.write_str("NET_DISABLED ENTROPY\n");
        }
        Self {
            dev,
            active: None,
            ready,
            google: false,
        }
    }
    fn connect(
        &mut self,
        broker: &mut Broker<'_>,
        site: Site,
        id: u32,
        ip: Option<[u8; 4]>,
    ) -> Result<()> {
        if !self.ready {
            return Err("ENTROPY");
        }
        let mode = if ip.is_some() {
            0
        } else {
            1 + u8::from(self.google)
        };
        let tls = tls::Session::new(&site.url, mode)?;
        let flow = gx_net::Flow {
            mac: self.dev.mac,
            remote: ip.unwrap_or(if self.google { [8; 4] } else { [1; 4] }),
            port: 49152 + (random()? % 16384) as u16,
        };
        let socket = Socket::open(
            broker.memory,
            broker.offset,
            broker.selectors,
            flow,
            random()?,
        )?;
        self.active = Some(Exchange {
            socket,
            site,
            id,
            lookup: ip.is_none(),
            tls,
            deadline: devices::ticks() + 1800,
            last: 0,
        });
        Ok(())
    }
    fn stop(&mut self, broker: &mut Broker<'_>) {
        if let Some(mut ex) = self.active.take() {
            ex.tls.close(broker);
            let status = if ex.socket.close(&mut self.dev, broker.memory) {
                "TCP_REAP_OK\n"
            } else {
                "TCP_FRAME_DELTA\n"
            };
            let _ = Serial.write_str(status);
        }
    }
    fn step(&mut self, broker: &mut Broker<'_>) -> Result<Option<String>> {
        let now = devices::ticks();
        let ex = self.active.as_mut().ok_or("EMPTY")?;
        if now >= ex.deadline {
            return Err("TIMEOUT");
        }
        if ex.socket.poll(&mut self.dev, now)? {
            let end = ex.tls.poll(&mut ex.socket, &mut self.dev, broker)?;
            if ex.last != ex.tls.response.len() {
                ex.last = ex.tls.response.len();
                let mode = if ex.lookup && self.google {
                    4
                } else {
                    2 * u8::from(!ex.lookup)
                } + u8::from(ex.site.host == "www.youtube.com");
                let mut frame = zeroize::Zeroizing::new(alloc::vec::Vec::with_capacity(
                    2 + ex.site.host.len() + ex.tls.response.len(),
                ));
                frame.push(mode);
                frame.push(ex.site.host.len() as u8);
                frame.extend_from_slice(ex.site.host.as_bytes());
                frame.extend_from_slice(&ex.tls.response);
                let mut out = zeroize::Zeroizing::new([0; 4096]);
                let n = broker.parse(&frame, &mut out).ok_or("PARSER")?;
                if n > 0 {
                    if !ex.lookup {
                        let text = core::str::from_utf8(&out[..n]).map_err(|_| "UTF8")?;
                        return Ok(Some(text.into()));
                    }
                    let ip = crate::internet::http::public(&out[..n]).ok_or("ADDRESS")?;
                    let (site, id) = (ex.site.clone(), ex.id);
                    self.stop(broker);
                    self.connect(broker, site, id, Some(ip))?;
                    let _ = Serial.write_str("DOH_OK\n");
                    return Ok(None);
                }
            }
            if end {
                return Err("SHORT");
            }
        }

        Ok(None)
    }
    pub fn poll(&mut self, desk: &mut desktop::Desktop, broker: &mut Broker<'_>) {
        let id = if let Some(ex) = &self.active {
            if !desk.awaiting(ex.id) {
                self.stop(broker);
                desk.network_status("Idle");
                return;
            }
            ex.id
        } else {
            let Some((id, url)) = desk.take_request() else {
                return;
            };
            let Some(site) = broker.authorize(url) else {
                desk.network_status("Address blocked");
                desk.receive_page(id, "");
                return;
            };
            desk.network_status("Checking DNS over HTTPS");
            self.google = desk.google_doh();
            if let Err(e) = self.connect(broker, site, id, None) {
                desk.network_status(e);
                let _ = writeln!(Serial, "NET_ERROR {e}");
                desk.receive_page(id, "");
                return;
            }
            id
        };
        match self.step(broker) {
            Ok(None) => {
                if self.active.as_ref().is_some_and(|e| !e.lookup) {
                    desk.network_status("Connecting via TLS");
                }
                return;
            }
            Ok(Some(s)) => {
                desk.network_status("TLS 1.3 verified");
                desk.receive_page(id, &s);
                let _ = Serial.write_str("NATIVE_HTTPS_OK\n");
            }
            result => {
                desk.network_status(result.as_ref().err().copied().unwrap_or("DOCUMENT"));
                let _ = writeln!(Serial, "NET_ERROR {}", result.err().unwrap_or("DOCUMENT"));
                desk.receive_page(id, "")
            }
        }
        self.stop(broker)
    }
}
