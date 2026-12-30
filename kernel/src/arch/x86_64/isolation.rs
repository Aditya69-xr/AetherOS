//! Single-core scheduler for the embedded, integer-only acceptance executable.
//! Only built-in workers can run. TLS and JavaScript have private x87/SSE state.
#[cfg(feature = "internet")]
pub mod net;
#[cfg(feature = "internet")]
mod script;
#[cfg(feature = "internet")]
mod service;
#[cfg(feature = "internet")]
pub mod tls;
#[cfg(feature = "internet")]
pub mod ui;
#[cfg(feature = "internet")]
pub mod video;
use super::memory::{Memory, Space, KERNEL_TEST};
use core::sync::atomic::{AtomicU64, Ordering};
use x86_64::{
    registers::control::Cr3, structures::idt::InterruptDescriptorTable, PrivilegeLevel, VirtAddr,
};

static MF: AtomicU64 = AtomicU64::new(0);
static XM: AtomicU64 = AtomicU64::new(0);
static DE: AtomicU64 = AtomicU64::new(0);
static DB: AtomicU64 = AtomicU64::new(0);
static NP: AtomicU64 = AtomicU64::new(0);
static SS: AtomicU64 = AtomicU64::new(0);
static AC: AtomicU64 = AtomicU64::new(0);
static GP: AtomicU64 = AtomicU64::new(0);
static UD: AtomicU64 = AtomicU64::new(0);
static NM: AtomicU64 = AtomicU64::new(0);
static TIMER: AtomicU64 = AtomicU64::new(0);
static FAULT: AtomicU64 = AtomicU64::new(0);
const ELF: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/worker.elf"));
core::arch::global_asm!(include_str!("switch.S"),timer=sym TIMER,fault=sym FAULT,gp=sym GP,ud=sym UD,nm=sym NM,de=sym DE,db=sym DB,np=sym NP,ss=sym SS,ac=sym AC,mf=sym MF,xm=sym XM);

extern "C" {
    fn dispatch_user(ctx: *mut Context) -> u64;
    fn task_xm();
    fn task_mf();
    fn task_de();
    fn task_db();
    fn task_np();
    fn task_ss();
    fn task_ac();
    fn task_gp();
    fn task_ud();
    fn task_nm();
    fn task_timer();
    fn task_fault();
    fn task_call();
}

pub(super) fn install(idt: &mut InterruptDescriptorTable) {
    TIMER.store(idt[32u8].handler_addr().as_u64(), Ordering::SeqCst);
    FAULT.store(idt.page_fault.handler_addr().as_u64(), Ordering::SeqCst);
    // SAFETY: each assembly gate consumes the correct hardware stack frame.
    // Kernel timer and page faults tail-call the original handlers unchanged.
    unsafe {
        MF.store(
            idt.x87_floating_point.handler_addr().as_u64(),
            Ordering::SeqCst,
        );
        idt.x87_floating_point
            .set_handler_addr(VirtAddr::from_ptr(task_mf as *const ()));
        XM.store(
            idt.simd_floating_point.handler_addr().as_u64(),
            Ordering::SeqCst,
        );
        idt.simd_floating_point
            .set_handler_addr(VirtAddr::from_ptr(task_xm as *const ()));
        DE.store(idt.divide_error.handler_addr().as_u64(), Ordering::SeqCst);
        idt.divide_error
            .set_handler_addr(VirtAddr::from_ptr(task_de as *const ()));
        DB.store(idt.debug.handler_addr().as_u64(), Ordering::SeqCst);
        idt.debug
            .set_handler_addr(VirtAddr::from_ptr(task_db as *const ()));
        NP.store(
            idt.segment_not_present.handler_addr().as_u64(),
            Ordering::SeqCst,
        );
        idt.segment_not_present
            .set_handler_addr(VirtAddr::from_ptr(task_np as *const ()));
        SS.store(
            idt.stack_segment_fault.handler_addr().as_u64(),
            Ordering::SeqCst,
        );
        idt.stack_segment_fault
            .set_handler_addr(VirtAddr::from_ptr(task_ss as *const ()));
        AC.store(
            idt.alignment_check.handler_addr().as_u64(),
            Ordering::SeqCst,
        );
        idt.alignment_check
            .set_handler_addr(VirtAddr::from_ptr(task_ac as *const ()));
        GP.store(
            idt.general_protection_fault.handler_addr().as_u64(),
            Ordering::SeqCst,
        );
        idt.general_protection_fault
            .set_handler_addr(VirtAddr::from_ptr(task_gp as *const ()));
        UD.store(idt.invalid_opcode.handler_addr().as_u64(), Ordering::SeqCst);
        idt.invalid_opcode
            .set_handler_addr(VirtAddr::from_ptr(task_ud as *const ()));
        NM.store(
            idt.device_not_available.handler_addr().as_u64(),
            Ordering::SeqCst,
        );
        idt.device_not_available
            .set_handler_addr(VirtAddr::from_ptr(task_nm as *const ()));
        idt[32u8].set_handler_addr(VirtAddr::from_ptr(task_timer as *const ()));
        idt.page_fault
            .set_handler_addr(VirtAddr::from_ptr(task_fault as *const ()));
        idt[0x80u8]
            .set_handler_addr(VirtAddr::from_ptr(task_call as *const ()))
            .set_privilege_level(PrivilegeLevel::Ring3);
    }
}

// Exact pop order from switch.S followed by the five IRET words and CR2.
#[repr(C)]
#[derive(Default)]
struct Context {
    ax: u64,
    di: u64,
    remaining: [u64; 13],
    ip: u64,
    cs: u64,
    flags: u64,
    sp: u64,
    ss: u64,
    address: u64,
    fx: u64,
}
const _: () = assert!(core::mem::offset_of!(Context, fx) == 21 * 8);
// Only kernel-owned boot fixtures run while this flag is set. A slow
// software CPU can spend several PIT ticks translating the first JS call.
#[cfg(feature = "internet")]
static SCRIPT_FIXTURES: core::sync::atomic::AtomicBool = core::sync::atomic::AtomicBool::new(false);

#[cfg(feature = "internet")]
fn boot_web_worker(pid: u64) -> bool {
    // One page traverses the parser, JavaScript runtime and document checker.
    // Only fixed kernel inputs run during this phase.
    matches!(pid, 14 | 17 | 27) && SCRIPT_FIXTURES.load(Ordering::Relaxed)
}
struct Task {
    space: Space,
    context: Context,
    pid: u64,
    slices: u8,
}
impl Task {
    fn step(&mut self) -> Result<Option<Exit>, &'static str> {
        let (root, flags) = Cr3::read();
        let ctx = &mut self.context;
        ctx.fx = self.space.fx;
        if ctx.cs & 3 != 3 || ctx.ss & 3 != 3 || ctx.flags & 0x3000 != 0 || ctx.flags & 512 == 0 {
            return Err("invalid return context");
        }
        // SAFETY: only kernel-created contexts and CPU trap frames are used.
        // Both roots map this kernel stack. No other CPU or task can run here.
        let event = unsafe {
            Cr3::write(self.space.root, flags);
            let event = dispatch_user(ctx);
            Cr3::write(root, flags);
            event
        };
        Ok(match event {
            0 => match ctx.ax {
                0 => {
                    ctx.ax = 0;
                    None
                } // yield
                1 => Some(Exit::Code(ctx.di)),
                2 => {
                    ctx.ax = self.pid;
                    None
                } // getpid
                20 if self.pid == 23 => Some(Exit::Service),
                _ if aether_memory::ui::app_service(self.pid, ctx.ax) => Some(Exit::Service),
                15 if self.pid == 20 => Some(Exit::Service),
                12..=14 if self.pid == 19 => Some(Exit::Service),
                9..=11 | 21 if self.pid == 18 => Some(Exit::Service),
                3..=8 if matches!(self.pid, 9 | 10) => Some(Exit::Service),
                _ => Some(Exit::Denied),
            },
            2 => {
                super::devices::user_tick();
                self.slices += 1;
                let limit = match self.pid {
                    22 | 24 | 25 => 200,
                    18..=20 => 50,
                    #[cfg(feature = "internet")]
                    pid if boot_web_worker(pid) => 20,
                    _ => 3,
                };
                (self.slices >= limit).then_some(Exit::Budget)
            }
            512 | 513 | 518 | 519 | 523 | 524 | 525 | 528 | 529 | 531 => {
                Some(Exit::Trap(event - 512))
            }
            n if n & 256 != 0 => Some(Exit::Fault(n & !256, ctx.address)),
            _ => return Err("bad scheduler event"),
        })
    }
}

#[derive(PartialEq)]
enum Exit {
    Service,
    Trap(u64),
    Code(u64),
    Denied,
    Budget,
    Fault(u64, u64),
}

/// A fresh private process per typed URL. Only a bounded copy and a numeric
/// result cross this boundary. No borrowed user pointer survives a dispatch.
pub fn route(
    memory: &mut Memory,
    offset: u64,
    selectors: (u16, u16),
    address: &str,
) -> Option<usize> {
    const ROUTER: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/router.elf"));
    if address.len() > 96 {
        return None;
    }
    match isolated(memory, offset, selectors, 8, ROUTER, address.as_bytes()) {
        Some(Exit::Code(id @ 1..=7)) => Some(id as usize - 1),
        _ => None,
    }
}

/// No file names, handles or service calls. The result is range checked
/// again by the desktop before slicing the original string.
pub fn text_tools(
    memory: &mut Memory,
    offset: u64,
    selectors: (u16, u16),
    data: &str,
) -> Option<u64> {
    const TOOL: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/text_tools.elf"));
    match isolated(memory, offset, selectors, 21, TOOL, data.as_bytes()) {
        Some(Exit::Code(n)) if n != 0 => Some(n),
        _ => None,
    }
}

/// A different process and private root for each completed document.
/// The caller chooses the expected protocol, never the wire data.
pub fn document(
    memory: &mut Memory,
    offset: u64,
    selectors: (u16, u16),
    data: &str,
    lab: bool,
) -> bool {
    const CHECKER: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/document.elf"));
    isolated(memory, offset, selectors, 14, CHECKER, data.as_bytes())
        == Some(Exit::Code(if lab { 2 } else { 1 }))
}

#[cfg(feature = "internet")]
pub fn parse_web(
    memory: &mut Memory,
    offset: u64,
    selectors: (u16, u16),
    input: &[u8],
    out: &mut [u8; 4096],
) -> Option<usize> {
    const PARSER: &[u8] = include_bytes!(env!("AETHER_PARSER"));
    let Some(Exit::Code(code @ 1..=4097)) =
        run_worker(memory, offset, selectors, 17, PARSER, input, Some(out))
    else {
        return None;
    };
    let n = code as usize - 1;
    let start = match (input.first(), n, out[0]) {
        (Some(8), 1.., _) => 0,
        (Some(2), 2.., 0) => 1,
        _ => return Some(n),
    };
    let source = core::str::from_utf8(&out[start..n]).ok()?;
    let mut result = zeroize::Zeroizing::new([0; 4096]);
    let text = script::page_text(memory, offset, selectors, source, &mut result)?;
    const LABEL: &[u8] = b"TLSv1.3|Website JavaScript|";
    out.fill(0);
    out[..LABEL.len()].copy_from_slice(LABEL);
    out[LABEL.len()..LABEL.len() + text.len()].copy_from_slice(text.as_bytes());
    Some(LABEL.len() + text.len())
}

fn isolated(
    memory: &mut Memory,
    offset: u64,
    selectors: (u16, u16),
    pid: u64,
    image: &[u8],
    input: &[u8],
) -> Option<Exit> {
    run_worker(memory, offset, selectors, pid, image, input, None)
}

fn run_worker(
    memory: &mut Memory,
    offset: u64,
    selectors: (u16, u16),
    pid: u64,
    image: &[u8],
    input: &[u8],
    _out: Option<&mut [u8; 4096]>,
) -> Option<Exit> {
    x86_64::instructions::interrupts::without_interrupts(|| {
        let space = memory.load(offset, pid - 1, image, input).ok()?;
        let mut context = Context {
            ip: space.ip,
            sp: space.stack - 8,
            cs: selectors.0.into(),
            ss: selectors.1.into(),
            flags: 0x202,
            di: space.input,
            ..Context::default()
        };
        context.remaining[0] = input.len() as u64; // RSI
        let mut task = Task {
            space,
            context,
            pid,
            slices: 0,
        };
        let mut result = None;
        #[cfg(feature = "internet")]
        let steps = if boot_web_worker(pid) { 20 } else { 8 };
        #[cfg(not(feature = "internet"))]
        let steps = 8;
        for _ in 0..steps {
            match task.step() {
                Ok(None) => continue,
                Ok(Some(exit)) => result = Some(exit),
                _ => (),
            }
            break;
        }
        #[cfg(feature = "internet")]
        if boot_web_worker(pid) && result == Some(Exit::Budget) {
            use core::fmt::Write;
            let _ = writeln!(crate::Serial, "BOOT_WEB_BUDGET {pid}");
        }
        #[cfg(feature = "internet")]
        if let (Some(dst), Some(frame), Some(Exit::Code(1..=4097))) =
            (_out, task.space.output, &result)
        {
            let src = VirtAddr::new(offset) + frame.start_address().as_u64();
            // SAFETY: task has exited, frame was allocated by this loader,
            // and we copy exactly one initialized page before wiping it.
            unsafe { core::ptr::copy_nonoverlapping(src.as_ptr::<u8>(), dst.as_mut_ptr(), 4096) }
        }
        memory
            .reap(offset, task.space)
            .unwrap_or_else(|s| crate::fail(s));
        result
    })
}

pub(super) fn check(
    memory: &mut Memory,
    offset: u64,
    selectors: (u16, u16),
) -> Result<(), &'static str> {
    let before = memory.free();
    let mut queue = alloc::collections::VecDeque::new();
    let mut first = 0;
    let mut sixth = 0;
    for pid in 1..=7 {
        let space = memory.load(offset, pid - 1, ELF, &[])?;
        if pid == 1 {
            first = space.stack - 8
        }
        if pid == 6 {
            sixth = space.stack - 8
        }
        let context = Context {
            ip: space.ip,
            sp: space.stack,
            cs: selectors.0.into(),
            ss: selectors.1.into(),
            flags: 0x202,
            di: if pid == 3 { KERNEL_TEST } else { first },
            ..Context::default()
        };
        queue.push_back(Task {
            space,
            context,
            pid,
            slices: 0,
        });
    }
    let expected = [
        Exit::Code(42),
        Exit::Fault(4, first),
        Exit::Fault(5, KERNEL_TEST),
        Exit::Budget,
        Exit::Denied,
        Exit::Fault(21, sixth),
        Exit::Fault(7, aether_memory::elf::ENTRY),
    ];
    let mut finished = 0u8;
    for _ in 0..128 {
        let Some(mut task) = queue.pop_front() else {
            break;
        };
        match task.step()? {
            None => queue.push_back(task),
            Some(result) => {
                if result != expected[task.pid as usize - 1] {
                    return Err("unexpected process result");
                }
                if task.pid == 1 && finished & 6 != 6 {
                    return Err("scheduler order");
                }
                finished |= 1 << (task.pid - 1);
                memory.reap(offset, task.space)?;
            }
        }
    }
    for (address, expected) in [
        ("aether://home", Some(0)),
        ("aether://terminal", Some(1)),
        ("aether://privacy", Some(2)),
        ("aether://kernel", Some(3)),
        ("aether://keys", Some(4)),
        ("https://example.invalid", Some(5)),
        ("aether://home/", None),
    ] {
        if route(memory, offset, selectors, address) != expected {
            return Err("isolated address check");
        }
    }
    for (pid, vector) in [(11, 6), (12, 13), (13, 7), (14, 0), (14, 1)] {
        let space = memory.load(offset, pid - 1, ELF, &[])?;
        let context = Context {
            di: vector,
            ip: space.ip,
            sp: space.stack,
            cs: selectors.0.into(),
            ss: selectors.1.into(),
            flags: 0x202,
            ..Context::default()
        };
        let mut task = Task {
            pid,
            space,
            context,
            slices: 0,
        };
        let mut result = None;
        for _ in 0..8 {
            result = task.step()?;
            if result.is_some() {
                break;
            }
        }
        memory.reap(offset, task.space)?;
        if result != Some(Exit::Trap(vector)) {
            return Err("exception containment");
        }
    }
    for (pid, bits) in [(15, 7), (16, 21)] {
        let address = aether_memory::elf::ENTRY + (pid - 1) * 0x10000 + 4 * 4096;
        if isolated(memory, offset, selectors, pid, ELF, &[0xcc])
            != Some(Exit::Fault(bits, address))
        {
            return Err("input permission check");
        }
    }
    let sample = "\n".repeat(aether_memory::text_tools::LIMIT);
    for text in ["", "one two\nthree", sample.as_str()] {
        let result = text_tools(memory, offset, selectors, text);
        if result != Some(aether_memory::text_tools::scan(text.as_bytes())) {
            return Err("terminal process contract");
        }
    }
    let mut large = alloc::string::String::from("TLSv1.3|A|");
    large.push_str(&"x".repeat(4800));
    if !document(memory, offset, selectors, &large, false)
        || document(memory, offset, selectors, "TLSv1.3|A|B|http://bad", false)
        || document(memory, offset, selectors, "GX-LAB/1 3 A|B", false)
        || !document(memory, offset, selectors, "GX-LAB/1 3 A|B", true)
        || document(memory, offset, selectors, "TLSv1.2|A|B", true)
    {
        return Err("isolated document check");
    }
    #[cfg(feature = "internet")]
    {
        tls::check(memory, offset, selectors)?;
        SCRIPT_FIXTURES.store(true, Ordering::Relaxed);
        script::check(memory, offset, selectors)?;
        net::check(memory, offset, selectors)?;
        // Exercise the actual parser, including the separate output page,
        // before allowing public traffic. check() verifies frame recovery.
        let mut output = [0xa5; 4096];
        let mut frame = alloc::vec::Vec::from(&b"\x08\x0bexample.org"[..]);
        frame.extend_from_slice(include_bytes!(
            "../../../../crates/gx-parser/tests/script.http"
        ));
        let wanted = b"TLSv1.3|Website JavaScript|42";
        if parse_web(memory, offset, selectors, &frame, &mut output) != Some(wanted.len())
            || &output[..wanted.len()] != wanted
            || !document(
                memory,
                offset,
                selectors,
                core::str::from_utf8(wanted).unwrap(),
                false,
            )
        {
            return Err("page script integration");
        }
        use core::fmt::Write;
        let _ = writeln!(crate::Serial, "PAGE_SCRIPT_OK");
        let mut dom = alloc::vec::Vec::from(&b"\x02\x0bexample.org"[..]);
        dom.extend_from_slice(include_bytes!(
            "../../../../crates/gx-parser/tests/dom.http"
        ));
        let expected_dom = b"TLSv1.3|Website JavaScript|Total 6 42";
        if parse_web(memory, offset, selectors, &dom, &mut output) != Some(expected_dom.len())
            || &output[..expected_dom.len()] != expected_dom
            || !document(
                memory,
                offset,
                selectors,
                core::str::from_utf8(expected_dom).unwrap(),
                false,
            )
        {
            return Err("DOM integration");
        }
        let _ = writeln!(crate::Serial, "DOM_TEXT_OK");
        let good=b"\x02\x0bexample.comHTTP/1.1 200 OK\r\nContent-Type: text/plain\r\nContent-Length: 2\r\n\r\nOK";
        let expected = b"TLSv1.3|example.com|OK";
        if parse_web(
            memory,
            offset,
            selectors,
            &good[..good.len() - 1],
            &mut output,
        ) != Some(0)
            || parse_web(memory, offset, selectors, good, &mut output) != Some(expected.len())
            || &output[..expected.len()] != expected
            || output[expected.len()..].iter().any(|&b| b != 0)
            || parse_web(
                memory,
                offset,
                selectors,
                b"\x02\x0bexample.comHTTP/1.1 302 Found\r\n\r\n",
                &mut output,
            )
            .is_some()
        {
            return Err("web process contract");
        }
        SCRIPT_FIXTURES.store(false, Ordering::Relaxed);
        if [14, 17, 27].into_iter().any(boot_web_worker) {
            return Err("web fixture state");
        }
    }
    init_services(memory, offset, selectors)?;
    if finished != 127 || memory.free() != before {
        return Err("process cleanup");
    }
    Ok(())
}
fn init_services(
    memory: &mut Memory,
    offset: u64,
    selectors: (u16, u16),
) -> Result<(), &'static str> {
    use aether_memory::service::{Mailbox, Right::*, Table};
    const INIT: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/init.elf"));
    const DIAG: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/diagnostic.elf"));
    let start =
        |memory: &mut Memory, pid: u64, elf: &[u8], rights: &[_]| -> Result<_, &'static str> {
            let table = Table::new(rights).ok_or("handle quota")?;
            let space = memory.load(offset, pid - 1, elf, &[])?;
            let context = Context {
                ip: space.ip,
                sp: space.stack,
                cs: selectors.0.into(),
                ss: selectors.1.into(),
                flags: 0x202,
                ..Context::default()
            };
            Ok((
                Task {
                    pid,
                    space,
                    context,
                    slices: 0,
                },
                table,
            ))
        };
    let mut queue = alloc::collections::VecDeque::new();
    queue.push_back(start(memory, 9, INIT, &[Launch, Receive])?);
    let mut mail = Mailbox::default();
    let mut done = 0;
    for _ in 0..64 {
        let Some((mut task, mut rights)) = queue.pop_front() else {
            break;
        };
        match task.step()? {
            None => (),
            Some(Exit::Service) => {
                let c = &mut task.context;
                let (h, arg) = (c.di, c.remaining[0]);
                c.ax = match c.ax {
                    3 if rights.get(h) == Some(Launch) => {
                        rights.revoke(h);
                        queue.push_back(start(memory, 10, DIAG, &[Read(0), Send])?);
                        1
                    }
                    4 => rights.byte(h, arg).map_or(u64::MAX, u64::from),
                    5 if mail.send(&rights, h, arg) => 0,
                    6 => mail.take(&rights, h).map_or(u64::MAX, u64::from),
                    7 if rights.revoke(h).is_some() => 0,
                    8 => rights.size(h).unwrap_or(u64::MAX),
                    _ => u64::MAX,
                };
            }
            Some(Exit::Code(0)) => {
                done |= 1 << (task.pid - 9);
                memory.reap(offset, task.space)?;
                continue;
            }
            _ => return Err("init task failed"),
        }
        queue.push_back((task, rights));
    }
    if done != 3 {
        return Err("service deadline");
    }
    Ok(())
}
