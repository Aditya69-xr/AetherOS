use alloc::{format, string::String};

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

#[derive(Clone)]
pub struct Site {
    pub host: String,
    pub path: String,
    pub mime: &'static str,
}
impl Site {
    pub fn parse(url: &str) -> Option<Self> {
        let raw = url.strip_prefix("https://")?;
        if url.len() > 96 {
            return None;
        }
        let n = raw.find('/').unwrap_or(raw.len());
        let (host, path) = raw.split_at(n);
        let (_, suffix) = host.rsplit_once('.')?;
        if suffix.len() < 2
            || !suffix.bytes().all(|b| b.is_ascii_lowercase())
            || matches!(
                suffix,
                "localhost"
                    | "local"
                    | "lan"
                    | "home"
                    | "internal"
                    | "corp"
                    | "onion"
                    | "test"
                    | "invalid"
                    | "example"
                    | "arpa"
                    | "alt"
            )
            || host.split('.').any(|part| {
                part.is_empty()
                    || part.len() > 63
                    || part.starts_with('-')
                    || part.ends_with('-')
                    || part.starts_with("xn--")
                    || !part
                        .bytes()
                        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
            })
            || path.starts_with("//")
            || path.split('/').any(|s| matches!(s, "." | ".."))
            || !path
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"/_-~.".contains(&b))
        {
            return None;
        }
        if host != "www.youtube.com" {
            return Some(Self {
                host: host.into(),
                path: if path.is_empty() {
                    "/".into()
                } else {
                    path.into()
                },
                mime: "text/html, text/plain",
            });
        }
        let id = url.strip_prefix("https://www.youtube.com/embed/")?;
        if id.len() != 11
            || !id
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
        {
            return None;
        }
        Some(Self {
            host: "www.youtube.com".into(),
            mime: "application/json",
            path: format!(
                "/oembed?url=https%3A%2F%2Fwww.youtube.com%2Fwatch%3Fv%3D{id}&format=json"
            ),
        })
    }
    pub fn dns(&self, google: bool) -> Self {
        if google {
            return Self {
                host: "dns.google".into(),
                path: format!("/resolve?name={}&type=A", self.host),
                mime: "application/json",
            };
        }
        Self {
            host: "cloudflare-dns.com".into(),
            path: format!("/dns-query?name={}&type=A", self.host),
            mime: "application/dns-json",
        }
    }
    pub fn request(&self) -> String {
        format!("GET {} HTTP/1.1\r\nHost: {}\r\nAccept: {}\r\nAccept-Encoding: identity\r\nConnection: close\r\n\r\n",self.path,self.host,self.mime)
    }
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
