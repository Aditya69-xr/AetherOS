//! One canonical document grammar for the explicit /aether-js.html endpoint.
//! No HTML recovery, entities, alternate encodings or external script loads.
use super::Result;

pub(super) fn extract<'a>(raw: &[u8], body: &'a [u8]) -> Result<&'a [u8]> {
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
    let code = body
        .strip_prefix(b"<!doctype html><html><body><script nonce=\"")
        .and_then(|v| v.strip_prefix(nonce))
        .and_then(|v| v.strip_prefix(b"\">"))
        .and_then(|v| v.strip_suffix(b"</script></body></html>"))
        .ok_or("DOCUMENT")?;
    if !(1..=1024).contains(&code.len())
        || !code.iter().all(|b| (32..=126).contains(b) && *b != b'<')
    {
        return Err("SCRIPT");
    }
    Ok(code)
}
