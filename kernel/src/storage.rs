//! Read-only boot probe except in the dedicated journal lab. Approved virtual PCI controllers, 512-byte sectors.
//! All command and data pages remain reserved even on a timeout.
use super::{memory::Memory, Serial};
use bootloader_api::info::MemoryRegionKind;
use core::fmt::Write;
use core::sync::atomic::{fence, Ordering};
use x86_64::instructions::port::Port;
type Result<T> = core::result::Result<T, &'static str>;
use super::dma::{Arena, Region};
#[cfg(all(
    feature = "journal-lab",
    any(feature = "internet", feature = "network-lab", feature = "audio-lab")
))]
compile_error!("journal lab requires its own offline image");
#[cfg(feature = "journal-lab")]
mod journal;

#[derive(Clone, Copy)]
enum Op {
    Read,
    #[cfg(feature = "journal-lab")]
    Write,
    #[cfg(feature = "journal-lab")]
    Flush,
}
const LAB_SECTORS: u32 = if cfg!(feature = "journal-lab") {
    8320
} else {
    4224
};
const DATA: usize = 4 * 4096;
fn config(slot: u32, reg: u32) -> u32 {
    // SAFETY: bus 0 function 0 on the single-core virtual test platform.
    unsafe {
        Port::new(0xcf8).write(0x80000000u32 | (slot << 11) | reg);
        Port::new(0xcfc).read()
    }
}
// Only bus zero, function zero, and explicitly supported virtual controllers.
// Do not attempt a controller reset if the boot device is ambiguous.
pub fn discover() -> Result<Option<u32>> {
    let mut selected = None;
    for slot in 0..32 {
        let id = config(slot, 0);
        if id == u32::MAX {
            continue;
        }
        let class = config(slot, 8) >> 8;
        if !matches!(class, 0x010601 | 0x010802) {
            continue;
        }
        let known = if cfg!(feature = "internet") {
            (id, class) == (0x28298086, 0x010601)
        } else {
            matches!((id, class), (0x29228086, 0x010601) | (0x00101b36, 0x010802))
        };
        if !known || (cfg!(feature = "journal-lab") && slot != 5) {
            return Err("unsupported storage");
        }
        if selected.replace(slot).is_some() {
            return Err("ambiguous storage");
        }
    }
    if selected.is_none() && !cfg!(feature = "internet") {
        return Err("storage missing");
    }
    Ok(selected)
}
pub fn probe(
    slot: u32,
    a: Arena,
    m: &mut Memory,
    offset: u64,
    regions: &[bootloader_api::info::MemoryRegion],
) -> Result<&'static str> {
    let pci = |reg| config(slot, reg);
    let _ = writeln!(Serial, "STORAGE_SLOT {slot}");
    let _ = writeln!(
        Serial,
        "STORAGE_PCI {:x} {:x} {:x} {:x}",
        pci(0),
        pci(8),
        pci(0x10),
        pci(0x14)
    );
    let (name, bar, pages) = match (pci(0), pci(8) >> 8) {
        (0x28298086, 0x010601) if cfg!(feature = "internet") => ("AHCI", pci(0x24), 1),
        (0x29228086, 0x010601) if !cfg!(feature = "internet") => ("AHCI", pci(0x24), 1),
        (0x00101b36, 0x010802) if !cfg!(feature = "internet") && pci(0x10) & 6 == 4 => {
            ("NVME", pci(0x10), 2)
        }
        _ => return Err("storage controller"),
    };
    if bar & 1 != 0 {
        return Err("storage IO BAR");
    }
    let addr = (bar & !15) as u64
        | if pages == 2 {
            (pci(0x14) as u64) << 32
        } else {
            0
        };
    let _ = writeln!(Serial, "STORAGE_BAR {name} {addr:x}");
    if addr >= 1 << 48 {
        return Err("BAR range");
    }
    if regions.iter().any(|r| {
        r.kind == MemoryRegionKind::Usable
            && r.start < (addr & !4095) + pages * 4096
            && r.end > (addr & !4095)
    }) {
        return Err("storage RAM overlap");
    }
    if !addr.is_multiple_of(if pages == 2 { 4096 } else { 1024 }) {
        return Err("storage alignment");
    }
    // SAFETY: controller and BAR checked above, exclusive early initialization.
    let base = unsafe { m.map_controller(offset, addr, pages) }?;
    let regs = Region {
        ptr: base as *mut u8,
        size: if pages == 1 { 1024 } else { 8192 },
    };
    let command = pci(4) as u16;
    // SAFETY: only enable MMIO and bus mastering on this dedicated test controller.
    unsafe { Port::new(0xcfc).write(command | 6u16) }
    if pages == 1 {
        ahci(&regs, &a)?
    } else {
        nvme(&regs, &a)?
    }
    let _ = writeln!(Serial, "GPT_MIRRORS_OK");
    Ok(name)
}
fn ahci(r: &Region, a: &Arena) -> Result<()> {
    // Port zero. Quiesce firmware DMA before installing CLB and FB.
    r.put(4, 1 << 31);
    if r.get(12) & 1 == 0 || r.get(0x128) & 15 != 3 {
        return Err("AHCI absent");
    }
    r.put(0x114, 0);
    r.put(0x118, r.get(0x118) & !1);
    r.wait(0x118, 1 << 15, 0)?;
    r.put(0x118, r.get(0x118) & !16);
    r.wait(0x118, 1 << 14, 0)?;
    r.put(0x100, a.phys);
    r.put(0x104, 0);
    r.put(0x108, a.phys + 1024);
    r.put(0x10c, 0);
    r.put(0x130, u32::MAX);
    r.put(0x110, u32::MAX);
    let d = &a.buf;
    d.put(8, a.phys + 2048);
    d.put(2176, a.phys + DATA as u32);
    d.put(2188, 511);
    r.put(0x118, r.get(0x118) | 16);
    r.wait(0x120, 0x88, 0)?;
    r.put(0x118, r.get(0x118) | 1);
    let issue = |command: u32, write: u32, transfer: u32, lba: u32| -> Result<()> {
        // DMA EXT uses one PRDT entry. FLUSH CACHE EXT has no payload.
        d.put(0, 5 | (write << 6) | (transfer << 16));
        d.put(2048, (command << 16) | 0x8027);
        d.put(2060, if command == 0xec { 0 } else { transfer });
        r.wait(0x120, 0x88, 0)?;
        d.put(4, 0);
        // LBA48 splits the low and high three-byte fields across FIS words.
        d.put(
            2052,
            if transfer == 0 || command == 0xec {
                0
            } else {
                0x40000000 | (lba & 0xffffff)
            },
        );
        d.put(2056, lba >> 24);
        r.put(0x110, u32::MAX);
        fence(Ordering::Release);
        r.put(0x138, 1);
        r.wait(0x138, 1, 0)?;
        fence(Ordering::Acquire);
        if r.get(0x110) & 0x7d000000 != 0 || r.get(0x120) & 1 != 0 || d.get(4) != 512 * transfer {
            return Err("AHCI command");
        }
        Ok(())
    };
    let sectors = {
        issue(0xec, 0, 1, 0)?;
        // IDENTIFY DEVICE words 83, 100..103 and 106. The driver only
        // addresses 512-byte logical sectors and at most u32::MAX blocks.
        let word83 = d.get(DATA + 164) >> 16;
        let word106 = d.get(DATA + 212) & 0xffff;
        if word83 & 0xc400 != 0x4400
            || d.get(DATA + 204) != 0
            || (word106 & 0xc000 == 0x4000 && word106 & 0x1000 != 0)
        {
            return Err("AHCI format");
        }
        d.get(DATA + 200)
    };
    access(a, sectors, |op, lba| {
        let (command, write, transfer) = match op {
            Op::Read => (0x25, 0, 1),
            #[cfg(feature = "journal-lab")]
            Op::Write => (0x35, 1, 1),
            #[cfg(feature = "journal-lab")]
            Op::Flush => (0xea, 0, 0),
        };
        issue(command, write, transfer, lba)
    })
}
fn nvme(r: &Region, a: &Arena) -> Result<()> {
    if r.get(0) & 65535 < 7 || r.get(4) & 0xf000f != 0 {
        return Err("NVME geometry");
    }
    r.put(0x14, 0);
    r.wait(0x1c, 1, 0)?;
    r.put(0xc, u32::MAX);
    r.put(0x24, 7 | (7 << 16));
    r.put(0x28, a.phys);
    r.put(0x2c, 0);
    r.put(0x30, a.phys + 4096);
    r.put(0x34, 0);
    r.put(0x14, 0x460001);
    r.wait(0x1c, 3, 1)?;
    let d = &a.buf;
    // One command in flight per queue. The expected phase flips at each wrap.
    let submit =
        |q: usize, slot: usize, op: u32, ns: u32, prp: u32, c10: u32, c11: u32| -> Result<()> {
            let phase = 1 - ((slot as u32 / 8) & 1);
            let cid = slot as u32 + 1;
            let slot = slot % 8;
            let next = (slot as u32 + 1) % 8;
            let sq = q * 8192 + slot * 64;
            let cq = q * 8192 + 4096 + slot * 16;

            d.put(sq, op | (cid << 16));
            d.put(sq + 4, ns);
            d.put(sq + 24, prp);
            d.put(sq + 40, c10);
            d.put(sq + 44, c11);
            fence(Ordering::Release);
            r.put(0x1000 + q * 8, next);
            d.wait(cq + 12, 1 << 16, phase << 16)?;
            fence(Ordering::Acquire);
            if d.get(cq + 12) != cid | (phase << 16) || d.get(cq + 8) >> 16 != q as u32 {
                return Err("NVME completion");
            }
            r.put(0x1004 + q * 8, next);
            Ok(())
        };
    let data = a.phys + DATA as u32;
    submit(0, 0, 6, 1, data, 0, 0)?;
    // NSFEAT, NLBAF, FLBAS, MC occupy consecutive bytes at offset 24.
    let format = d.get(DATA + 24);
    let active = (format >> 16) & 255;
    let index = (active & 15) | ((active >> 1) & 48);
    let sectors = d.get(DATA);
    if d.get(DATA + 4) != 0
        || active & 0x90 != 0
        || index > ((format >> 8) & 255)
        || d.get(DATA + 128 + index as usize * 4) & 0xffffff != 0x090000
    {
        return Err("NVME format");
    }
    submit(0, 1, 5, 0, a.phys + 12288, 0x70001, 1)?;
    submit(0, 2, 1, 0, a.phys + 8192, 0x70001, 0x10001)?;
    let mut slot = 0;
    access(a, sectors, |op, lba| {
        let (cmd, ptr) = match op {
            Op::Read => (2, data),
            #[cfg(feature = "journal-lab")]
            Op::Write => (1, data),
            #[cfg(feature = "journal-lab")]
            Op::Flush => (0, 0),
        };
        submit(1, slot, cmd, 1, ptr, lba, 0)?;
        slot += 1;
        Ok(())
    })
}
fn access(a: &Arena, sectors: u32, mut command: impl FnMut(Op, u32) -> Result<()>) -> Result<()> {
    if (cfg!(feature = "internet") && sectors < 2048 + 8192 + 33)
        || sectors < LAB_SECTORS
        || (sectors != LAB_SECTORS && sectors < 2048 + 4096 + 33)
        || (cfg!(feature = "journal-lab") && sectors != LAB_SECTORS)
    {
        return Err("storage capacity");
    }
    let _ = writeln!(Serial, "STORAGE_SECTORS {sectors}");
    verify(a, sectors, |lba| command(Op::Read, lba))?;
    #[cfg(feature = "journal-lab")]
    journal::run(a, command)?;
    Ok(())
}
// Keep the ESP fixed and bind both GPT headers to device capacity. Filesystem offsets are constrained
// to the validated ESP and the DMA buffer never comes from disk metadata.
#[cfg(feature = "journal-lab")]
use journal::valid_tail;
#[cfg(not(feature = "journal-lab"))]
fn valid_tail(t: &[u8]) -> bool {
    t.iter().all(|&x| x == 0)
}
fn verify(a: &Arena, sectors: u32, mut submit: impl FnMut(u32) -> Result<()>) -> Result<()> {
    let (last, esp, count) = if cfg!(feature = "internet") {
        (sectors - 1, 2048u32, 8192u32)
    } else {
        (
            sectors - 1,
            if sectors == LAB_SECTORS { 34 } else { 2048 },
            4096,
        )
    };
    let mut read = |lba: u32| -> Result<[u8; 512]> {
        if lba > last {
            return Err("device bounds");
        }
        submit(lba)?;
        fence(Ordering::Acquire);
        let mut buf = [0; 512];
        for (i, b) in buf.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            b.copy_from_slice(&a.buf.get(DATA + i * 4).to_le_bytes());
        }
        Ok(buf)
    };
    const CRC: crc::Crc<u32> = crc::Crc::<u32>::new(&crc::CRC_32_ISO_HDLC);
    // Require the single protective entry generated by Aether. Reject
    // hybrid layouts before any journal command can be submitted.
    let mbr = read(0)?;
    if mbr[510..] != [0x55, 0xaa]
        || mbr[446] != 0
        || mbr[450] != 0xee
        || mbr[454..458] != 1u32.to_le_bytes()
        || mbr[458..462] != last.to_le_bytes()
        || mbr[462..510].iter().any(|&v| v != 0)
    {
        return Err("protective MBR");
    }
    let mut guid = [0; 16];
    let mut table = [0; 16384];
    for (current, other, start) in [(1, last, 2), (last, 1, last - 32)] {
        let mut h = read(current)?;
        let word = |i: usize| u64::from_le_bytes(h[i..i + 8].try_into().unwrap());
        if &h[..8] != b"EFI PART"
            || word(8) != ((92u64 << 32) | 65536)
            || h[20..24] != [0; 4]
            || h[92..].iter().any(|&v| v != 0)
            || h[56..72] == [0; 16]
            || word(24) != current as u64
            || word(32) != other as u64
            || word(40) != 34
            || word(48) != (last - 33) as u64
            || word(72) != start as u64
            || word(80) != ((128u64 << 32) | 128)
        {
            return Err("GPT layout");
        }
        let expected = u32::from_le_bytes(h[16..20].try_into().unwrap());
        h[16..20].fill(0);
        if CRC.checksum(&h[..92]) != expected {
            return Err("GPT header CRC");
        }
        if current == 1 {
            guid.copy_from_slice(&h[56..72])
        } else if guid != h[56..72] {
            return Err("GPT identity");
        }
        for (i, part) in table.as_chunks_mut::<512>().0.iter_mut().enumerate() {
            let bytes = read(start + i as u32)?;
            if current == 1 {
                part.copy_from_slice(&bytes)
            } else if *part != bytes {
                return Err("GPT mirrors");
            }
        }
        if CRC.checksum(&table).to_le_bytes() != h[88..92] {
            return Err("GPT entries CRC");
        }
    }
    if table[..16]
        != [
            0x28, 0x73, 0x2a, 0xc1, 0x1f, 0xf8, 0xd2, 0x11, 0xba, 0x4b, 0, 0xa0, 0xc9, 0x3e, 0xc9,
            0x3b,
        ]
        || table[16..32] == [0; 16]
        || table[16..32] == guid
        || table[48..56] != [0; 8]
        || table[32..40] != (esp as u64).to_le_bytes()
        || table[40..48] != ((esp + count - 1) as u64).to_le_bytes()
        || !valid_tail(&table[128..])
    {
        return Err("EFI partition");
    }
    let mut volume = aether_memory::fat12::BootVolume::open(count, |relative| {
        if relative >= count {
            return Err("ESP bounds");
        }
        let bytes = read(esp + relative)?;
        if relative == 0 {
            let hidden = if esp == 34 { 0u32 } else { esp };
            if bytes[28..32] != hidden.to_le_bytes() {
                return Err("FAT offset");
            }
        }
        Ok(bytes)
    })?;
    let mut digest = CRC.digest();
    let mut first = true;
    let size = volume.stream(&[b"EFI        ", b"BOOT       ", b"BOOTX64 EFI"], |chunk| {
        if first {
            if chunk.len() < 64 || &chunk[..2] != b"MZ" {
                return Err("EFI application");
            }
            let start = u32::from_le_bytes(chunk[60..64].try_into().unwrap()) as usize;
            let header = chunk.get(start..start + 94).ok_or("EFI PE bounds")?;
            if &header[..6] != b"PE\0\0d\x86"
                || header[24..26] != [11, 2]
                || header[92..94] != [10, 0]
            {
                return Err("EFI x64 format");
            }
            first = false;
        }
        digest.update(chunk);
        Ok(())
    })?;
    let _ = writeln!(Serial, "FAT_EFI_OK {size} {:08x}", digest.finalize());
    let mut digest = CRC.digest();
    first = true;
    let length = volume.stream(&[b"KERNEL~1   "], |bytes| {
        if first && !bytes.starts_with(b"\x7fELF\x02\x01\x01") {
            return Err("kernel header");
        }
        first = false;
        digest.update(bytes);
        Ok(())
    })?;
    let _ = writeln!(Serial, "FAT_KERNEL_OK {length} {:08x}", digest.finalize());
    Ok(())
}
