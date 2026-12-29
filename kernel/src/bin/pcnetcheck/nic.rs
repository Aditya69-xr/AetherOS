//! Polled PCnet-FAST III, software style 2. Test VM only.
use super::fail;
use bootloader_api::{info::MemoryRegionKind, BootInfo};
use core::sync::atomic::{fence, Ordering};
use smoltcp::{
    phy::{Device, DeviceCapabilities, RxToken, TxToken},
    time::Instant,
};
use x86_64::instructions::port::Port;

const RX: usize = 64;
const N: usize = 8;
const TX: usize = RX + 16 * N;
const SIZE: usize = 1536;
const BUF: usize = 256;
const SPACE: usize = BUF + (N + 1) * SIZE;
const OWN: u32 = 1 << 31;
const MTU: usize = 1514;
struct Dma {
    phys: u32,
    base: *mut u8,
}
impl Dma {
    // Remove the DMA pages from the usable map before initializing any allocator.
    fn new(info: &mut BootInfo) -> Self {
        let addr = info
            .memory_regions
            .iter_mut()
            .filter(|r| r.kind == MemoryRegionKind::Usable)
            .find_map(|r| {
                let start = r.start.max(0x100000).checked_next_multiple_of(4096)?;
                let end = start.checked_add(SPACE.next_multiple_of(4096) as u64)?;
                if end > r.end.min(1 << 32) {
                    return None;
                }
                r.start = end;
                Some(start)
            })
            .expect("DMA");
        let base = info
            .physical_memory_offset
            .into_option()
            .unwrap()
            .checked_add(addr)
            .unwrap() as *mut u8;
        // SAFETY: exclusive bootloader-provided physical map, before DMA starts.
        unsafe { base.write_bytes(0, SPACE) }
        Self {
            phys: addr as u32,
            base,
        }
    }
    fn read(&self, i: usize) -> u32 {
        assert!(i <= SPACE - 4 && i.is_multiple_of(4));
        // SAFETY: aligned, in the reserved arena. Volatile for device writes.
        unsafe { self.base.add(i).cast::<u32>().read_volatile() }
    }
    fn write(&mut self, i: usize, v: u32) {
        assert!(i <= SPACE - 4 && i.is_multiple_of(4));
        // SAFETY: aligned and in bounds. Called only for host-owned descriptors.
        unsafe { self.base.add(i).cast::<u32>().write_volatile(v) }
    }
    fn arm(&mut self, i: usize) {
        let d = RX + i * 16;
        self.write(d, self.phys + (BUF + i * SIZE) as u32);
        self.write(d + 8, 0);
        fence(Ordering::Release);
        self.write(d + 4, OWN | (65536 - SIZE) as u32);
    }
}
struct Ports(u16);
impl Ports {
    fn csr(&self, id: u16, v: u16) {
        // SAFETY: exclusive PCnet word I/O BAR in the dedicated test guest.
        unsafe {
            Port::new(self.0 + 18).write(id);
            Port::new(self.0 + 16).write(v)
        }
    }
    fn status(&self) -> u16 {
        // SAFETY: read CSR0 on this same adapter.
        unsafe {
            Port::new(self.0 + 18).write(0u16);
            Port::new(self.0 + 16).read()
        }
    }
}
pub struct Nic {
    io: Ports,
    dma: Dma,
    index: usize,
    frame: [u8; MTU],
    pub mac: [u8; 6],
}
impl Nic {
    #[cfg(feature = "internet")]
    pub fn present() -> bool {
        // SAFETY: only read the PCI identity at the supported BDF during boot.
        // Never touch the BARs of an unrelated device.
        unsafe {
            Port::<u32>::new(0xcf8).write(0x80001800);
            Port::<u32>::new(0xcfc).read() == 0x20001022
        }
    }
    pub fn start(info: &mut BootInfo) -> Self {
        let mut dma = Dma::new(info);
        // SAFETY: fixed PCI bus 0, slot 3, function 0 in our PIIX3 VM only.
        // Validate vendor, device, I/O BAR and fixture MAC before bus mastering.
        let (io, mac) = unsafe {
            let mut addr = Port::new(0xcf8);
            let mut data = Port::<u32>::new(0xcfc);
            let slot = 0x80001800u32;
            addr.write(slot);
            if data.read() != 0x20001022 {
                fail("PCI")
            }
            addr.write(slot + 16);
            let bar = data.read();
            if bar & 31 != 1 || !(0x1001..=0xffe1).contains(&bar) {
                fail("BAR")
            }
            let base = (bar & !31) as u16;
            addr.write(slot + 4);
            let mut cmd = Port::<u16>::new(0xcfc);
            let original = cmd.read();
            cmd.write((original | 1) & !4);
            let _ = Port::<u32>::new(base + 24).read();
            let _ = Port::<u16>::new(base + 20).read();
            let mac = core::array::from_fn(|i| Port::<u8>::new(base + i as u16).read());
            if mac != super::CLIENT && mac != super::SERVER {
                fail("MAC")
            }
            let io = Ports(base);
            io.csr(0, 4);
            Port::new(base + 18).write(20u16);
            Port::new(base + 22).write(2u16);
            cmd.write(original | 5);
            (io, mac)
        };
        dma.write(0, 3 << 20); // RX length 2^3, TX length 2^0
        dma.write(4, u32::from_le_bytes(mac[..4].try_into().unwrap()));
        dma.write(8, u16::from_le_bytes([mac[4], mac[5]]) as u32);
        dma.write(20, dma.phys + RX as u32);
        dma.write(24, dma.phys + TX as u32);
        for i in 0..N {
            dma.arm(i)
        }
        dma.write(TX, dma.phys + (BUF + N * SIZE) as u32);
        fence(Ordering::Release);
        io.csr(1, dma.phys as u16);
        io.csr(2, (dma.phys >> 16) as u16);
        io.csr(0, 1);
        if !(0..20000).any(|_| io.status() & 0x100 != 0) {
            fail("INIT")
        }
        io.csr(0, 0x102);
        Self {
            io,
            dma,
            index: 0,
            frame: [0; MTU],
            mac,
        }
    }
}
pub struct Rx<'a>(&'a [u8]);
pub struct Tx<'a>(&'a mut Dma, &'a Ports);
impl RxToken for Rx<'_> {
    fn consume<R, F: FnOnce(&[u8]) -> R>(self, f: F) -> R {
        f(self.0)
    }
}
impl TxToken for Tx<'_> {
    fn consume<R, F: FnOnce(&mut [u8]) -> R>(self, len: usize, f: F) -> R {
        let mut frame = [0; MTU];
        let result = f(&mut frame[..len]);
        let n = len.max(60);
        let dma = self.0;
        if dma.read(TX + 4) & OWN != 0 {
            fail("BUSY")
        }
        fence(Ordering::Acquire);
        // SAFETY: dedicated final buffer, bounded by MTU, descriptor CPU-owned.
        unsafe {
            dma.base
                .add(BUF + N * SIZE)
                .copy_from_nonoverlapping(frame.as_ptr(), n)
        }
        dma.write(TX + 8, 0);
        fence(Ordering::Release);
        dma.write(TX + 4, OWN | 0x03000000 | (65536 - n) as u32);
        self.1.csr(0, 8);
        // VirtualBox may finish sending on another host thread. Poll the
        // device as well as the descriptor to avoid a tight memory-only spin.
        if !(0..50000).any(|_| {
            let _ = self.1.status();
            dma.read(TX + 4) & OWN == 0
        }) {
            fail("TX_TIMEOUT")
        }
        fence(Ordering::Acquire);
        if dma.read(TX + 4) & 0x40000000 != 0 {
            fail("TX_ERROR")
        }
        result
    }
}
impl Device for Nic {
    type RxToken<'a> = Rx<'a>;
    type TxToken<'a> = Tx<'a>;
    fn capabilities(&self) -> DeviceCapabilities {
        let mut caps = DeviceCapabilities::default();
        caps.max_transmission_unit = MTU;
        caps
    }
    fn transmit(&mut self, _: Instant) -> Option<Tx<'_>> {
        Some(Tx(&mut self.dma, &self.io))
    }
    fn receive(&mut self, _: Instant) -> Option<(Rx<'_>, Tx<'_>)> {
        let _ = self.io.status();
        let d = RX + self.index * 16;
        let status = self.dma.read(d + 4);
        if status & OWN != 0 {
            return None;
        }
        fence(Ordering::Acquire);
        let count = (self.dma.read(d + 8) & 0xfff) as usize;
        if status & 0x43000000 != 0x03000000 || !(18..=MTU + 4).contains(&count) {
            self.dma.arm(self.index);
            self.index = (self.index + 1) % N;
            return None;
        }
        let len = count - 4;
        // SAFETY: CPU owns this RX slot and verified length. Never follow an
        // address supplied in a received descriptor. Copy before returning it.
        unsafe {
            self.frame
                .as_mut_ptr()
                .copy_from_nonoverlapping(self.dma.base.add(BUF + self.index * SIZE), len)
        }
        self.dma.arm(self.index);
        self.index = (self.index + 1) % N;
        Some((Rx(&self.frame[..len]), Tx(&mut self.dma, &self.io)))
    }
}
