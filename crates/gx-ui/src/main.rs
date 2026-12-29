#![no_std]
#![no_main]
//! Native desktop client. Only the user-owned transfer window and mailbox
//! are shared with the supervisor, and only while this task is suspended.
extern crate alloc;
use aether_memory::ui::*;
use alloc::vec;
use desktop::{
    input::{Keyboard, Mouse},
    Damage, Desktop, Job, Stats,
};
use zeroize::Zeroizing;

#[global_allocator]
static ALLOC: linked_list_allocator::LockedHeap = linked_list_allocator::LockedHeap::empty();

fn call(op: u64, arg: u64) -> u64 {
    let result;
    // SAFETY: the trap preserves all registers except the integer result.
    unsafe { core::arch::asm!("int 0x80",inout("rax") op=>result,in("rdi")arg) }
    result
}
#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    call(1, 1);
    loop {
        core::hint::spin_loop();
    }
}
fn calculator(key: u8) -> Option<[u8; 48]> {
    if call(CALC, key as u64) != 48 {
        return None;
    }
    let mut out = [0; 48];
    // SAFETY: only the fixed, validated reply is read while PID 23 is stopped.
    unsafe { core::ptr::copy_nonoverlapping(SURFACE as *const u8, out.as_mut_ptr(), 48) }
    Some(out)
}
fn job(input: Job<'_>) -> Option<u64> {
    let mut result = None;
    let (op, text) = match input {
        Job::Script(s, dst) => {
            if s.is_empty() || s.len() > 96 {
                return None;
            }
            result = Some(dst);
            (SCRIPT, s)
        }
        Job::Address(s) => (ADDRESS, s),
        Job::Text(s) => (TEXT, s),
    };
    assert!(text.len() <= 8192);
    // SAFETY: this buffer is exclusively writable until the trap.
    unsafe {
        core::ptr::copy_nonoverlapping(text.as_ptr(), SURFACE as *mut u8, text.len());
    }
    let n = call(op, text.len() as u64);
    if let Some(dst) = result {
        // SAFETY: while the worker is stopped the supervisor writes at most
        // 192 bytes into this UI-owned window. No reference crosses the trap.
        unsafe {
            if n <= 192 {
                core::ptr::copy_nonoverlapping(SURFACE as *const u8, dst.as_mut_ptr(), n as usize);
            }
            core::ptr::write_bytes(SURFACE as *mut u8, 0, 192);
        }
        return (n <= 192).then_some(n);
    }
    // SAFETY: same checked window. Do not retain an extra copy of the job.
    unsafe { core::ptr::write_bytes(SURFACE as *mut u8, 0, text.len()) }
    (n != u64::MAX).then_some(n)
}

fn export(pixels: &[u32], width: usize, rect: [usize; 4]) {
    let [x, y, w, h] = rect;
    for row in y..y + h {
        let start = row * width + x;
        let src = &pixels[start..start + w];
        assert!(start + w <= SURFACE_BYTES / 4);
        // SAFETY: checked offset in the transfer window, separate from the heap.
        unsafe {
            core::ptr::copy_nonoverlapping(src.as_ptr(), (SURFACE as *mut u32).add(start), w);
        }
    }
}

#[no_mangle]
#[link_section = ".text._start"]
pub extern "C" fn _start(ptr: usize, len: usize) -> ! {
    assert_eq!(len, 40);
    // SAFETY: loader provides a private heap, read-only record and a page
    // aligned mailbox. No user references to the mailbox span a syscall.
    let init = unsafe {
        ALLOC.lock().init(HEAP as *mut u8, HEAP_BYTES);
        core::slice::from_raw_parts(ptr as *const u8, len)
    };
    let mailbox = (ptr - 4096) as *mut u8;
    let (w, h) = (get(init, 0) as usize, get(init, 4) as usize);
    let mut stats = Stats {
        usable: get64(init, 8) as usize,
        free: get64(init, 16) as usize,
        heap: HEAP_BYTES,
        used: 0,
        seconds: 0,
    };
    let mut desk = Desktop::new(w as i32, h as i32, stats);
    let rtc = get64(init, 24);
    desk.set_clock((rtc != 0).then_some(rtc), 0);
    desk.isolate(get(init, 32), get(init, 36));
    let mut keyboard = Keyboard::default();
    let mut mouse = Mouse::default();
    let mut video = vec![0u32; 320 * 180];
    let mut buf = [0u8; 4096];
    loop {
        stats.used = ALLOC.lock().used();
        let rect = match desk.redraw(stats) {
            Damage::Full => [0, 0, w, h],
            Damage::Region(r) => [r.x as usize, r.y as usize, r.w as usize, r.h as usize],
            Damage::Clock => [w - 85, 14, 85, 24],
            Damage::None => [0; 4],
        };
        export(desk.pixels(), w, rect);
        if rect[2] != 0 {
            export(desk.pixels(), w, [w - 85, 14, 85, 24]);
        }
        buf.fill(0);
        let (x, y) = desk.pointer();
        put(&mut buf, 0, x as u32);
        put(&mut buf, 4, y as u32);
        for (i, n) in rect.iter().enumerate() {
            put(&mut buf, 8 + 4 * i, *n as u32);
        }
        if let Some((id, playing)) = desk.video_session() {
            put64(&mut buf, 24, id);
            put(&mut buf, 32, playing as u32);
        }
        for (i, n) in desk.pending_ids().iter().enumerate() {
            put(&mut buf, 36 + 4 * i, *n);
        }
        put(&mut buf, 52, desk.take_switch());
        put(&mut buf, 56, desk.take_clear() as u32);
        // SAFETY: these two copies transfer a single page to the dedicated mailbox.
        unsafe {
            core::ptr::copy_nonoverlapping(buf.as_ptr(), mailbox, 4096);
        }
        call(FRAME, 0);
        unsafe {
            core::ptr::copy_nonoverlapping(mailbox, buf.as_mut_ptr(), 4096);
        }
        stats.seconds = get64(&buf, 0);
        let rtc = get64(&buf, 8);
        if rtc != 0 {
            desk.set_clock(Some(rtc), stats.seconds);
        }
        let id = get(&buf, 16);
        let size = get(&buf, 20) as usize;
        let count = get(&buf, 24) as usize;
        let flags = get(&buf, 28);
        let status = buf[32..96].split(|b| *b == 0).next().unwrap();
        desk.network_status(core::str::from_utf8(status).unwrap());
        if id != 0 {
            assert!(size <= 4096);
            // SAFETY: bounded response in the private window, used before next call.
            let page = unsafe { core::slice::from_raw_parts(SURFACE as *const u8, size) };
            desk.receive_page(id, core::str::from_utf8(page).unwrap());
            unsafe {
                core::ptr::write_bytes(SURFACE as *mut u8, 0, size);
            }
        }
        if flags & VIDEO_FAILED != 0 {
            desk.video_error();
        }
        if flags & VIDEO != 0 {
            // SAFETY: one 320x180 image in the transfer window.
            unsafe {
                core::ptr::copy_nonoverlapping(
                    SURFACE as *const u32,
                    video.as_mut_ptr(),
                    video.len(),
                );
            }
            desk.publish_video(&mut video);
        }
        if flags & CLEAR_LOCAL != 0 {
            desk.clear_local()
        }
        if flags & RESUMED != 0 {
            desk.resume_app(get(&buf, EVENT_BASE));
        }
        if flags & LOST != 0 {
            keyboard = Keyboard::default();
            mouse = Mouse::default();
            desk.cancel_input();
        }
        assert!(count <= MAX_INPUT);
        for pair in buf[EVENT_BASE..EVENT_BASE + 2 * count].as_chunks::<2>().0 {
            let [aux, b] = *pair;
            if aux != 0 {
                if let Some(event) = mouse.byte(b) {
                    desk.motion(event);
                }
            } else {
                #[cfg(feature = "fault-lab")]
                if b == 0x43 {
                    // F9 in the offline apps must fail at the syscall gate.
                    call(REQUEST, 1);
                    panic!()
                }
                #[cfg(feature = "fault-lab")]
                if b == 0x44 {
                    let _ = calculator(255);
                }
                #[cfg(feature = "fault-lab")]
                if b == 0x57 {
                    // F11 attempts a request without an address grant.
                    call(REQUEST, 1);
                    panic!()
                }
                #[cfg(feature = "fault-lab")]
                if b == 0x58 {
                    // SAFETY: dedicated lab F12 forces a user-mode illegal instruction.
                    unsafe {
                        core::arch::asm!("ud2", options(noreturn));
                    }
                }
                if let Some(key) = keyboard.byte(b) {
                    if desk.confirms_private_reset(key) {
                        call(1, 0);
                        panic!()
                    }
                    desk.key_with_worker(key, job);
                    if let Some((id, url)) = desk.take_request() {
                        let _url = Zeroizing::new(url);
                        let arg = id as u64 | ((desk.google_doh() as u64) << 32);
                        if call(REQUEST, arg) != 1 {
                            desk.receive_page(id, "");
                        }
                    }
                }
            }
            desk.attach_calculator(calculator);
        }
    }
}
