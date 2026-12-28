#![no_std]
#![no_main]
//! Disposable single-connection network stack. Only the kernel touches DMA.
extern crate alloc;
use alloc::vec;
use smoltcp::{
    iface::{Config, Interface, SocketSet},
    phy::{Device, DeviceCapabilities, RxToken, TxToken},
    socket::tcp,
    time::Instant,
    wire::{EthernetAddress, IpCidr, Ipv4Address},
};
#[global_allocator]
static ALLOC: linked_list_allocator::LockedHeap = linked_list_allocator::LockedHeap::empty();
static mut HEAP: [u8; 131072] = [0; 131072];

fn call(op: usize, arg: usize) -> usize {
    let value;
    // SAFETY: syscall accepts scalar arguments and accesses a fixed mailbox.
    unsafe { core::arch::asm!("int 0x80",inout("rax") op=>value,in("rdi") arg) }
    value
}
#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    call(1, 1);
    loop {
        core::hint::spin_loop()
    }
}
struct Link(usize);
struct Rx([u8; 1514], usize);
struct Tx(usize);
impl RxToken for Rx {
    fn consume<R, F: FnOnce(&[u8]) -> R>(self, f: F) -> R {
        f(&self.0[..self.1])
    }
}
impl TxToken for Tx {
    fn consume<R, F: FnOnce(&mut [u8]) -> R>(self, n: usize, f: F) -> R {
        let mut frame = [0; 1514];
        let r = f(&mut frame[..n]);
        // SAFETY: source checked above. Loader provides a dedicated mailbox.
        unsafe { core::ptr::copy_nonoverlapping(frame.as_ptr(), self.0 as *mut u8, n) }
        assert_eq!(call(13, n), n);
        r
    }
}
impl Device for Link {
    type RxToken<'a> = Rx;
    type TxToken<'a> = Tx;
    fn capabilities(&self) -> DeviceCapabilities {
        let mut c = DeviceCapabilities::default();
        c.max_transmission_unit = 1514;
        c
    }
    fn transmit(&mut self, _: Instant) -> Option<Tx> {
        Some(Tx(self.0))
    }
    fn receive(&mut self, _: Instant) -> Option<(Rx, Tx)> {
        let n = call(12, 0);
        if n == 0 {
            return None;
        }
        let mut frame = [0; 1514];
        assert!(n <= frame.len());
        // SAFETY: copy only initialized bytes before the next mailbox operation.
        unsafe { core::ptr::copy_nonoverlapping(self.0 as *const u8, frame.as_mut_ptr(), n) }
        Some((Rx(frame, n), Tx(self.0)))
    }
}
#[no_mangle]
#[link_section = ".text._start"]
pub extern "C" fn _start(ptr: usize, len: usize) -> ! {
    assert_eq!(len, 20);
    // SAFETY: private RW heap, immutable launch record and separate 4 KiB mailbox.
    let args = unsafe {
        ALLOC
            .lock()
            .init(core::ptr::addr_of_mut!(HEAP).cast(), 131072);
        core::slice::from_raw_parts(ptr as *const u8, len)
    };
    let mut dev = Link(ptr - 4096);
    let mut config = Config::new(EthernetAddress(args[..6].try_into().unwrap()).into());
    config.random_seed = u64::from_le_bytes(args[12..].try_into().unwrap());
    let mut iface = Interface::new(config, &mut dev, Instant::ZERO);
    iface.update_ip_addrs(|ips| {
        ips.push(IpCidr::new(Ipv4Address::new(10, 0, 2, 15).into(), 24))
            .unwrap()
    });
    iface
        .routes_mut()
        .add_default_ipv4_route(Ipv4Address::new(10, 0, 2, 2))
        .unwrap();
    let mut socket = tcp::Socket::new(
        tcp::SocketBuffer::new(vec![0; 32768]),
        tcp::SocketBuffer::new(vec![0; 8192]),
    );
    let remote: [u8; 4] = args[6..10].try_into().unwrap();
    socket
        .connect(
            iface.context(),
            (Ipv4Address::from(remote), 443),
            u16::from_be_bytes([args[10], args[11]]),
        )
        .unwrap();
    let mut sockets = SocketSet::new(vec![]);
    let h = sockets.add(socket);
    let mut result = 0;
    let mut now = Instant::ZERO;
    loop {
        let cmd = call(14, result);
        let arg = cmd >> 8;
        result = match cmd & 255 {
            1 => {
                now = Instant::from_millis(arg as i64);
                iface.poll_maintenance(now);
                for _ in 0..8 {
                    if matches!(
                        iface.poll_ingress_single(now, &mut dev, &mut sockets),
                        smoltcp::iface::PollIngressSingleResult::None
                    ) {
                        break;
                    }
                }
                iface.poll_egress(now, &mut dev, &mut sockets);
                match sockets.get::<tcp::Socket>(h).state() {
                    tcp::State::Established => 1,
                    tcp::State::CloseWait => 2,
                    tcp::State::Closed => 3,
                    _ => 0,
                }
            }
            2 | 3 if (1..=4096).contains(&arg) => {
                // SAFETY: there is no mailbox alias across syscalls or interface polls.
                let bytes = unsafe { core::slice::from_raw_parts_mut(dev.0 as *mut u8, arg) };
                let s = sockets.get_mut::<tcp::Socket>(h);
                if cmd & 255 == 2 {
                    let n = if s.can_send() {
                        s.send_slice(bytes).unwrap()
                    } else {
                        0
                    };
                    iface.poll_egress(now, &mut dev, &mut sockets);
                    n
                } else if s.can_recv() {
                    s.recv_slice(bytes).unwrap()
                } else {
                    0
                }
            }
            4 => {
                sockets.get_mut::<tcp::Socket>(h).abort();
                iface.poll_egress(now, &mut dev, &mut sockets);
                0
            }
            _ => panic!(),
        }
    }
}
