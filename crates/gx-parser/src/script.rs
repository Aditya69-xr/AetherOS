//! Bounded nonce-authorized script and text nodes for an HTTPS document.
//! No HTML recovery, entities, alternate encodings or external script loads.
use super::Result;

pub(super) fn extract(raw: &[u8], body: &[u8], out: &mut [u8; 4096]) -> Result<usize> {
    let mut headers = [httparse::EMPTY_HEADER; 64];
    let mut response = httparse::Response::new(&mut headers);
    if !response.parse(raw).map_err(|_| "HEADER")?.is_complete() {
        return Err("HEADER");
    }
    let mut policy = None;
    let mut html = false;
    for h in response.headers.iter() {
        if h.name.eq_ignore_ascii_case("content-security-policy") {
            if policy.replace(h.value).is_some() {
                return Err("CSP");
            }
        } else if h.name.eq_ignore_ascii_case("content-type") {
            html = h.value.eq_ignore_ascii_case(b"text/html; charset=utf-8");
        }
    }
    if !html {
        return Err("TYPE");
    }
    let nonce = policy
        .and_then(|v| v.strip_prefix(b"default-src 'none'; script-src 'nonce-"))
        .and_then(|v| v.strip_suffix(b"'"))
        .ok_or("CSP")?;
    if !(22..=64).contains(&nonce.len())
        || !nonce
            .iter()
            .all(|b| b.is_ascii_alphanumeric() || b"-_".contains(b))
    {
        return Err("CSP");
    }
    let mut doc = core::str::from_utf8(body)
        .map_err(|_| "UTF8")?
        .trim_ascii()
        .strip_prefix("<!doctype html>")
        .ok_or("DOCTYPE")?
        .trim_ascii_start()
        .strip_prefix("<html>")
        .ok_or("HTML")?
        .trim_ascii_start()
        .strip_prefix("<body>")
        .ok_or("BODY")?
        .trim_ascii_start();
    // One record per flat text element. The separator cannot occur in either
    // source or text. No part of these records is interpolated into JS.
    let mut ids = heapless::Vec::<&str, 12>::new();
    let mut rows = heapless::String::<1024>::new();
    while !doc.starts_with("<script ") {
        let (tag, rest) = doc
            .strip_prefix('<')
            .and_then(|v| v.split_once(" id=\""))
            .ok_or("ELEMENT")?;
        if !matches!(tag, "h1" | "h2" | "p" | "div" | "span" | "output") {
            return Err("ELEMENT");
        }
        let (id, rest) = rest.split_once("\">").ok_or("ID")?;
        if !(1..=32).contains(&id.len())
            || !id
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b))
            || ids.contains(&id)
        {
            return Err("ID");
        }
        ids.push(id).map_err(|_| "NODES")?;
        let (text, rest) = rest.split_once('<').ok_or("TEXT")?;
        if !text
            .bytes()
            .all(|b| (32..=126).contains(&b) && !b"&|".contains(&b))
        {
            return Err("TEXT");
        }
        use core::fmt::Write;
        write!(rows, "{tag}|{id}|{text}|").map_err(|_| "TEXT")?;
        doc = rest
            .strip_prefix('/')
            .and_then(|v| v.strip_prefix(tag))
            .and_then(|v| v.strip_prefix('>'))
            .ok_or("CLOSE")?
            .trim_ascii_start();
    }
    let code = doc
        .strip_prefix("<script nonce=\"")
        .and_then(|v| v.strip_prefix(core::str::from_utf8(nonce).ok()?))
        .and_then(|v| v.strip_prefix("\">"))
        .and_then(|v| v.strip_suffix("</html>"))
        .and_then(|v| v.trim_ascii_end().strip_suffix("</body>"))
        .and_then(|v| v.trim_ascii_end().strip_suffix("</script>"))
        .ok_or("DOCUMENT")?;
    if !(1..=1024).contains(&code.len())
        || !code
            .bytes()
            .all(|b| matches!(b, 9 | 10 | 13 | 32..=126) && b != b'<')
    {
        return Err("SCRIPT");
    }
    let mut start = 0;
    if !rows.is_empty() {
        out[..rows.len()].copy_from_slice(rows.as_bytes());
        out[rows.len()] = 31;
        start = rows.len() + 1;
    }
    out[start..start + code.len()].copy_from_slice(code.as_bytes());
    Ok(start + code.len())
}
