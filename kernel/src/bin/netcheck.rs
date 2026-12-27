//! Test-only boot target for QEMU's isolated NE2000. No desktop, storage,
//! general-purpose networking or interrupt handlers in this image.
#![no_std]
#![no_main]
use bootloader_api::{entry_point, BootInfo};
use x86_64::instructions::port::Port;
const CONFIG: bootloader_api::BootloaderConfig = {
    let mut c = bootloader_api::BootloaderConfig::new_default();
    c.kernel_stack_size = 512 * 1024;
    c
};
entry_point!(boot, config = &CONFIG);

const MAC: [u8; 6] = [0x52, 0x54, 0, 0x12, 0x34, 0x56];
const LOCAL: [u8; 4] = [10, 0, 2, 15];
const ROUTER: [u8; 4] = [10, 0, 2, 2];
fn put(reg: u16, value: u8) {
    // SAFETY: exclusive access to the fixed ISA adapter in the test VM.
    unsafe { Port::<u8>::new(0x300 + reg).write(value) }
}
fn get(reg: u16) -> u8 {
    // SAFETY: same fixed ISA adapter. No competing interrupt handler.
    unsafe { Port::<u8>::new(0x300 + reg).read() }
}
fn finish(status: &str) -> ! {
    for b in status.bytes() {
        // SAFETY: the test harness supplies only debugcon and debug-exit here.
        unsafe { Port::<u8>::new(0xe9).write(b) }
    }
    unsafe { Port::<u32>::new(0xf4).write(1) }
    loop {
        x86_64::instructions::hlt()
    }
}
#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    finish("panic")
}

use smoltcp::{
    iface::{Config, Interface, SocketSet, SocketStorage},
    phy::{Device, DeviceCapabilities, RxToken, TxToken},
    socket::tcp,
    time::Instant,
    wire::{EthernetAddress, IpCidr, Ipv4Address},
};

const MTU: usize = 1514;
fn transfer(addr: u16, write: bool, frame: &mut [u8]) {
    put(0, 0x22);
    put(7, 0x40);
    for (reg, value) in (8..12).zip(
        addr.to_le_bytes()
            .into_iter()
            .chain((frame.len() as u16).to_le_bytes()),
    ) {
        put(reg, value)
    }
    put(0, if write { 0x12 } else { 0x0a });
    for b in frame {
        if write {
            put(16, *b)
        } else {
            *b = get(16)
        }
    }
    if get(7) & 0x40 == 0 {
        finish("transfer failed")
    }
}
struct Adapter {
    page: u8,
    buffer: [u8; MTU],
}
struct Rx<'a>(&'a [u8]);
struct Tx;
impl RxToken for Rx<'_> {
    fn consume<R, F: FnOnce(&[u8]) -> R>(self, f: F) -> R {
        f(self.0)
    }
}
impl TxToken for Tx {
    fn consume<R, F: FnOnce(&mut [u8]) -> R>(self, len: usize, f: F) -> R {
        let mut frame = [0; MTU];
        let result = f(&mut frame[..len]);
        let size = len.max(60);
        transfer(0x4000, true, &mut frame[..size]);
        put(4, 0x40);
        put(5, size as u8);
        put(6, (size >> 8) as u8);
        put(0, 0x26);
        if !(0..10000).any(|_| get(7) & 2 != 0) {
            finish("send failed")
        }
        put(7, 2);
        result
    }
}
impl Device for Adapter {
    type RxToken<'a> = Rx<'a>;
    type TxToken<'a> = Tx;
    fn capabilities(&self) -> DeviceCapabilities {
        let mut caps = DeviceCapabilities::default();
        caps.max_transmission_unit = MTU;
        caps
    }
    fn transmit(&mut self, _: Instant) -> Option<Tx> {
        Some(Tx)
    }
    fn receive(&mut self, _: Instant) -> Option<(Rx<'_>, Tx)> {
        put(0, 0x62);
        let cursor = get(7);
        put(0, 0x22);
        if cursor == self.page {
            return None;
        }
        let mut hdr = [0; 4];
        let start = u16::from(self.page) * 256;
        transfer(start, false, &mut hdr);
        let count = u16::from_le_bytes([hdr[2], hdr[3]]) as usize;
        let next = 0x46 + (usize::from(self.page - 0x46) + (count + 4).div_ceil(256)) % 0x3a;
        if hdr[0] & 1 == 0 || !(64..=MTU + 4).contains(&count) || hdr[1] as usize != next {
            finish("bad ring")
        }
        let frame = &mut self.buffer[..count - 4];
        let first = frame.len().min(0x8000 - start as usize - 4);
        transfer(start + 4, false, &mut frame[..first]);
        if first < frame.len() {
            transfer(0x4600, false, &mut frame[first..])
        }
        self.page = hdr[1];
        put(
            3,
            if self.page == 0x46 {
                0x7f
            } else {
                self.page - 1
            },
        );
        put(7, 1);
        Some((Rx(frame), Tx))
    }
}
fn boot(_: &'static mut BootInfo) -> ! {
    let reset = get(31);
    put(31, reset);
    if get(7) & 0x80 == 0 {
        finish("no adapter")
    }
    // Byte data port, receive ring 0x46..0x80. Mask IRQs and poll.
    for (reg, v) in [
        (0, 0x21),
        (14, 0x48),
        (10, 0),
        (11, 0),
        (12, 0x20),
        (13, 2),
        (1, 0x46),
        (2, 0x80),
        (3, 0x46),
        (7, 0xff),
        (15, 0),
        (0, 0x61),
        (7, 0x47),
    ] {
        put(reg, v)
    }
    for (i, b) in MAC.iter().enumerate() {
        put(1 + i as u16, *b)
    }
    put(0, 0x22);
    put(13, 0);
    put(12, 0);
    let mut dev = Adapter {
        page: 0x47,
        buffer: [0; MTU],
    };
    // Deterministic lab only. Never use this sequence seed on a public network.
    let config = Config::new(EthernetAddress(MAC).into());
    let mut iface = Interface::new(config, &mut dev, Instant::ZERO);
    iface.update_ip_addrs(|ips| {
        ips.push(IpCidr::new(Ipv4Address::from(LOCAL).into(), 24))
            .unwrap()
    });
    let mut slots = [SocketStorage::EMPTY];
    let mut sockets = SocketSet::new(&mut slots[..]);
    let mut rx = [0; 2048];
    let mut tx = [0; 512];
    let mut client = tcp::Socket::new(
        tcp::SocketBuffer::new(&mut rx[..]),
        tcp::SocketBuffer::new(&mut tx[..]),
    );
    client
        .connect(iface.context(), (Ipv4Address::from(ROUTER), 8043), 49500)
        .unwrap();
    let handle = sockets.add(client);
    let mut sent = false;
    let mut received = 0;
    // Synthetic ticks keep this fixture bounded without a timer interrupt.
    for tick in 0..500000i64 {
        iface.poll(Instant::from_millis(tick / 100), &mut dev, &mut sockets);
        let sock = sockets.get_mut::<tcp::Socket>(handle);
        if !sent && sock.can_send() {
            assert_eq!(sock.send_slice(b"AETHER/1").unwrap(), 8);
            sent = true;
        }
        if sock.can_recv() {
            let mut buf = [0; 512];
            let n = sock.recv_slice(&mut buf).unwrap();
            for &byte in &buf[..n] {
                if received >= 32768 || byte != (received % 251) as u8 {
                    finish("invalid data")
                }
                received += 1;
            }
        }
        if sock.state() == tcp::State::CloseWait && !sock.can_recv() {
            if !sent || received != 32768 {
                finish("short reply")
            }
            sock.close();
        }
        if sent && sock.state() == tcp::State::Closed && received == 32768 {
            finish("TCP_OK")
        }
    }
    finish("timeout")
}
