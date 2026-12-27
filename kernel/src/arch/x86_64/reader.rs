//! Private COM2 pipe to the opt-in Windows helper. No NIC, TCP listener or
//! disk-backed serial output. One request at a time. Late replies are ignored.
use alloc::{format, string::String};
use core::sync::atomic::{AtomicU8, AtomicUsize, Ordering::*};
use x86_64::instructions::port::Port;
const PORT: u16 = 0x2f8;
const CAP: usize = 8192;
static QUEUE: [AtomicU8; CAP] = [const { AtomicU8::new(0) }; CAP];
static WRITE: AtomicUsize = AtomicUsize::new(0);
static READ: AtomicUsize = AtomicUsize::new(0);

fn input(offset: u16) -> u8 {
    // SAFETY: this module exclusively owns COM2.
    unsafe { Port::<u8>::new(PORT + offset).read() }
}
fn out(offset: u16, b: u8) {
    // SAFETY: as above. DLAB is clear before unmasking the UART IRQ.
    unsafe { Port::<u8>::new(PORT + offset).write(b) }
}
pub(super) fn queued() -> bool {
    READ.load(Relaxed) != WRITE.load(Acquire)
}

pub(super) fn drain() {
    for _ in 0..64 {
        if input(5) & 1 == 0 {
            break;
        }
        let byte = input(0);
        let w = WRITE.load(Relaxed);
        let next = (w + 1) % CAP;
        if next != READ.load(Acquire) {
            QUEUE[w].store(byte, Relaxed);
            WRITE.store(next, Release)
        }
    }
}

#[derive(Default)]
pub struct Channel {
    line: String,
    pending: Option<(u32, u64)>,
    invalid: bool,
    credit: u8,
    batch: bool,
}
impl Channel {
    // Only the separate VirtualBox Reader profile provisions COM2.
    // A missing helper must leave the desktop usable offline.
    pub fn virtualbox() -> Option<(Self, &'static str)> {
        if input(5) == 255 {
            return None;
        }
        out(7, 0x5a);
        if input(7) != 0x5a {
            return None;
        }
        Self::configure();
        for b in b"GX2\n" {
            out(0, *b)
        }
        let until = super::devices::ticks() + 300;
        while super::devices::ticks() < until {
            if input(5) & 1 != 0 {
                let resolver = match input(0) {
                    b'R' => "Cloudflare",
                    b'G' => "Google",
                    _ => return None,
                };
                out(0, b'!');
                out(1, 1);
                super::devices::enable_reader_irq();
                return Some((
                    Self {
                        batch: true,
                        ..Self::default()
                    },
                    resolver,
                ));
            }
            super::devices::sleep()
        }
        None
    }
    fn configure() {
        for (reg, b) in [(1, 0), (3, 128), (0, 1), (1, 0), (3, 3), (2, 7), (4, 11)] {
            out(reg, b)
        }
    }
    pub fn open() -> Option<Self> {
        Self::configure();
        if input(5) == 255 {
            return None;
        }
        out(1, 1);
        super::devices::enable_reader_irq();
        Some(Self::default())
    }
    pub fn poll(&mut self, desk: &mut desktop::Desktop, mut validate: impl FnMut(&str) -> bool) {
        let now = super::devices::ticks();
        let protocol = if self.batch { "GX3" } else { "GX4" };
        // Catch a byte if the PIC coalesced receive edges during a repaint.
        x86_64::instructions::interrupts::without_interrupts(drain);
        for _ in 0..CAP {
            let r = READ.load(Relaxed);
            if r == WRITE.load(Acquire) {
                break;
            }
            let b = QUEUE[r].swap(0, Relaxed);
            READ.store((r + 1) % CAP, Release);
            if b == b'\n' {
                let mut accepted = false;
                if let Some((id, _)) = self.pending {
                    if let Some(data) = self.line.strip_prefix(&format!("{protocol} {id} ")) {
                        let content = desktop::reader_payload(data)
                            .filter(|text| !self.invalid && validate(text));
                        self.invalid = content.is_none();
                        desk.receive_page(id, content.unwrap_or(""));
                        self.pending = None;
                        accepted = !self.invalid;
                    }
                }
                out(0, if accepted { b'!' } else { b'?' });
                self.line = String::new();
                self.invalid = false;
                self.credit = 0;
            } else if (32..=126).contains(&b) && self.line.len() < 6000 {
                self.line.push(b as char)
            } else {
                self.invalid = true
            }
            if b != b'\n' {
                // Keep at most half of the 16550 FIFO in flight. The final
                // newline always receives a distinct delivery acknowledgement.
                self.credit += 1;
                if !self.batch || self.credit == 8 {
                    self.credit = 0;
                    out(0, b'+');
                }
            }
        }
        if let Some((id, deadline)) = self.pending {
            if now < deadline {
                return;
            }
            desk.receive_page(id, "");
            out(0, b'?');
            self.pending = None;
            self.line = String::new();
            self.invalid = false;
            self.credit = 0;
        }
        if let Some((id, url)) = desk.take_request() {
            for b in format!("{protocol} {id} {url}\n").bytes() {
                if !(0..10000).any(|_| input(5) & 32 != 0) {
                    desk.receive_page(id, "");
                    return;
                }
                out(0, b)
            }
            self.pending = Some((id, now + 4500))
        }
    }
}
