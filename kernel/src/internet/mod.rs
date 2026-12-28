//! Opt-in VirtualBox NAT guest. All public requests originate here.
mod http;
mod tls;
use super::{devices, nic::Nic, Serial};
use alloc::{string::String, vec};
use core::fmt::Write;
use http::Site;
use smoltcp::{
    iface::{Config, Interface, SocketHandle, SocketSet},
    socket::tcp,
    time::Instant,
    wire::{EthernetAddress, IpCidr, Ipv4Address},
};
type Result<T> = core::result::Result<T, &'static str>;

pub struct Broker<'a> {
    pub memory: &'a mut crate::arch::x86_64::memory::Memory,
    pub offset: u64,
    pub selectors: (u16, u16),
}
impl Broker<'_> {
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
    deadline: u64,
    id: u32,
    last: usize,
}
pub struct Reader {
    dev: Nic,
    iface: Interface,
    sockets: SocketSet<'static>,
    handle: Option<SocketHandle>,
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
    pub fn new(mut dev: Nic) -> Self {
        let mut config = Config::new(EthernetAddress(dev.mac).into());
        let seed = random();
        let ready = seed.is_ok();
        config.random_seed = seed.unwrap_or(0);
        if !ready {
            let _ = Serial.write_str("NET_DISABLED ENTROPY\n");
        }
        let mut iface = Interface::new(config, &mut dev, Instant::ZERO);
        iface.update_ip_addrs(|ips| {
            ips.push(IpCidr::new(Ipv4Address::new(10, 0, 2, 15).into(), 24))
                .unwrap()
        });
        iface
            .routes_mut()
            .add_default_ipv4_route(Ipv4Address::new(10, 0, 2, 2))
            .unwrap();
        Self {
            dev,
            iface,
            sockets: SocketSet::new(vec![]),
            handle: None,
            active: None,
            ready,
            google: false,
        }
    }
    fn connect(&mut self, site: Site, id: u32, ip: Option<[u8; 4]>) -> Result<()> {
        if !self.ready {
            return Err("ENTROPY");
        }
        let endpoint = if ip.is_none() {
            site.dns(self.google)
        } else {
            site.clone()
        };
        let tls = tls::Session::new(&endpoint.host, endpoint.request())?;
        let mut s = tcp::Socket::new(
            tcp::SocketBuffer::new(vec![0; 32768]),
            tcp::SocketBuffer::new(vec![0; 8192]),
        );
        let addr = Ipv4Address::from(ip.unwrap_or(if self.google {
            [8, 8, 8, 8]
        } else {
            [1, 1, 1, 1]
        }));
        s.connect(
            self.iface.context(),
            (addr, 443),
            49152 + (random()? % 16384) as u16,
        )
        .map_err(|_| "CONNECT")?;
        self.handle = Some(self.sockets.add(s));
        self.active = Some(Exchange {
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
        if let Some(ex) = self.active.as_mut() {
            ex.tls.close(broker)
        }
        if let Some(h) = self.handle.take() {
            self.sockets.get_mut::<tcp::Socket>(h).abort();
            self.iface.poll_egress(
                Instant::from_millis((devices::ticks() * 10) as i64),
                &mut self.dev,
                &mut self.sockets,
            );
            self.sockets.remove(h);
        }
        self.active = None;
    }
    fn step(&mut self, broker: &mut Broker<'_>) -> Result<Option<String>> {
        let now = devices::ticks();
        let ex = self.active.as_mut().ok_or("EMPTY")?;
        if now >= ex.deadline {
            return Err("TIMEOUT");
        }
        let stamp = Instant::from_millis((now * 10) as i64);
        self.iface.poll_maintenance(stamp);
        for _ in 0..8 {
            self.iface
                .poll_ingress_single(stamp, &mut self.dev, &mut self.sockets);
        }
        let s = self
            .sockets
            .get_mut::<tcp::Socket>(self.handle.ok_or("NO_SOCKET")?);
        if s.state() == tcp::State::Closed {
            return Err("CLOSED");
        }
        if matches!(s.state(), tcp::State::Established | tcp::State::CloseWait) {
            let end = ex.tls.poll(s, broker)?;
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
                    self.connect(site, id, Some(ip))?;
                    let _ = Serial.write_str("DOH_OK\n");
                    return Ok(None);
                }
            }
            if end {
                return Err("SHORT");
            }
        }
        self.iface
            .poll_egress(stamp, &mut self.dev, &mut self.sockets);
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
            let Some(site) = Site::parse(&url) else {
                desk.network_status("Address blocked");
                desk.receive_page(id, "");
                return;
            };
            desk.network_status("Checking DNS over HTTPS");
            self.google = desk.google_doh();
            if let Err(e) = self.connect(site, id, None) {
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
