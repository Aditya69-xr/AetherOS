//! Kernel side of the native desktop protocol. Only the kernel drives the NIC,
//! input hardware and scanout. All user buffers are copied while the foreground app is stopped.
use super::{service::Process, video::Video, Exit};
use crate::{
    devices,
    internet::{Broker, Reader},
    Serial,
};
use aether_memory::ui::*;
use alloc::{string::String, vec, vec::Vec};
use core::fmt::Write;
use desktop::input::{Key, Keyboard};
use framebuffer::Screen;
use x86_64::instructions::interrupts::without_interrupts;
use zeroize::Zeroizing;

type Result<T> = core::result::Result<T, &'static str>;
struct Ticket {
    id: u32,
    address: Zeroizing<String>,
    google: bool,
}

#[derive(Default)]
pub struct Portal {
    queue: Vec<Ticket>,
    active: Option<u32>,
    google: bool,
    last: u32,
    status: &'static str,
    reply: Option<(u32, Zeroizing<String>)>,
    movie: Option<(u64, bool)>,
    frames: u32,
    pixels: Vec<u32>,
    published: bool,
    failed: bool,
}

impl Portal {
    fn sync(&mut self, state: &Surface) {
        if self.movie.map(|m| m.0) != state.video.map(|m| m.0) {
            self.frames = 0;
        }
        self.movie = state.video;
        self.queue.retain(|t| state.ids.contains(&t.id));
        self.active = self.active.filter(|id| state.ids.contains(id));
    }
    pub fn awaiting(&self, id: u32) -> bool {
        self.active == Some(id)
    }
    pub fn take_request(&mut self) -> Option<(u32, String)> {
        if self.queue.is_empty() || self.active.is_some() {
            return None;
        }
        let mut t = self.queue.remove(0);
        self.google = t.google;
        self.active = Some(t.id);
        Some((t.id, core::mem::take(&mut *t.address)))
    }
    pub fn google_doh(&self) -> bool {
        self.google
    }
    pub fn network_status(&mut self, label: &'static str) {
        self.status = label;
    }
    pub fn receive_page(&mut self, id: u32, data: &str) {
        if self.active == Some(id) {
            self.active = None;
            self.reply = Some((id, Zeroizing::new(data.into())));
        }
    }
    pub fn video_session(&self) -> Option<(u64, bool)> {
        self.movie
    }
    pub fn publish_video(&mut self, src: &mut Vec<u32>) {
        self.pixels.resize(320 * 180, 0);
        core::mem::swap(src, &mut self.pixels);
        self.published = true;
        self.frames += 1;
        if self.frames == 160 {
            self.movie = None;
        }
    }
    pub fn video_error(&mut self) {
        self.movie = None;
        self.failed = true;
    }
}

impl Process {
    // The user cannot modify these physical translations. They were recorded
    // at load time, belong to the suspended task and are disjoint from the kernel.
    fn transfer(&mut self, at: usize, len: usize, mut copy: impl FnMut(&mut [u8], usize)) {
        assert!(at <= SURFACE_BYTES && len <= SURFACE_BYTES - at);
        let mut i = 0;
        while i < len {
            let addr = at + i;
            let page = self.task.space.surface[addr / 4096];
            let size = (4096 - addr % 4096).min(len - i);
            let ptr = self.offset + page.start_address().as_u64() + (addr % 4096) as u64;
            // SAFETY: unique stopped task, initialized private page, bounded range.
            let bytes = unsafe { core::slice::from_raw_parts_mut(ptr as *mut u8, size) };
            copy(bytes, i);
            i += size;
        }
    }
    fn read_window(&mut self, at: usize, dst: &mut [u8]) {
        self.transfer(at, dst.len(), |part, i| {
            dst[i..i + part.len()].copy_from_slice(part)
        });
    }
    fn send_window(&mut self, src: &[u8]) {
        self.transfer(0, src.len(), |part, i| {
            part.copy_from_slice(&src[i..i + part.len()])
        });
    }
    fn display(&mut self, image: &mut [u32], stride: usize, r: [usize; 4]) {
        let [x, y, w, h] = r;
        for row in y..y + h {
            let start = row * stride + x;
            let pixels = &mut image[start..start + w];
            // SAFETY: u32 has no padding and all bit patterns are valid.
            let dst =
                unsafe { core::slice::from_raw_parts_mut(pixels.as_mut_ptr().cast::<u8>(), 4 * w) };
            self.read_window(4 * start, dst);
        }
    }
}

#[derive(Default)]
struct Calculator(Option<Process>);
impl Calculator {
    fn close(&mut self, b: &mut Broker<'_>) {
        if let Some(p) = self.0.take() {
            if !p.reap(b.memory) {
                crate::fail("calculator frame leak")
            }
            let _ = writeln!(Serial, "CALC_REAP_OK");
        }
    }
    fn step(&mut self, b: &mut Broker<'_>, key: u8) -> Option<Zeroizing<[u8; 48]>> {
        if key == 0 {
            self.close(b);
            return None;
        }
        if !b"C<%/789*456-123+0.=".contains(&key) && !(cfg!(feature = "cancel-lab") && key == 255) {
            return None;
        }
        if self.0.is_none() {
            let mut input = Zeroizing::new([0u8; 10]);
            input[0] = key;
            self.0 = Some(
                Process::launch(
                    b.memory,
                    b.offset,
                    b.selectors,
                    &input[..],
                    23,
                    include_bytes!(env!("AETHER_CALC")),
                    0,
                )
                .ok()?,
            );
            let _ = writeln!(Serial, "CALC_RING3_OK");
        } else if let Some(p) = self.0.as_mut() {
            p.task.context.ax = u64::from(key);
        }
        let p = self.0.as_mut()?;
        p.task.slices = 0;
        for _ in 0..16 {
            match without_interrupts(|| p.task.step()) {
                Ok(None) => continue,
                Ok(Some(Exit::Service)) if p.task.context.di == 48 => {
                    let mut reply = Zeroizing::new([0u8; 48]);
                    reply.copy_from_slice(&p.mailbox()[..48]);
                    if reply[23] == 0
                        && reply[47] == 0
                        && reply
                            .iter()
                            .all(|c| *c == 0 || b"0123456789.-+*/ Eror".contains(c))
                    {
                        return Some(reply);
                    }
                    break;
                }
                Ok(Some(Exit::Denied)) => {
                    let _ = writeln!(Serial, "CALC_DENIED");
                    break;
                }
                _ => break,
            }
        }
        self.close(b);
        None
    }
}
struct Client {
    role: u32,
    target: u32,
    clear: bool,
    notify: bool,
    received: bool,
    calculator: Calculator,
    process: Process,
    desk: Portal,
    keyboard: Keyboard,
    enters: usize,
    reset_armed: bool,
    reset_confirmed: bool,
    size: (usize, usize),
    next_sync: u64,
}

impl Client {
    fn start(
        b: &mut Broker<'_>,
        size: (usize, usize),
        rtc: Option<u64>,
        role: u32,
        target: u32,
    ) -> Result<Self> {
        let mut data = [0u8; 40];
        put(&mut data, 32, role);
        put(&mut data, 36, target);
        put(&mut data, 0, size.0 as u32);
        put(&mut data, 4, size.1 as u32);
        put64(&mut data, 8, b.memory.usable as u64);
        put64(
            &mut data,
            16,
            b.memory.free().saturating_sub(HEAP_BYTES + SURFACE_BYTES) as u64,
        );
        put64(&mut data, 24, rtc.unwrap_or_default());
        let process = Process::launch(
            b.memory,
            b.offset,
            b.selectors,
            &data,
            u64::from(role),
            include_bytes!(env!("AETHER_UI")),
            0,
        )?;
        Ok(Self {
            process,
            role,
            target: 0,
            clear: false,
            notify: false,
            received: false,
            calculator: Calculator::default(),
            desk: Portal {
                status: "Idle",
                ..Portal::default()
            },
            keyboard: Keyboard::default(),
            enters: 0,
            reset_armed: false,
            reset_confirmed: false,
            size,
            next_sync: 0,
        })
    }

    fn input(&mut self, resume: u32) -> Result<()> {
        let mut buf = [0; 4096];
        let now = devices::ticks() / 100;
        put64(&mut buf, 0, now);
        if now >= self.next_sync {
            put64(
                &mut buf,
                8,
                crate::arch::x86_64::rtc::read().unwrap_or_default(),
            );
            self.next_sync = now + 30;
        }
        let mut flags = 0;
        if resume != 0 {
            flags |= RESUMED | LOST;
            put(&mut buf, EVENT_BASE, resume);
            self.keyboard = Keyboard::default();
            self.reset_armed = false;
        }
        if core::mem::take(&mut self.clear) {
            flags |= CLEAR_LOCAL
        }
        if let Some((id, reply)) = self.desk.reply.take() {
            if reply.len() > 4096 || self.desk.published {
                return Err("UI reply");
            }
            put(&mut buf, 16, id);
            put(&mut buf, 20, reply.len() as u32);
            self.process.send_window(reply.as_bytes());
        }
        if core::mem::take(&mut self.desk.published) {
            let pixels = &self.desk.pixels;
            if pixels.len() != 320 * 180 {
                return Err("UI video");
            }
            // SAFETY: initialized pixel words in a non-aliased kernel buffer.
            let src = unsafe {
                core::slice::from_raw_parts(pixels.as_ptr().cast::<u8>(), pixels.len() * 4)
            };
            self.process.send_window(src);
            flags |= VIDEO;
        }
        if core::mem::take(&mut self.desk.failed) {
            flags |= VIDEO_FAILED;
        }
        if devices::lost() != 0 {
            flags |= LOST;
            self.keyboard = Keyboard::default();
            self.reset_armed = false;
        }
        let status = self.desk.status.as_bytes();
        if status.len() > 63 {
            return Err("UI status");
        }
        buf[32..32 + status.len()].copy_from_slice(status);
        self.enters = 0;
        self.reset_confirmed = false;
        let mut count = 0;
        for i in 0..if resume == 0 { MAX_INPUT } else { 0 } {
            let Some((aux, value)) = devices::pop() else {
                break;
            };
            if !aux {
                if let Some(key) = self.keyboard.byte(value) {
                    if key == Key::Enter {
                        self.enters += 1;
                        self.reset_confirmed |= self.reset_armed;
                    }
                    self.reset_armed = key == Key::ShiftCtrl(b'x');
                }
            }
            buf[EVENT_BASE + 2 * i] = aux as u8;
            buf[EVENT_BASE + 2 * i + 1] = value;
            count += 1;
            // Deliver only one key press or one mouse byte at a time. A
            // switch never forwards a batch of subsequent typing to the old app.
            if aux || value < 128 {
                break;
            }
        }
        self.received = count != 0;
        put(&mut buf, 24, count);
        put(&mut buf, 28, flags);
        self.process.mailbox().copy_from_slice(&buf);
        self.process.task.context.ax = 0;
        Ok(())
    }

    fn frame(&mut self, b: &mut Broker<'_>) -> Result<Option<Surface>> {
        let p = &mut self.process;
        p.task.slices = 0;
        let mut grant = None;
        for _ in 0..512 {
            match without_interrupts(|| p.task.step())? {
                None => continue,
                Some(Exit::Service) => (),
                // A clean reset consumes a hardware confirmation. A process
                // cannot opt out of the crash budget just by returning zero.
                Some(Exit::Code(0)) if self.reset_confirmed => return Ok(None),
                Some(Exit::Denied) => return Err("UI denied"),
                Some(Exit::Budget) => return Err("UI timer"),
                Some(Exit::Trap(_)) => return Err("UI trap"),
                Some(Exit::Fault(_, _)) => return Err("UI fault"),
                _ => return Err("UI stopped"),
            }
            let (op, arg) = (p.task.context.ax, p.task.context.di);
            let reply = match op {
                FRAME if arg == 0 => {
                    let state =
                        Surface::parse(p.mailbox(), self.size.0, self.size.1).ok_or("UI bounds")?;
                    if self.calculator.0.is_some() && (state.video.is_some() || state.ids != [0; 4])
                    {
                        return Err("UI mixed session");
                    }
                    let target = get(p.mailbox(), 52);
                    let busy = state.video.is_some() || state.ids != [0; 4];
                    if (self.role != WEB && busy)
                        || (target != 0
                            && (!self.received
                                || busy
                                || self.calculator.0.is_some()
                                || !matches!(target, WEB | SHELL | EDITOR | FILE_VIEW)
                                || app_role(target) == self.role))
                    {
                        return Err("UI role");
                    }
                    self.target = target;
                    self.notify = self.received && get(p.mailbox(), 56) == 1;
                    self.desk.sync(&state);
                    return Ok(Some(state));
                }
                CALC if arg <= 255 => {
                    if self.desk.movie.is_some()
                        || self.desk.active.is_some()
                        || !self.desk.queue.is_empty()
                    {
                        0
                    } else if let Some(reply) = self.calculator.step(b, arg as u8) {
                        p.send_window(&reply[..]);
                        48
                    } else {
                        0
                    }
                }
                SCRIPT if (1..=96).contains(&arg) => {
                    if self.enters == 0 {
                        return Err("UI gesture");
                    }
                    self.enters -= 1;
                    grant = None;
                    let mut buf = Zeroizing::new([0u8; 96]);
                    p.read_window(0, &mut buf[..arg as usize]);
                    let source =
                        core::str::from_utf8(&buf[..arg as usize]).map_err(|_| "UI encoding")?;
                    let mut out = Zeroizing::new([0u8; 4096]);
                    if let Some(len) =
                        super::script::evaluate(b.memory, b.offset, b.selectors, source, &mut out)
                    {
                        p.send_window(&out[..len]);
                        len as u64
                    } else {
                        u64::MAX
                    }
                }
                ADDRESS | TEXT => {
                    if self.enters == 0 || arg > if op == ADDRESS { 96 } else { 8192 } {
                        return Err("UI gesture");
                    }
                    self.enters -= 1;
                    grant = None;
                    let mut bytes = Zeroizing::new(vec![0; arg as usize]);
                    p.read_window(0, &mut bytes);
                    let s = core::str::from_utf8(&bytes).map_err(|_| "UI encoding")?;
                    if op == ADDRESS {
                        let id = super::route(b.memory, b.offset, b.selectors, s);
                        if id == Some(5) {
                            grant = Some(Zeroizing::new(String::from(s)));
                        }
                        id.map(|n| n as u64).unwrap_or(u64::MAX)
                    } else {
                        super::text_tools(b.memory, b.offset, b.selectors, s).unwrap_or(u64::MAX)
                    }
                }
                REQUEST if arg >> 33 == 0 => {
                    let id = arg as u32;
                    let address = grant.take().ok_or("UI permission")?;
                    if id <= self.desk.last || self.desk.queue.len() >= 4 {
                        0
                    } else {
                        self.desk.last = id;
                        self.desk.queue.push(Ticket {
                            id,
                            address,
                            google: arg >> 32 == 1,
                        });
                        1
                    }
                }
                _ => return Err("UI protocol"),
            };
            p.task.context.ax = reply;
        }
        Err("UI dispatch limit")
    }
}

fn app_role(target: u32) -> u32 {
    if target == FILE_VIEW {
        EDITOR
    } else {
        target
    }
}
fn slot(role: u32) -> usize {
    match role {
        WEB => 0,
        SHELL => 1,
        EDITOR => 2,
        _ => unreachable!(),
    }
}

pub fn run(
    mut broker: Broker<'_>,
    mut net: Option<Reader>,
    screen: &mut Screen<'_>,
    size: (usize, usize),
    rtc: Option<u64>,
) -> ! {
    let (w, h) = size;
    let mut image = vec![0u32; w * h];
    let mut video = Video::default();
    let mut attempts = [0u8; 3];
    let baseline = broker.memory.free();
    let mut parked: [Option<Client>; 3] = core::array::from_fn(|_| None);
    let mut target = WEB;
    let mut announce = true;
    loop {
        let role = app_role(target);
        let mut client = if let Some(mut saved) = parked[slot(role)].take() {
            saved.input(target).unwrap_or_else(|e| crate::fail(e));
            saved
        } else {
            Client::start(
                &mut broker,
                size,
                crate::arch::x86_64::rtc::read().or(rtc),
                role,
                target,
            )
            .unwrap_or_else(|e| crate::fail(e))
        };
        let mut old = None;
        let reason = loop {
            let state = match client.frame(&mut broker) {
                Ok(Some(s)) => s,
                Ok(None) => break None,
                Err(e) => break Some(e),
            };
            if client.notify {
                for saved in parked.iter_mut().flatten() {
                    saved.clear = true;
                }
            }
            let [x, y, dx, dy] = state.rect;
            if old.is_none() && state.rect != [0, 0, w, h] {
                break Some("UI initial damage");
            }
            if dx != 0 {
                client.process.display(&mut image, w, state.rect);
                client.process.display(&mut image, w, [w - 85, 14, 85, 24]);
                if old.is_some() {
                    screen.update_area(&image, x, y, dx, dy);
                    screen.update_clock(&image);
                }
            }
            if dx != 0 || old != Some(state.cursor) {
                screen.present(&image, old, state.cursor);
            }
            if old.is_none() {
                let _ = writeln!(Serial, "APP_ACTIVE {role}");
            }
            if old.is_none() && announce {
                announce = false;
                let _ = writeln!(
                    Serial,
                    "UI_RING3_OK heap={}\nDESKTOP_OK\nAETHER_READY",
                    crate::memory::used()
                );
            }
            old = Some(state.cursor);
            video.cancel_stale(&client.desk, broker.memory);
            if let Some(reader) = net.as_mut() {
                reader.poll(&mut client.desk, &mut broker);
            } else if let Some((id, url)) = client.desk.take_request() {
                let _url = Zeroizing::new(url);
                client.desk.network_status("Offline");
                client.desk.receive_page(id, "");
            }
            video.poll(
                &mut client.desk,
                broker.memory,
                broker.offset,
                broker.selectors,
            );
            if client.target != 0 {
                break Some("switch");
            }
            if client.desk.reply.is_none() && !client.desk.published {
                devices::sleep();
            }
            if let Err(e) = client.input(0) {
                break Some(e);
            }
        };
        // Only the foreground client runs. Inactive clients stop on FRAME
        // without a live network capability, decoder or calculator.
        if reason == Some("switch") {
            target = core::mem::take(&mut client.target);
            parked[slot(role)] = Some(client);
            continue;
        }
        // Close dependencies before their parent.
        client.calculator.close(&mut broker);
        if let Some(reader) = net.as_mut() {
            reader.revoke(&mut broker);
        }
        client.desk.movie = None;
        video.cancel_stale(&client.desk, broker.memory);
        image.fill(0);
        screen.present(&image, None, (0, 0));
        if !client.process.reap(broker.memory) {
            crate::fail("UI frame leak");
        }
        if let Some(failure) = reason {
            let _ = writeln!(Serial, "UI_REAP_OK {failure}");
            if role == WEB {
                announce = true
            }
            target = role;
            attempts[slot(role)] += 1;
            if attempts[slot(role)] > 2 {
                crate::fail("UI restart limit");
            }
        } else {
            for app in &mut parked {
                if let Some(saved) = app.take() {
                    if !saved.process.reap(broker.memory) {
                        crate::fail("parked frame leak")
                    }
                }
            }
            if broker.memory.free() != baseline {
                crate::fail("session frame leak")
            }
            target = WEB;
            announce = true;
            let _ = writeln!(Serial, "UI_RESET_OK");
        }
        while devices::pop().is_some() {}
    }
}
