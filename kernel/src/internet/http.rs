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
