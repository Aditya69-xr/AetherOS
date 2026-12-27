//! Explicit lab guest only. One destination, one fixed request, no DNS,
//! route to the public internet, address forwarding or serial fallback.
use super::{devices, nic::Nic, Serial};
use alloc::boxed::Box;
use core::fmt::Write;
use smoltcp::{
    iface::{Config, Interface, SocketHandle, SocketSet, SocketStorage},
    socket::tcp,
    time::Instant,
    wire::{EthernetAddress, IpCidr, Ipv4Address},
};
const REQUEST: &[u8] = b"GET aether://lab\n";
pub struct Reader {
    dev: Nic,
    iface: Interface,
    sockets: SocketSet<'static>,
    handle: SocketHandle,
    pending: Option<(u32, u64)>,
    sent: usize,
    received: usize,
    data: [u8; 5820],
    port: u16,
    closing: bool,
}
impl Reader {
    pub fn new(mut dev: Nic) -> Self {
        let cfg = Config::new(EthernetAddress(dev.mac).into());
        let mut iface = Interface::new(cfg, &mut dev, Instant::ZERO);
        iface.update_ip_addrs(|ips| {
            ips.push(IpCidr::new(Ipv4Address::new(10, 0, 2, 15).into(), 24))
                .unwrap()
        });
        // Fixed boot-lifetime socket. No per-poll buffer allocations.
        let slots = Box::leak(Box::new([SocketStorage::EMPTY]));
        let mut sockets = SocketSet::new(&mut slots[..]);
        let rx = Box::leak(Box::new([0; 4096]));
        let tx = Box::leak(Box::new([0; 128]));
        let handle = sockets.add(tcp::Socket::new(
            tcp::SocketBuffer::new(&mut rx[..]),
            tcp::SocketBuffer::new(&mut tx[..]),
        ));
        Self {
            dev,
            iface,
            sockets,
            handle,
            pending: None,
            sent: 0,
            received: 0,
            data: [0; 5820],
            port: 49499,
            closing: false,
        }
    }
    pub fn poll(&mut self, desk: &mut desktop::Desktop, mut validate: impl FnMut(&str) -> bool) {
        let now = devices::ticks();
        if self.pending.is_none() {
            let Some((id, url)) = desk.take_request() else {
                return;
            };
            if self.port == u16::MAX || url != desktop::LAB_URL {
                desk.receive_page(id, "");
                return;
            }
            self.sent = 0;
            self.received = 0;
            self.closing = false;
            self.port += 1;
            let sock = self.sockets.get_mut::<tcp::Socket>(self.handle);
            if sock
                .connect(
                    self.iface.context(),
                    (Ipv4Address::new(10, 0, 2, 2), 8043),
                    self.port,
                )
                .is_err()
            {
                desk.receive_page(id, "");
                return;
            }
            self.pending = Some((id, now + 1200));
        }
        let Some((id, deadline)) = self.pending else {
            return;
        };
        let stamp = Instant::from_millis((now * 10) as i64);
        // Bound work per desktop pass even if a peer floods the switch.
        self.iface.poll_maintenance(stamp);
        self.iface
            .poll_ingress_single(stamp, &mut self.dev, &mut self.sockets);
        let sock = self.sockets.get_mut::<tcp::Socket>(self.handle);
        let mut bad = now >= deadline;
        if sock.can_send() && self.sent < REQUEST.len() {
            match sock.send_slice(&REQUEST[self.sent..]) {
                Ok(n) => self.sent += n,
                Err(_) => bad = true,
            }
        }
        if sock.can_recv() {
            match sock.recv_slice(&mut self.data[self.received..]) {
                Ok(n) => self.received += n,
                Err(_) => bad = true,
            }
            bad |= self.received == self.data.len();
        }
        if !bad && sock.state() == tcp::State::CloseWait && !sock.can_recv() {
            self.closing = true;
            sock.close();
        }
        if bad || sock.state() == tcp::State::Closed {
            if bad {
                sock.abort()
            }
            let text = if bad || !self.closing || self.sent != REQUEST.len() {
                ""
            } else {
                core::str::from_utf8(&self.data[..self.received]).unwrap_or("")
            };
            desk.receive_page(id, if validate(text) { text } else { "" });
            self.data.fill(0);
            self.pending = None;
            let _ = Serial.write_str("LAB_FINISHED\n");
        }
        self.iface
            .poll_egress(stamp, &mut self.dev, &mut self.sockets);
    }
}
