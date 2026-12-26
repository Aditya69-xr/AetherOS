#![forbid(unsafe_code)]

/// Only a single, complete desktop boot is accepted. Unfinished writes are pending.
/// Serial logging by the loader is disabled, so a prefix or second boot is a fault.
pub fn inspect(text: &str) -> Result<Option<(usize, usize)>, &'static str> {
    let lower = text.to_ascii_lowercase();
    if lower.contains("panic") || lower.contains("aether_fail") {
        return Err("guest reported a failure");
    }
    if text.len() > 320 || !text.is_ascii() {
        return Err("unexpected serial output");
    }
    let mut lines = text.split_inclusive('\n');
    let mut next = || {
        lines
            .next()
            .and_then(|s| s.strip_suffix('\n'))
            .map(|s| s.strip_suffix('\r').unwrap_or(s))
    };
    for marker in ["BOOT_ENTRY", "SERIAL_OK"] {
        match next() {
            None => return Ok(None),
            Some(line) if line == marker => (),
            _ => return Err("unexpected boot marker"),
        }
    }
    let Some(frame) = next() else {
        return Ok(None);
    };
    let (w, h) = frame
        .strip_prefix("FRAMEBUFFER_OK ")
        .and_then(|s| s.split_once('x'))
        .ok_or("invalid framebuffer marker")?;
    let dims = (dimension(w)?, dimension(h)?);
    if !(640..=1920).contains(&dims.0) || !(400..=1080).contains(&dims.1) {
        return Err("unsupported dimensions");
    }
    let Some(mem) = next() else { return Ok(None) };
    memory(mem)?;
    match next() {
        None => return Ok(None),
        Some("M4_OK elf=7 faults=4 resumed=1 budget=1 denied=1 freed=7 routes=7 init=1 ipc=1") => {}
        _ => return Err("missing isolation check"),
    }
    let Some(irq) = next() else { return Ok(None) };
    let timer = irq
        .strip_prefix("IRQ_OK breakpoint=1 timer=")
        .and_then(|s| s.strip_suffix(" ps2=2"))
        .and_then(|s| s.parse::<u64>().ok());
    if timer.is_none_or(|n| n < 3) {
        return Err("interrupt test missing");
    }
    for marker in ["NOTES_OK disk", "DESKTOP_OK"] {
        match next() {
            None => return Ok(None),
            Some(line) if line == marker => (),
            _ => return Err("missing disk or desktop"),
        }
    }
    match next() {
        None => Ok(None),
        Some("AETHER_READY") if lines.next().is_none() => Ok(Some(dims)),
        _ => Err("unexpected data at READY"),
    }
}

pub fn memory(line: &str) -> Result<(usize, usize), &'static str> {
    let (usable, free) = line
        .strip_prefix("MEMORY_OK ")
        .and_then(|s| s.split_once(' '))
        .ok_or("missing memory report")?;
    let parse = |s: &str| s.parse::<usize>().map_err(|_| "invalid memory report");
    let (usable, free) = (parse(usable)?, parse(free)?);
    if !usable.is_multiple_of(4096)
        || !free.is_multiple_of(4096)
        || usable > 2048 * 1024 * 1024
        || usable.saturating_sub(free) < 24 * 1024 * 1024
    {
        return Err("inconsistent frame counts");
    }
    Ok((usable, free))
}

fn dimension(s: &str) -> Result<usize, &'static str> {
    if !s.starts_with('0') && s.bytes().all(|c| c.is_ascii_digit()) {
        if let Ok(n @ 1..=16384) = s.parse() {
            return Ok(n);
        }
    }
    Err("invalid display dimensions")
}

#[cfg(test)]
mod tests {
    use super::*;
    const GOOD: &str = "BOOT_ENTRY\nSERIAL_OK\nFRAMEBUFFER_OK 1024x768\nMEMORY_OK 262287360 237064192\nM4_OK elf=7 faults=4 resumed=1 budget=1 denied=1 freed=7 routes=7 init=1 ipc=1\nIRQ_OK breakpoint=1 timer=3 ps2=2\nNOTES_OK disk\nDESKTOP_OK\nAETHER_READY\n";

    #[test]
    fn accepts_only_complete_records() {
        for text in [GOOD.to_owned(), GOOD.replace('\n', "\r\n")] {
            for i in 0..text.len() {
                assert_eq!(inspect(&text[..i]), Ok(None));
            }
            assert_eq!(inspect(&text), Ok(Some((1024, 768))));
        }
    }

    #[test]
    fn rejects_malformed_dimensions() {
        for bad in [
            "0x0",
            "-1x3",
            "3x+3",
            "1X2",
            "01x3",
            "1x",
            "x1",
            "1x1x1",
            "1x99999999999999999999999",
            "1x16385",
        ] {
            assert!(inspect(&GOOD.replace("1024x768", bad)).is_err());
        }
    }

    #[test]
    fn rejects_wrong_order_duplicate_or_contaminated_log() {
        for text in [
            GOOD.replace("SERIAL_OK\n", ""),
            GOOD.replace("BOOT_ENTRY", "boot_entry"),
            GOOD.repeat(2),
            GOOD.replace("disk", "ram"),
            GOOD.replace("timer=3", "timer=0"),
            GOOD.replace("faults=4", "faults=0"),
            GOOD.replace("resumed=1", "resumed=0"),
            GOOD.replace("ipc=1", "ipc=0"),
            GOOD.replace("routes=7", "routes=0"),
            GOOD.replace("freed=7", "freed=6"),
            GOOD.replace("262287360", "4096"),
            GOOD.replace("DESKTOP_OK\n", ""),
            format!("garbage\n{GOOD}"),
            format!("{GOOD}B"),
            "AETHER_READY\n".into(),
            GOOD.replace("SERIAL_OK", "AETHER_READY"),
        ] {
            assert!(inspect(&text).is_err());
        }
    }

    #[test]
    fn rejects_early_and_late_failures() {
        for failure in ["AETHER_FAIL", "Panic", "kernel panic"] {
            assert!(inspect(failure).is_err());
            assert!(inspect(&format!("{GOOD}{failure}")).is_err());
        }
    }
}
