pub fn epoch(packed: u64) -> Option<u64> {
    let date = packed / 100000;
    let sec = packed % 100000;
    let (year, month, day) = (date / 10000, date / 100 % 100, date % 100);
    if !(2026..=2099).contains(&year) || !(1..=12).contains(&month) || sec >= 86400 {
        return None;
    }
    let leap = |y: u64| y % 4 == 0 && (y % 100 != 0 || y % 400 == 0);
    let months = [
        31,
        28 + u64::from(leap(year)),
        31,
        30,
        31,
        30,
        31,
        31,
        30,
        31,
        30,
        31,
    ];
    if day == 0 || day > months[month as usize - 1] {
        return None;
    }
    let years = (1970..year).map(|y| 365 + u64::from(leap(y))).sum::<u64>();
    Some((years + months[..month as usize - 1].iter().sum::<u64>() + day - 1) * 86400 + sec)
}

// Compare the CMOS clock with elapsed PIT time across connections and desktop
// restarts. Neither source is authenticated and this state lasts one boot.
#[derive(Default)]
pub struct ClockGuard {
    anchor: Option<(u64, u64)>,
    last: (u64, u64),
}
impl ClockGuard {
    pub fn exchange_time(&mut self, rtc: Option<u64>, ticks: u64, start: u64) -> Option<u64> {
        let now = self.check(rtc, ticks)?;
        within_exchange(start, now).then_some(now)
    }
    pub fn check(&mut self, rtc: Option<u64>, ticks: u64) -> Option<u64> {
        let now = epoch(rtc?)?;
        let (utc, start) = self.anchor.unwrap_or((now, ticks));
        let expected = utc + ticks.checked_sub(start)? / 100;
        // Allow second rounding and scheduling jitter, never a backwards step.
        if ticks < self.last.1 || now < self.last.0 || now + 2 < expected {
            return None;
        }
        // PIT interrupts can be lost during VM suspension.
        if self.anchor.is_none() || now > expected {
            self.anchor = Some((now, ticks));
        }
        self.last = (now, ticks);
        Some(now)
    }
}

pub fn within_exchange(start: u64, now: u64) -> bool {
    now.checked_sub(start).is_some_and(|elapsed| elapsed <= 20)
}

// The parser is untrusted. Never let it route TLS to a local service.
pub fn public(data: &[u8]) -> Option<[u8; 4]> {
    let bytes: [u8; 4] = data.try_into().ok()?;
    let [a, b, c, _] = bytes;
    let ip = core::net::Ipv4Addr::from(bytes);
    if a == 0
        || a >= 224
        || ip.is_private()
        || ip.is_loopback()
        || ip.is_link_local()
        || ip.is_documentation()
        || (a == 100 && (64..128).contains(&b))
        || (a == 198 && (18..=19).contains(&b))
        || (a == 192 && ((b == 0 && c == 0) || (b == 88 && c == 99)))
    {
        return None;
    }
    Some(bytes)
}
