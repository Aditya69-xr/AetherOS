//! Passive document extraction. Only explicit anchors may propose navigation.
use super::{Result, String};

fn reference(s: &str) -> Option<(char, usize)> {
    let end = s.as_bytes().iter().take(12).position(|&b| b == b';')?;
    let token = &s[..end];
    let c = match token {
        "lt" => '<',
        "gt" => '>',
        "amp" => '&',
        "quot" => '"',
        "apos" => '\'',
        "nbsp" => ' ',
        _ => {
            let n = token.strip_prefix('#')?;
            let (digits, base) = match n.strip_prefix(['x', 'X']) {
                Some(hex) => (hex, 16),
                None => (n, 10),
            };
            if digits.starts_with('+') {
                return None;
            }
            char::from_u32(u32::from_str_radix(digits, base).ok()?)?
        }
    };
    Some((c, end + 1))
}

fn append(out: &mut String, mut input: &str, limit: usize) -> Result<()> {
    while !input.is_empty() && out.len() < limit {
        let mut c = input.chars().next().ok_or("UTF8")?;
        input = &input[c.len_utf8()..];
        if c == '&' {
            if let Some((decoded, used)) = reference(input) {
                c = decoded;
                input = &input[used..];
            }
        }
        if !c.is_ascii_graphic() || c == '|' {
            if out.is_empty() || out.ends_with(' ') {
                continue;
            }
            c = ' ';
        }
        out.push(c).map_err(|_| "SIZE")?;
    }
    Ok(())
}

fn tag_end(s: &str) -> Option<usize> {
    let mut quote = None;
    for (i, b) in s.bytes().enumerate() {
        match (quote, b) {
            (None, b'>') => return Some(i),
            (None, b'\'' | b'"') => quote = Some(b),
            (Some(q), _) if q == b => quote = None,
            _ => {}
        }
    }
    None
}

pub type Links = heapless::Vec<heapless::String<96>, 6>;

// Accept only unambiguous quoted attributes. Do not interpret HTML entities,
// script handlers or resource hints. Every target is rechecked on Enter.
fn anchor(mut attrs: &str) -> Option<&str> {
    let mut href = None;
    while !attrs.is_empty() {
        if !attrs.starts_with(|c: char| c.is_ascii_whitespace()) {
            return None;
        }
        attrs = attrs.trim_ascii_start();
        if attrs.is_empty() {
            break;
        }
        let end = attrs.find(|c: char| c.is_ascii_whitespace() || c == '=')?;
        let name = &attrs[..end];
        if name.is_empty()
            || !name
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"-_:".contains(&b))
        {
            return None;
        }
        attrs = attrs[end..]
            .trim_ascii_start()
            .strip_prefix('=')?
            .trim_ascii_start();
        let quote = *attrs.as_bytes().first()?;
        if !matches!(quote, 34 | 39) {
            return None;
        }
        let (value, rest) = attrs[1..].split_once(char::from(quote))?;
        if name.eq_ignore_ascii_case("href") && href.replace(value).is_some() {
            return None;
        }
        attrs = rest;
    }
    href.filter(|url| super::policy::validate(url).is_some())
}

pub fn extract(
    mut raw: &str,
    title: &mut String,
    text: &mut String,
    links: &mut Links,
) -> Result<()> {
    let mut heading = false;
    let mut candidate = heapless::String::new();
    while !raw.is_empty() && text.len() < 3800 {
        let end = raw.find('<').unwrap_or(raw.len());
        if heading {
            append(&mut candidate, &raw[..end], 64)?;
        } else {
            append(text, &raw[..end], 3800)?;
        }
        if end == raw.len() {
            break;
        }
        raw = &raw[end + 1..];
        if let Some(comment) = raw.strip_prefix("!--") {
            raw = comment.split_once("-->").ok_or("COMMENT")?.1;
            continue;
        }
        if !raw.starts_with(|c: char| c.is_ascii_alphabetic() || matches!(c, '!' | '/' | '?')) {
            if !heading {
                append(text, "<", 3800)?;
            }
            continue;
        }
        let end = tag_end(raw).ok_or("TAG")?;
        let name = raw[..end]
            .split(|c: char| c.is_ascii_whitespace() || c == '/')
            .next()
            .unwrap_or("");
        let closing = raw.starts_with('/');
        let tag = if closing {
            raw[1..end].split_ascii_whitespace().next().unwrap_or("")
        } else {
            name
        };
        if !heading && !closing && tag.eq_ignore_ascii_case("a") && !links.is_full() {
            if let Some(url) = anchor(&raw[tag.len()..end]) {
                if !links.iter().any(|seen| seen.as_str() == url) {
                    links
                        .push(url.try_into().map_err(|_| "LINK")?)
                        .map_err(|_| "SIZE")?;
                }
            }
        }
        raw = &raw[end + 1..];
        if tag.eq_ignore_ascii_case("title") {
            heading = !closing;
            if closing && !candidate.trim().is_empty() {
                title.clear();
                title.push_str(candidate.trim()).map_err(|_| "SIZE")?;
            }
            candidate.clear();
        } else if !closing
            && ["script", "style", "svg", "template", "iframe"]
                .iter()
                .any(|s| tag.eq_ignore_ascii_case(s))
        {
            // Scan raw text for a matching end tag, including its delimiter.
            // Never treat a comparison operator in script as an opening tag.
            let mut rest = raw;
            loop {
                let (_, tail) = rest.split_once("</").ok_or("HIDDEN")?;
                rest = tail;
                if tail
                    .get(..tag.len())
                    .is_some_and(|n| n.eq_ignore_ascii_case(tag))
                    && tail
                        .as_bytes()
                        .get(tag.len())
                        .is_some_and(|b| b.is_ascii_whitespace() || *b == b'>')
                {
                    raw = &tail[tag_end(tail).ok_or("TAG")? + 1..];
                    break;
                }
            }
        } else if [
            "a", "p", "br", "div", "li", "tr", "td", "h1", "h2", "h3", "section", "article",
        ]
        .iter()
        .any(|s| tag.eq_ignore_ascii_case(s))
        {
            append(text, " ", 3800)?;
        }
    }
    if text.ends_with(' ') {
        text.pop();
    }
    Ok(())
}
