//! CMOS clock, read during boot and periodically by the foreground loop.
use x86_64::instructions::port::Port;
fn reg(index: u8) -> u8 {
    // SAFETY: single CPU, no interrupt handler uses CMOS. Use only RTC registers and keep NMI enabled.
    unsafe {
        Port::<u8>::new(0x70).write(index);
        Port::<u8>::new(0x71).read()
    }
}
pub fn read() -> Option<u64> {
    for _ in 0..256 {
        if reg(10) & 128 != 0 {
            continue;
        }
        let flags = reg(11);
        let [s, m, h, day, month, year] = [0, 2, 4, 7, 8, 9].map(reg);
        if reg(10) & 128 != 0 || reg(0) != s {
            continue;
        }
        if flags & 4 == 0
            && [s, m, h & 127, day, month, year]
                .iter()
                .any(|b| b >> 4 > 9 || b & 15 > 9)
        {
            continue;
        }
        let decode = |v: u8| {
            if flags & 4 != 0 {
                v as u64
            } else {
                u64::from(v / 16) * 10 + u64::from(v & 15)
            }
        };
        let mut hour = decode(h & 127);
        if flags & 2 == 0 {
            if !(1..=12).contains(&hour) {
                continue;
            }
            hour = hour % 12 + if h & 128 != 0 { 12 } else { 0 }
        } else if h & 128 != 0 {
            continue;
        }
        let (min, sec) = (decode(m), decode(s));
        if !(1..=12).contains(&decode(month))
            || !(1..=31).contains(&decode(day))
            || decode(year) > 99
        {
            continue;
        }
        let date = (2000 + decode(year)) * 10000 + decode(month) * 100 + decode(day);
        if hour < 24 && min < 60 && sec < 60 {
            return Some(date * 100000 + hour * 3600 + min * 60 + sec);
        }
    }
    None
}
