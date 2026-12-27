//! Bare-metal, two-guest VirtualBox TCP integration check. No default route.
#![no_std]
#![no_main]
#[path = "pcnetcheck/nic.rs"]
mod nic;
use bootloader_api::{entry_point, BootInfo};
use smoltcp::{
    iface::{Config, Interface, SocketSet, SocketStorage},
    socket::tcp,
    time::Instant,
    wire::{EthernetAddress, IpCidr, Ipv4Address},
};
use x86_64::instructions::port::Port;

const CLIENT: [u8; 6] = [0x52, 0x54, 0, 0x12, 0x34, 0x56];
const SERVER: [u8; 6] = [0x52, 0x55, 10, 0, 2, 2];
const CONFIG: bootloader_api::BootloaderConfig = {
    let mut c = bootloader_api::BootloaderConfig::new_default();
    c.kernel_stack_size = 512 * 1024;
    c.mappings.physical_memory = Some(bootloader_api::config::Mapping::Dynamic);
    c
};
entry_point!(boot, config = &CONFIG);
fn log(s: &str) {
    for byte in s.bytes().chain([10]) {
        // SAFETY: exclusive COM1 in this disposable guest.
        unsafe {
            if !(0..10000).any(|_| Port::<u8>::new(0x3fd).read() & 32 != 0) {
                return;
            }
            Port::new(0x3f8).write(byte);
        }
    }
}
fn fail(s: &str) -> ! {
    log(s);
    loop {
        x86_64::instructions::hlt()
    }
}
#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    fail("PANIC")
}
fn boot(info: &'static mut BootInfo) -> ! {
    for (reg, v) in [(1, 0u8), (3, 128), (0, 1), (1, 0), (3, 3), (2, 199), (4, 3)] {
        // SAFETY: fixed test UART only.
        unsafe { Port::new(0x3f8 + reg).write(v) }
    }
    log("BOOT");
    let mut dev = nic::Nic::start(info);
    let server = dev.mac == SERVER;
    if cfg!(feature = "native-reader") && !server {
        fail("SERVER_ONLY")
    }
    let cfg = Config::new(EthernetAddress(dev.mac).into());
    let mut iface = Interface::new(cfg, &mut dev, Instant::ZERO);
    let ip = Ipv4Address::new(10, 0, 2, if server { 2 } else { 15 });
    iface.update_ip_addrs(|ips| ips.push(IpCidr::new(ip.into(), 24)).unwrap());
    let mut slots = [SocketStorage::EMPTY];
    let mut sockets = SocketSet::new(&mut slots[..]);
    let mut rx = [0; 4096];
    let mut tx = [0; 4096];
    let mut sock = tcp::Socket::new(
        tcp::SocketBuffer::new(&mut rx[..]),
        tcp::SocketBuffer::new(&mut tx[..]),
    );
    if server {
        sock.listen(8043).unwrap()
    } else {
        sock.connect(
            iface.context(),
            (Ipv4Address::new(10, 0, 2, 2), 8043),
            49500,
        )
        .unwrap()
    }
    let handle = sockets.add(sock);
    log("READY");
    let mut sent = 0;
    let mut got = 0;
    const REQUEST: &[u8] = if cfg!(feature = "native-reader") {
        b"GET aether://lab\n"
    } else {
        b"AETHER/1"
    };
    const DOCUMENT: &[u8] = b"GX-LAB/1 271 Hello from the second Aether guest|This document crossed a VirtualBox internal switch. Gxsink opened a TCP connection through the PCnet driver and requested this page from an independent Aether server. No Windows web helper was used. This lab carries synthetic text only.";
    const TOTAL: usize = if cfg!(feature = "native-reader") {
        DOCUMENT.len()
    } else {
        32768
    };
    let mut block = [0; 1024];
    // Synthetic clock and fixed seed for isolated fixtures only. The host
    // watchdog bounds runtime even when no peer ever comes up.
    for tick in 0..i64::MAX {
        iface.poll(Instant::from_millis(tick / 256), &mut dev, &mut sockets);
        let sock = sockets.get_mut::<tcp::Socket>(handle);
        if sock.can_recv() {
            let n = sock.recv_slice(&mut block).unwrap();
            for &b in &block[..n] {
                let valid = if server {
                    REQUEST.get(got) == Some(&b)
                } else {
                    got < TOTAL && b == (got % 251) as u8
                };
                if !valid {
                    fail("DATA")
                }
                got += 1;
            }
        }
        if server && got == REQUEST.len() && sent < TOTAL && sock.can_send() {
            let n = (TOTAL - sent).min(block.len());
            if cfg!(feature = "native-reader") {
                block[..n].copy_from_slice(&DOCUMENT[sent..sent + n]);
            } else {
                for (i, b) in block[..n].iter_mut().enumerate() {
                    *b = ((sent + i) % 251) as u8
                }
            }
            sent += sock.send_slice(&block[..n]).unwrap();
            if sent == TOTAL {
                sock.close()
            }
        }
        if !server && sent < REQUEST.len() && sock.can_send() {
            sent += sock.send_slice(&REQUEST[sent..]).unwrap();
        }
        if !server && sock.state() == tcp::State::CloseWait && !sock.can_recv() {
            if got != TOTAL {
                fail("TRUNCATED")
            }
            sock.close()
        }
        if server && sent == TOTAL && sock.state() == tcp::State::TimeWait {
            iface.poll(
                Instant::from_millis(tick / 256 + 100),
                &mut dev,
                &mut sockets,
            );
            if cfg!(feature = "native-reader") {
                // The peer uses a fresh port for each connection. The final
                // ACK has already been sent, so reuse this lab listener.
                let sock = sockets.get_mut::<tcp::Socket>(handle);
                sock.abort();
                sock.listen(8043).unwrap();
                sent = 0;
                got = 0;
                log("SERVED");
                continue;
            } else {
                fail("SERVED")
            }
        }
        if !server && sent == REQUEST.len() && got == TOTAL && sock.state() == tcp::State::Closed {
            fail("TCP_OK")
        }
    }
    fail("TIMEOUT")
}
