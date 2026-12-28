#![no_std]
mod policy;
use core::fmt::Write;
use serde::Deserialize;
type Result<T> = core::result::Result<T, &'static str>;
type String = heapless::String<4096>;
type Vec = heapless::Vec<u8, 16384>;
// None means more authenticated TLS bytes are needed. Require explicit
// HTTP framing so an early TCP close is never accepted as end of content.
pub fn body(data: &[u8], mime: &str) -> Result<Option<(Vec, bool)>> {
    let mut headers = [httparse::EMPTY_HEADER; 64];
    let mut r = httparse::Response::new(&mut headers);
    let off = match r.parse(data).map_err(|_| "HEADER")? {
        httparse::Status::Partial => return Ok(None),
        httparse::Status::Complete(n) => n,
    };
    if off > 12288 || r.code != Some(200) || r.version != Some(1) {
        return Err("STATUS");
    }
    let (mut len, mut chunked, mut typed) = (None, false, false);
    let mut plain = false;
    for h in r.headers.iter() {
        let value = core::str::from_utf8(h.value).map_err(|_| "ASCII")?;
        let mut key = heapless::String::<128>::try_from(h.name).map_err(|_| "HEADER")?;
        key.make_ascii_lowercase();
        match key.as_str() {
            "content-type" => {
                let actual = value.split(';').next().unwrap_or("").trim();
                plain = actual.eq_ignore_ascii_case("text/plain");
                if typed || (!actual.eq_ignore_ascii_case(mime) && !(mime == "text/html" && plain))
                {
                    return Err("MIME");
                }
                typed = true
            }
            "content-disposition" | "content-encoding" => return Err("ENCODING"),
            "content-length" => {
                if len.is_some()
                    || chunked
                    || value.len() > 5
                    || !value.bytes().all(|b| b.is_ascii_digit())
                {
                    return Err("LENGTH");
                }
                len = Some(value.parse::<usize>().map_err(|_| "LENGTH")?)
            }
            "transfer-encoding" => {
                if chunked || len.is_some() || !value.eq_ignore_ascii_case("chunked") {
                    return Err("FRAMING");
                }
                chunked = true;
            }
            _ => (),
        }
    }
    if !typed {
        return Err("TYPE");
    }
    let mut input = &data[off..];
    if let Some(n) = len {
        if n == 0 || n > 16384 || input.len() > n {
            return Err("SIZE");
        }
        if input.len() != n {
            return Ok(None);
        }
        return Vec::from_slice(input)
            .map(|data| Some((data, plain)))
            .map_err(|_| "SIZE");
    }
    if !chunked {
        return Err("FRAMING");
    }
    let mut out = Vec::new();
    for _ in 0..128 {
        let Some(i) = input.windows(2).position(|s| s == b"\r\n") else {
            return Ok(None);
        };
        if !(1..=5).contains(&i) || !input[..i].iter().all(u8::is_ascii_hexdigit) {
            return Err("CHUNK");
        }
        let n = usize::from_str_radix(core::str::from_utf8(&input[..i]).map_err(|_| "CHUNK")?, 16)
            .map_err(|_| "CHUNK")?;
        input = &input[i + 2..];
        if out.len() + n > 16384 {
            return Err("SIZE");
        }
        if input.len() < n + 2 {
            return Ok(None);
        }
        if &input[n..n + 2] != b"\r\n" {
            return Err("CHUNK");
        }
        if n == 0 {
            return if input.len() == 2 && !out.is_empty() {
                Ok(Some((out, plain)))
            } else {
                Err("END")
            };
        }
        out.extend_from_slice(&input[..n]).map_err(|_| "SIZE")?;
        input = &input[n + 2..];
    }
    Err("CHUNKS")
}
fn json<T: for<'de> Deserialize<'de>>(data: &[u8]) -> Result<T> {
    // Bound recursive parsing even for ignored fields.
    let (mut depth, mut quoted, mut escape) = (0usize, false, false);
    for b in data {
        if escape {
            escape = false;
            continue;
        }
        match b {
            b'\\' if quoted => escape = true,
            b'"' => quoted = !quoted,
            b'{' | b'[' if !quoted => {
                depth += 1;
                if depth > 8 {
                    return Err("DEPTH");
                }
            }
            b'}' | b']' if !quoted => depth = depth.checked_sub(1).ok_or("DEPTH")?,
            _ => (),
        }
    }
    if depth != 0 || quoted {
        return Err("JSON");
    }
    let mut scratch = [0u8; 4096];
    let (value, n) = serde_json_core::from_slice_escaped(data, &mut scratch).map_err(|_| "JSON")?;
    if n != data.len() {
        return Err("TRAILING");
    }
    Ok(value)
}
#[derive(Deserialize)]
struct Record {
    name: heapless::String<254>,
    #[serde(rename = "type")]
    kind: u16,
    #[serde(default)]
    data: heapless::String<254>,
}
#[derive(Deserialize)]
#[allow(non_snake_case)]
struct Dns {
    Status: u16,
    TC: bool,
    Question: heapless::Vec<Record, 1>,
    Answer: heapless::Vec<Record, 32>,
}
fn name(s: &str) -> Result<&str> {
    let s = s.strip_suffix('.').unwrap_or(s);
    if s.is_empty()
        || s.split('.').any(|l| {
            l.is_empty()
                || l.len() > 63
                || !l.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
        })
    {
        return Err("DNS_NAME");
    }
    Ok(s)
}
pub fn resolve(data: &[u8], expected: &str) -> Result<[u8; 4]> {
    let dns: Dns = json(data)?;
    let q = dns.Question.first().ok_or("QUESTION")?;
    if dns.Status != 0 || dns.TC || q.kind != 1 || name(&q.name)? != expected {
        return Err("QUESTION");
    }
    let mut owner = expected;
    for _ in 0..8 {
        let (mut alias, mut addr) = (None, None);
        for r in &dns.Answer {
            if name(&r.name)? != owner {
                continue;
            }
            match r.kind {
                5 if alias.is_none() => alias = Some(name(&r.data)?),
                1 => {
                    let ip = r.data.parse::<core::net::Ipv4Addr>().map_err(|_| "IP")?;
                    let [a, b, c, _] = ip.octets();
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
                        return Err("PRIVATE");
                    }
                    addr.get_or_insert(ip.octets());
                }
                _ => return Err("DNS_TYPE"),
            }
        }
        match (alias, addr) {
            (None, Some(ip)) => return Ok(ip),
            (Some(s), None) => owner = s,
            _ => return Err("DNS_ANSWER"),
        }
    }
    Err("DNS_DEPTH")
}
#[derive(Deserialize)]
struct Video {
    title: heapless::String<512>,
    author_name: heapless::String<256>,
    provider_name: heapless::String<32>,
    #[serde(rename = "type")]
    kind: heapless::String<16>,
}
fn clean(s: &str, max: usize) -> String {
    s.chars()
        .map(|c| {
            if c.is_ascii_graphic() && c != '|' {
                c
            } else {
                ' '
            }
        })
        .take(max)
        .collect()
}
pub fn render(data: &[u8], host: &str, plain: bool) -> Result<String> {
    let mut out = String::new();
    if host == "www.youtube.com" {
        let v: Video = json(data)?;
        if v.kind.as_str() != "video" || v.provider_name.as_str() != "YouTube" || v.title.is_empty()
        {
            return Err("VIDEO");
        }
        write!(
            out,
            "TLSv1.3|{}|YouTube preview  /  Channel: {}  /  Native HTTPS. Playback unavailable.",
            clean(&v.title, 64),
            clean(&v.author_name, 96)
        )
        .map_err(|_| "OUTPUT")?;
        return Ok(out);
    }
    let raw = core::str::from_utf8(data).map_err(|_| "UTF8")?;
    let mut title = clean(host, 64);
    let mut text = String::new();
    if plain {
        text = clean(raw, 3800);
    } else {
        // Passive text only. Never interpret markup, URLs or resource hints.
        let mut hidden = None;
        let mut heading = false;
        for (n, fragment) in raw.split('<').enumerate() {
            let content = if n == 0 {
                fragment
            } else {
                let Some((tag, tail)) = fragment.split_once('>') else {
                    continue;
                };
                let tag = tag.split_ascii_whitespace().next().unwrap_or("");
                if let Some(end) = hidden {
                    if !tag.eq_ignore_ascii_case(end) {
                        continue;
                    }
                    hidden = None;
                } else if tag.eq_ignore_ascii_case("script") {
                    hidden = Some("/script");
                    continue;
                } else if tag.eq_ignore_ascii_case("style") {
                    hidden = Some("/style");
                    continue;
                } else if tag.eq_ignore_ascii_case("svg") {
                    hidden = Some("/svg");
                    continue;
                } else if tag.eq_ignore_ascii_case("title") {
                    heading = true
                } else if tag.eq_ignore_ascii_case("/title") {
                    heading = false
                }
                tail
            };
            if heading {
                let t = clean(content.trim(), 64);
                if !t.trim().is_empty() {
                    title = t
                }
                continue;
            }
            for word in content.split_ascii_whitespace() {
                if text.len() >= 3799 {
                    break;
                }
                if !text.is_empty() {
                    text.push(' ').map_err(|_| "SIZE")?;
                }
                let word = clean(word, 3800 - text.len());
                text.push_str(&word).map_err(|_| "SIZE")?;
            }
            if text.len() >= 3799 {
                break;
            }
        }
    }
    if text.trim().is_empty() {
        return Err("EMPTY");
    }
    write!(out, "TLSv1.3|{}|{}", title, text).map_err(|_| "OUTPUT")?;
    Ok(out)
}

// Input is a mode byte, hostname length, hostname and TLS plaintext.
pub fn parse(input: &[u8], out: &mut [u8; 4096]) -> Result<usize> {
    let (&mode, rest) = input.split_first().ok_or("EMPTY")?;
    if mode == 6 {
        let url = core::str::from_utf8(rest).map_err(|_| "URL")?;
        let (host, _) = policy::validate(url).ok_or("URL")?;
        out[..host.len()].copy_from_slice(host.as_bytes());
        return Ok(host.len());
    }
    let (&n, rest) = rest.split_first().ok_or("NAME")?;
    let (name, raw) = rest.split_at_checked(n as usize).ok_or("NAME")?;
    let host = core::str::from_utf8(name).map_err(|_| "NAME")?;
    if host.is_empty() || host.len() > 96 || (mode & 1 == 1) != (host == "www.youtube.com") {
        return Err("HOST");
    }
    let mime = match mode {
        0 | 1 => "application/dns-json",
        2 => "text/html",
        3..=5 => "application/json",
        _ => return Err("MODE"),
    };
    let Some((data, plain)) = body(raw, mime)? else {
        return Ok(0);
    };
    if !matches!(mode, 2 | 3) {
        out[..4].copy_from_slice(&resolve(&data, host)?);
        return Ok(4);
    }
    let page = render(&data, host, plain)?;
    out[..page.len()].copy_from_slice(page.as_bytes());
    Ok(page.len())
}
