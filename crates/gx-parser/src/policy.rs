//! Shared source, compiled separately into the address and TLS processes.
pub fn validate(url: &str) -> Option<(&str, &str)> {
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
    if host == "www.youtube.com" {
        let id = path.strip_prefix("/embed/")?;
        if id.len() != 11
            || !id
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
        {
            return None;
        }
    }
    Some((host, path))
}
