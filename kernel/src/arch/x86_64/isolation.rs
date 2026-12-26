//! Single-CPU boot check. No external instructions or user-supplied registers.
use super::memory::{Fixture, Memory, KERNEL_TEST};
use core::{
    arch::asm,
    sync::atomic::{AtomicU64, Ordering::SeqCst},
};
use x86_64::{
    instructions::segmentation::{Segment, CS, SS},
    registers::{
        control::{Cr2, Cr3},
        rflags::RFlags,
    },
    structures::{
        gdt::SegmentSelector,
        idt::{InterruptDescriptorTable, InterruptStackFrame, PageFaultErrorCode},
    },
    PrivilegeLevel as Ring, VirtAddr,
};

static RIP: AtomicU64 = AtomicU64::new(0);
static RSP: AtomicU64 = AtomicU64::new(0);
static KCS: AtomicU64 = AtomicU64::new(0);
static KSS: AtomicU64 = AtomicU64::new(0);
static ACTIVE: AtomicU64 = AtomicU64::new(0);
static RESULT: AtomicU64 = AtomicU64::new(0);
static ADDRESS: AtomicU64 = AtomicU64::new(0);

pub(super) fn install(idt: &mut InterruptDescriptorTable) {
    idt[0x80u8]
        .set_handler_fn(yielded)
        .set_privilege_level(Ring::Ring3);
    idt.page_fault.set_handler_fn(fault);
}

fn resume(f: &mut InterruptStackFrame, delta: u64, result: u64) {
    let ip = ACTIVE.swap(0, SeqCst);
    if ip == 0
        || f.code_segment.rpl() != Ring::Ring3
        || f.instruction_pointer.as_u64() != ip + delta
    {
        crate::fail("unexpected probe exit");
    }
    RESULT.store(result, SeqCst);
    // SAFETY: return only to the saved kernel continuation of the active
    // probe. All return state comes from supervisor-only storage.
    unsafe {
        f.as_mut().update(|frame| {
            frame.instruction_pointer = VirtAddr::new(RIP.load(SeqCst));
            frame.stack_pointer = VirtAddr::new(RSP.load(SeqCst));
            frame.code_segment = SegmentSelector(KCS.load(SeqCst) as u16);
            frame.stack_segment = SegmentSelector(KSS.load(SeqCst) as u16);
            frame.cpu_flags = RFlags::from_bits_retain(2);
        });
    }
}
extern "x86-interrupt" fn yielded(mut f: InterruptStackFrame) {
    resume(&mut f, 8, 1);
}
extern "x86-interrupt" fn fault(mut f: InterruptStackFrame, error: PageFaultErrorCode) {
    if !matches!(error.bits(), 4 | 5)
        || Cr2::read().ok().map(|a| a.as_u64()) != Some(ADDRESS.load(SeqCst))
    {
        crate::fail("unexpected page fault");
    }
    resume(&mut f, 0, error.bits());
}

fn run(task: &Fixture, sel: (u16, u16), addr: u64) -> u64 {
    let (old, flags) = Cr3::read();
    KCS.store(CS::get_reg().0.into(), SeqCst);
    KSS.store(SS::get_reg().0.into(), SeqCst);
    ADDRESS.store(addr, SeqCst);
    RESULT.store(0, SeqCst);
    ACTIVE.store(task.ip, SeqCst);
    // SAFETY: both roots share supervisor mappings. IF stays clear. The
    // immutable fixture modifies only AL and flags and exits via our IDT.
    // This leaves other registers live and MUST NOT run third-party code.
    unsafe {
        Cr3::write(task.root, flags);
        asm!("mov [{sp}], rsp","lea rax, [rip + 2f]","mov [{ret}], rax",
            "push {ss}","push {top}","push 2","push {cs}","push {ip}","iretq","2:",
            sp=in(reg) RSP.as_ptr(),ret=in(reg) RIP.as_ptr(),
            ss=in(reg) u64::from(sel.1),top=in(reg) task.stack,
            cs=in(reg) u64::from(sel.0),ip=in(reg) task.ip,
            in("rdi") addr,out("rax") _);
        Cr3::write(old, flags);
    }
    RESULT.load(SeqCst)
}

pub(super) fn check(
    memory: &mut Memory,
    offset: u64,
    selectors: (u16, u16),
) -> Result<(), &'static str> {
    let a = memory.fixture(offset, 0)?;
    let b = memory.fixture(offset, 1)?;
    let own = a.stack - 8;
    if run(&a, selectors, own) != 1
        || run(&b, selectors, own) != 4
        || run(&b, selectors, KERNEL_TEST) != 5
        || run(&a, selectors, own) != 1
    {
        return Err("ring 3 boundary");
    }
    // SAFETY: reserved, initialized stack frames, no probe is running.
    if unsafe { (a.counter.read_volatile(), b.counter.read_volatile()) } != (2, 0) {
        return Err("probe counters");
    }
    Ok(())
}
