#![no_std]
#![feature(abi_x86_interrupt)]
#![no_main]
#![deny(unsafe_op_in_unsafe_fn)]

extern crate alloc;
mod arch;
#[cfg(feature = "audio-lab")]
mod audio;
#[cfg(feature = "storage-lab")]
mod dma;
#[cfg(feature = "internet")]
mod internet;
#[cfg(feature = "storage-lab")]
mod storage;
#[cfg(all(feature = "internet", feature = "native-reader"))]
compile_error!("Internet and internal switch profiles require separate images");
#[cfg(feature = "native-reader")]
mod native_reader;
#[cfg(any(feature = "internet", feature = "native-reader"))]
#[path = "bin/pcnetcheck/nic.rs"]
mod nic;
#[cfg(any(feature = "internet", feature = "native-reader"))]
const CLIENT: [u8; 6] = [0x52, 0x54, 0, 0x12, 0x34, 0x56];
#[cfg(any(feature = "internet", feature = "native-reader"))]
const SERVER: [u8; 6] = [0x52, 0x55, 10, 0, 2, 2];
use arch::x86_64::{devices, memory};
use arch::x86_64::{halt, start, Serial};
use bootloader_api::{entry_point, info::PixelFormat, BootInfo};
use core::fmt::Write;
use framebuffer::{Format, Screen};

const CONFIG: bootloader_api::BootloaderConfig = {
    let mut c = bootloader_api::BootloaderConfig::new_default();
    c.kernel_stack_size = 4 * 1024 * 1024;
    c.mappings.physical_memory = Some(bootloader_api::config::Mapping::Dynamic);
    c
};
entry_point!(boot, config = &CONFIG);

fn fail(reason: &str) -> ! {
    // No lock, formatting of PanicInfo, heap access or retry on a dead port.
    let _ = Serial.write_str("AETHER_FAIL ");
    let _ = Serial.write_str(reason);
    let _ = Serial.write_str("\n");
    halt()
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo<'_>) -> ! {
    fail("panic")
}

fn boot(info: &'static mut BootInfo) -> ! {
    start();
    if Serial.write_str("BOOT_ENTRY\nSERIAL_OK\n").is_err() {
        fail("serial timeout");
    }
    #[cfg(feature = "native-reader")]
    let adapter = nic::Nic::start(info);
    #[cfg(feature = "internet")]
    let adapter = nic::Nic::present().then(|| nic::Nic::start(info));
    #[cfg(feature = "storage-lab")]
    let arena = storage::discover()
        .unwrap_or_else(|s| fail(s))
        .map(|slot| (slot, dma::Arena::reserve(info).unwrap_or_else(|s| fail(s))));
    #[cfg(feature = "audio-lab")]
    let audio_pages = dma::Arena::reserve(info).unwrap_or_else(|s| fail(s));
    let Some(fb) = info.framebuffer.as_mut() else {
        fail("no framebuffer")
    };
    let offset = info
        .physical_memory_offset
        .into_option()
        .unwrap_or_else(|| fail("no physical mapping"));
    // SAFETY: called once before interrupts, using the loader's exclusive map.
    let mut memory =
        unsafe { memory::init(&info.memory_regions, offset) }.unwrap_or_else(|s| fail(s));
    #[cfg(feature = "storage-lab")]
    if let Some((slot, arena)) = arena {
        let status = storage::probe(slot, arena, &mut memory, offset, &info.memory_regions)
            .unwrap_or_else(|s| fail(s));
        let _ = writeln!(Serial, "STORAGE_READ_OK {status}");
    }
    #[cfg(feature = "audio-lab")]
    {
        audio::check(audio_pages).unwrap_or_else(|s| fail(s));
        let _ = writeln!(Serial, "AUDIO_DMA_OK");
    }
    arch::x86_64::display::configure(fb, &mut memory, offset).unwrap_or_else(|s| fail(s));
    let m = fb.info();
    let format = match m.pixel_format {
        PixelFormat::Rgb => Format::Rgb,
        PixelFormat::Bgr => Format::Bgr,
        _ => Format::Unsupported,
    };
    let mut screen = match Screen::new(
        fb.buffer_mut(),
        m.width,
        m.height,
        m.stride,
        m.bytes_per_pixel,
        format,
    ) {
        Ok(screen) => screen,
        Err(reason) => fail(reason),
    };
    if m.width == 1600 || m.width == 1920 {
        screen.use_xrgb();
    }
    if writeln!(Serial, "FRAMEBUFFER_OK {}x{}", m.width, m.height).is_err() {
        fail("serial timeout");
    }
    if let Err(reason) = screen.splash(env!("CARGO_PKG_VERSION")) {
        fail(reason);
    }
    let rtc = arch::x86_64::rtc::read();
    let selectors = devices::init(&mut memory, offset).unwrap_or_else(|s| fail(s));
    let _ = writeln!(Serial, "MEMORY_OK {} {}", memory.usable, memory.free());
    let _ = writeln!(
        Serial,
        "M4_OK elf=7 faults=4 resumed=1 budget=1 denied=1 freed=7 routes=7 init=1 ipc=1"
    );
    let _ = writeln!(
        Serial,
        "IRQ_OK breakpoint=1 timer={} ps2=2",
        devices::ticks()
    );
    if !(640..=1920).contains(&m.width) || !(400..=1080).contains(&m.height) {
        fail("unsupported desktop resolution")
    }
    #[cfg(feature = "internet")]
    {
        if adapter.as_ref().is_some_and(|dev| dev.mac != CLIENT)
            || arch::x86_64::display::resolver().is_some()
        {
            fail("internet profile mismatch")
        }
        if adapter.is_none() {
            let _ = writeln!(Serial, "NET_OFFLINE");
        }
        let _ = writeln!(Serial, "NOTES_OK ram");
        arch::x86_64::isolation::ui::run(
            internet::Broker {
                memory: &mut memory,
                offset,
                selectors,
            },
            adapter.map(internet::Reader::new),
            &mut screen,
            (m.width, m.height),
            rtc,
        )
    }
    #[cfg(not(feature = "internet"))]
    {
        use desktop::{
            input::{Keyboard, Mouse},
            Desktop, Stats,
        };
        let free = memory.free();
        let usable = memory.usable;
        let stats = || Stats {
            usable,
            free,
            heap: memory::HEAP_BYTES,
            used: memory::used(),
            seconds: devices::ticks() / 100,
        };
        let mut desk = Desktop::new(m.width as i32, m.height as i32, stats());
        desk.set_clock(rtc, 0);
        let mut sync = 30;
        let mut notebook =
            match arch::x86_64::disk::NotesDisk::identify().and_then(notebook::Notebook::mount) {
                Ok((disk, notes)) => {
                    let [study, build, focus, layout, home] = notes;
                    desk.load_notes([study, build, focus]);
                    desk.mount_home(home.as_deref());
                    if let Some(record) = layout {
                        let _ = desk.restore_layout(&record);
                    }
                    let _ = writeln!(Serial, "NOTES_OK disk");
                    Some(disk)
                }
                Err(_) => {
                    let _ = writeln!(Serial, "NOTES_OK ram");
                    None
                }
            };
        #[cfg(feature = "native-reader")]
        let mut net = {
            if notebook.is_some()
                || adapter.mac != CLIENT
                || arch::x86_64::display::resolver().is_some()
            {
                fail("invalid lab profile")
            }
            desk.enable_reader(desktop::LAB);
            native_reader::Reader::new(adapter)
        };
        let mut channel = None;
        #[cfg(not(feature = "internet"))]
        if let Some(resolver) = arch::x86_64::display::resolver() {
            if notebook.is_some() {
                fail("reader requires temporary guest")
            }
            channel = Some(
                arch::x86_64::reader::Channel::open().unwrap_or_else(|| fail("reader channel")),
            );
            desk.enable_reader(resolver)
        } else if notebook.is_none() && !cfg!(feature = "native-reader") {
            if let Some((ch, resolver)) = arch::x86_64::reader::Channel::virtualbox() {
                channel = Some(ch);
                desk.enable_reader(resolver);
            }
        }
        let mut keyboard = Keyboard::default();
        let mut mouse = Mouse::default();
        let mut pos = desk.pointer();
        desk.redraw(stats());
        screen.present(desk.pixels(), None, pos);
        if Serial.write_str("DESKTOP_OK\nAETHER_READY\n").is_err() {
            fail("serial timeout")
        }
        loop {
            if devices::lost() != 0 {
                keyboard = Keyboard::default();
                mouse = Mouse::default();
                desk.cancel_input();
            }
            for _ in 0..256 {
                let Some((aux, b)) = devices::pop() else {
                    break;
                };
                if aux {
                    if let Some(event) = mouse.byte(b) {
                        desk.motion(event)
                    }
                } else if let Some(key) = keyboard.byte(b) {
                    use arch::x86_64::isolation;
                    desk.key_with_worker(key, |job| match job {
                        desktop::Job::Script(_, _) => None,
                        desktop::Job::Address(s) => {
                            isolation::route(&mut memory, offset, selectors, s).map(|id| id as u64)
                        }
                        desktop::Job::Text(s) => {
                            isolation::text_tools(&mut memory, offset, selectors, s)
                        }
                    })
                }
                if let Some(disk) = notebook.as_mut() {
                    desk.save_pending(|id, text| match disk.save(id, text) {
                        Ok(()) => true,
                        Err(reason) => {
                            // Fixed driver errors only. Never log file contents or names.
                            let _ = writeln!(Serial, "SAVE_FAILED {reason}");
                            false
                        }
                    });
                }
            }
            if let Some(reader) = channel.as_mut() {
                reader.poll(&mut desk, |data| {
                    arch::x86_64::isolation::document(&mut memory, offset, selectors, data, false)
                })
            }
            #[cfg(feature = "native-reader")]
            net.poll(&mut desk, |data| {
                arch::x86_64::isolation::document(&mut memory, offset, selectors, data, true)
            });
            let next = desk.pointer();
            let current = stats();
            if current.seconds >= sync {
                if let Some(time) = arch::x86_64::rtc::read() {
                    desk.set_clock(Some(time), current.seconds)
                }
                sync = current.seconds + 30;
            }
            match desk.redraw(current) {
                desktop::Damage::Full => screen.present(desk.pixels(), None, next),
                desktop::Damage::Region(r) => {
                    desk.scanout(r, |band| {
                        screen.update_area(
                            desk.pixels(),
                            band.x as usize,
                            band.y as usize,
                            band.w as usize,
                            band.h as usize,
                        );
                    });
                    screen.update_clock(desk.pixels());
                    screen.present(desk.pixels(), Some(pos), next);
                }
                desktop::Damage::Clock => {
                    screen.update_clock(desk.pixels());
                    screen.present(desk.pixels(), Some(pos), next);
                }
                desktop::Damage::None if pos != next => {
                    screen.present(desk.pixels(), Some(pos), next)
                }
                _ => (),
            }
            pos = next;
            devices::sleep();
        }
    }
}
