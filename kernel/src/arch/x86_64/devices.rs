//! Single CPU, bounded interrupt handlers. Only the foreground task allocates.
use super::Serial;
use alloc::boxed::Box;
use core::{
    fmt::Write,
    sync::atomic::{AtomicU16, AtomicU64, AtomicUsize, Ordering::*},
};
use x86_64::{
    instructions::{
        interrupts,
        port::Port,
        segmentation::{Segment, CS, DS, ES, SS},
        tables::load_tss,
    },
    structures::{
        gdt::{Descriptor, GlobalDescriptorTable},
        idt::{InterruptDescriptorTable, InterruptStackFrame},
        tss::TaskStateSegment,
    },
    VirtAddr,
};

const CAP: usize = 1024;
static QUEUE: [AtomicU16; CAP] = [const { AtomicU16::new(0) }; CAP];
static READ: AtomicUsize = AtomicUsize::new(0);
static WRITE: AtomicUsize = AtomicUsize::new(0);
static DROPPED: AtomicUsize = AtomicUsize::new(0);
static TICKS: AtomicU64 = AtomicU64::new(0);
static BREAKPOINTS: AtomicUsize = AtomicUsize::new(0);

pub(super) fn user_tick() {
    TICKS.fetch_add(1, Relaxed);
}
pub fn ticks() -> u64 {
    TICKS.load(Relaxed)
}
pub fn lost() -> usize {
    DROPPED.swap(0, Relaxed)
}
pub fn pop() -> Option<(bool, u8)> {
    let r = READ.load(Relaxed);
    if r == WRITE.load(Acquire) {
        return None;
    }
    // Discard the scan code before releasing the slot to the interrupt handler.
    let v = QUEUE[r].swap(0, Relaxed);
    READ.store((r + 1) % CAP, Release);
    Some((v & 256 != 0, v as u8))
}

pub fn sleep() {
    interrupts::disable();
    // A UART interrupt can arrive after Channel::poll and before sleep.
    // Check both queues with interrupts masked so we cannot miss that wakeup.
    #[cfg(not(feature = "internet"))]
    let serial = super::reader::queued();
    #[cfg(feature = "internet")]
    let serial = false;
    if READ.load(Relaxed) == WRITE.load(Relaxed) && !serial {
        interrupts::enable_and_hlt()
    } else {
        interrupts::enable()
    }
}

fn input(port: u16) -> u8 {
    // SAFETY: ring 0. Only the PIC, PIT and i8042 ports below are accessed.
    unsafe { Port::<u8>::new(port).read() }
}
fn output(port: u16, value: u8) {
    // SAFETY: same exclusive emulator devices, no other driver accesses them.
    unsafe { Port::<u8>::new(port).write(value) }
}
fn drain() {
    for _ in 0..32 {
        let status = input(0x64);
        if status & 1 == 0 {
            break;
        }
        let b = input(0x60);
        let w = WRITE.load(Relaxed);
        let next = (w + 1) % CAP;
        if next == READ.load(Acquire) || status & 0xc0 != 0 {
            DROPPED.fetch_add(1, Relaxed);
            continue;
        }
        QUEUE[w].store(b as u16 | if status & 32 != 0 { 256 } else { 0 }, Relaxed);
        WRITE.store(next, Release);
    }
}

#[cfg(not(feature = "internet"))]
pub(super) fn enable_reader_irq() {
    interrupts::without_interrupts(|| output(0x21, 0xf0));
}

fn interrupt(frame: InterruptStackFrame, vector: u8, code: Option<u64>) {
    match vector {
        3 => {
            BREAKPOINTS.fetch_add(1, Relaxed);
            return;
        }
        32 => {
            TICKS.fetch_add(1, Relaxed);
        }
        33 | 44 => drain(),
        #[cfg(not(feature = "internet"))]
        35 => super::reader::drain(),
        39 => return, // spurious IRQ7
        47 => {
            output(0x20, 0x20);
            return;
        }
        _ => {
            let _ = writeln!(
                Serial,
                "AETHER_FAIL exception {} rip={:?} code={:?}",
                vector, frame.instruction_pointer, code
            );
            super::halt()
        }
    }
    if vector >= 40 {
        output(0xa0, 0x20)
    }
    output(0x20, 0x20);
}

extern "x86-interrupt" fn double_fault(_: InterruptStackFrame, _: u64) -> ! {
    crate::fail("double fault")
}
fn tables() -> (u16, u16) {
    let stack = Box::leak(alloc::vec![0u128;2048].into_boxed_slice());
    let mut tss = TaskStateSegment::new();
    tss.interrupt_stack_table[0] =
        VirtAddr::from_ptr(stack.as_ptr()) + core::mem::size_of_val(stack) as u64;
    let entry_stack = Box::leak(alloc::vec![0u128;2048].into_boxed_slice());
    tss.privilege_stack_table[0] =
        VirtAddr::from_ptr(entry_stack.as_ptr()) + core::mem::size_of_val(entry_stack) as u64;
    let gdt = Box::leak(Box::new(GlobalDescriptorTable::new()));
    let code = gdt.append(Descriptor::kernel_code_segment());
    let data = gdt.append(Descriptor::kernel_data_segment());
    let user_code = gdt.append(Descriptor::user_code_segment());
    let user_data = gdt.append(Descriptor::user_data_segment());
    let task = gdt.append(Descriptor::tss_segment(Box::leak(Box::new(tss))));
    gdt.load();
    // SAFETY: selectors refer to permanently allocated ring-0 descriptors.
    unsafe {
        CS::set_reg(code);
        SS::set_reg(data);
        DS::set_reg(data);
        ES::set_reg(data);
        load_tss(task);
    }
    let idt = Box::leak(Box::new(InterruptDescriptorTable::new()));
    x86_64::set_general_handler!(idt, interrupt, 0..48);
    // SAFETY: TSS IST slot zero owns a distinct aligned 32 KiB stack.
    unsafe {
        idt.double_fault
            .set_handler_fn(double_fault)
            .set_stack_index(0);
    }
    super::isolation::install(idt);
    idt.load();
    (user_code.0, user_data.0)
}

fn send(port: u16, data: u8) -> Result<(), &'static str> {
    for _ in 0..100_000 {
        if input(0x64) & 2 == 0 {
            output(port, data);
            return Ok(());
        }
    }
    Err("i8042 write timeout")
}
fn receive() -> Result<u8, &'static str> {
    for _ in 0..100_000 {
        if input(0x64) & 1 != 0 {
            return Ok(input(0x60));
        }
    }
    Err("i8042 read timeout")
}
fn device(mouse: bool, data: u8) -> Result<(), &'static str> {
    for _ in 0..3 {
        if mouse {
            send(0x64, 0xd4)?
        }
        send(0x60, data)?;
        match receive()? {
            0xfa => return Ok(()),
            0xfe => continue,
            _ => break,
        }
    }
    Err("PS/2 missing ACK")
}
fn ps2() -> Result<(), &'static str> {
    send(0x64, 0xad)?;
    send(0x64, 0xa7)?;
    for _ in 0..64 {
        if input(0x64) & 1 == 0 {
            break;
        }
        input(0x60);
    }
    send(0x64, 0x20)?;
    let mode = (receive()? & !0x33) | 0x40; // translated set 1, interrupts masked
    send(0x64, 0x60)?;
    send(0x60, mode)?;
    send(0x64, 0xae)?;
    send(0x64, 0xa8)?;
    device(false, 0xf4)?;
    device(true, 0xf6)?; // standard 3-byte packets
    device(true, 0xf4)?;
    send(0x64, 0x60)?;
    send(0x60, mode | 3)
}

pub fn init(memory: &mut super::memory::Memory, offset: u64) -> Result<(u16, u16), &'static str> {
    let selectors = tables();
    interrupts::int3();
    if BREAKPOINTS.load(Relaxed) != 1 {
        return Err("breakpoint test");
    }
    // Remap the two cascaded PICs and leave all lines masked during setup.
    for (p, v) in [
        (0x20, 0x11),
        (0xa0, 0x11),
        (0x21, 32),
        (0xa1, 40),
        (0x21, 4),
        (0xa1, 2),
        (0x21, 1),
        (0xa1, 1),
        (0x21, 255),
        (0xa1, 255),
    ] {
        output(p, v)
    }
    ps2()?;
    let divisor = 11932u16; // 1.193182 MHz / 11932 ~= 100 Hz
    output(0x43, 0x36);
    output(0x40, divisor as u8);
    output(0x40, (divisor >> 8) as u8);
    output(0x21, 0xfe); // PIT only during the isolated process check
    super::isolation::check(memory, offset, selectors)?;
    output(0xa1, 0xef); // IRQ12
    output(0x21, 0xf8); // PIT, keyboard, cascade
    interrupts::enable();
    while ticks() < 3 {
        sleep()
    }
    Ok(selectors)
}
