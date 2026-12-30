//! One script, one address space. No networking or service IPC.
use super::{run_worker, Exit, Memory};
use core::fmt::Write;
use zeroize::Zeroizing;

pub(super) fn evaluate(
    memory: &mut Memory,
    offset: u64,
    selectors: (u16, u16),
    source: &str,
    output: &mut [u8; 4096],
) -> Option<usize> {
    if let [b':', b'd', b'o', b'm', digit @ b'1'..=b'9'] = source.as_bytes() {
        // Only a single digit can change, preserving Content-Length and CSP.
        let mut frame = alloc::vec::Vec::from(&b"\x02\x0bexample.org"[..]);
        frame.extend_from_slice(include_bytes!(
            "../../../../../crates/gx-parser/tests/dom.http"
        ));
        let i = frame.windows(3).position(|w| w == b">6<")?;
        frame[i + 1] = *digit;
        let n = super::parse_web(memory, offset, selectors, &frame, output)?;
        let label = b"TLSv1.3|Website JavaScript|";
        let text = output[..n].strip_prefix(label)?;
        let size = text.len();
        if !(1..=192).contains(&size) || text.contains(&b'|') {
            return None;
        }
        output.copy_within(label.len()..n, 0);
        return Some(size);
    }
    run(memory, offset, selectors, source, output, false)
}

fn run(
    memory: &mut Memory,
    offset: u64,
    selectors: (u16, u16),
    source: &str,
    output: &mut [u8; 4096],
    page: bool,
) -> Option<usize> {
    let limit = if page { 2049 } else { 96 };
    if !(1..=limit).contains(&source.len())
        || !source
            .bytes()
            .all(|b| (32..=126).contains(&b) || (page && matches!(b, 9 | 10 | 13 | 31)))
    {
        return None;
    }
    let mut input = Zeroizing::new([0u8; 2059]);
    input[..10].copy_from_slice(if page { b"AETHERJS02" } else { b"AETHERJS01" });
    input[10..10 + source.len()].copy_from_slice(source.as_bytes());
    let free = memory.free();
    let exit = run_worker(
        memory,
        offset,
        selectors,
        27,
        include_bytes!(env!("AETHER_JS")),
        &input[..10 + source.len()],
        Some(output),
    );
    if memory.free() != free {
        crate::fail("JS frame delta");
    }
    let Some(Exit::Code(code @ 1..=193)) = exit else {
        return None;
    };
    let len = code as usize - 1;
    output[..len]
        .iter()
        .all(|b| (32..=126).contains(b))
        .then_some(len)
}

pub(super) fn check(
    memory: &mut Memory,
    offset: u64,
    selectors: (u16, u16),
) -> Result<(), &'static str> {
    for (index, (source, expected)) in [
        ("6*7", Some("42")),
        ("function square(x){return x*x;} square(1.5)", Some("2.25")),
        ("var a=[1,2,3]; a.join('-')", Some("1-2-3")),
        ("typeof a", Some("undefined")),
        (
            "typeof load + '/' + typeof fetch",
            Some("undefined/undefined"),
        ),
        ("var =", None),
        ("while(true){}", None),
        ("21+21", Some("42")),
    ]
    .iter()
    .enumerate()
    {
        let mut result = Zeroizing::new([0u8; 4096]);
        let got = evaluate(memory, offset, selectors, source, &mut result);
        if got.map(|n| &result[..n]) != expected.map(str::as_bytes) {
            let _ = writeln!(crate::Serial, "JS_CHECK_FAIL {index}");
            return Err("JS contract");
        }
    }
    for (index, (src, expected)) in [
        ("document.body.textContent=6*7", Some("42")),
        ("document.body.textContent=eval('6*7')", None),
        ("document.body.textContent=Function('return 42')()", None),
        (
            "document.body.textContent=(function(){}).constructor('return 42')()",
            None,
        ),
        (
            "var compile=eval;try{compile('1');}catch(e){document.body.textContent='blocked';}",
            Some("blocked"),
        ),
        ("document.body.textContent=typeof fetch", Some("undefined")),
        ("document.body.textContent='x|https://example.org'", None),
        ("while(true){}", None),
        ("document.body.textContent=123+333", Some("456")),
    ]
    .into_iter()
    .enumerate()
    {
        let mut buf = Zeroizing::new([0; 4096]);
        if page_text(memory, offset, selectors, src, &mut buf) != expected {
            let _ = writeln!(crate::Serial, "PAGE_JS_CHECK_FAIL {index}");
            return Err("page script contract");
        }
    }
    let _ = writeln!(crate::Serial, "JS_ISOLATION_OK");
    Ok(())
}

pub(super) fn page_text<'a>(
    memory: &mut Memory,
    offset: u64,
    selectors: (u16, u16),
    source: &str,
    out: &'a mut [u8; 4096],
) -> Option<&'a str> {
    let n = run(memory, offset, selectors, source, out, true)?;
    let text = core::str::from_utf8(&out[..n]).ok()?;
    (!text.trim().is_empty() && !text.contains('|')).then_some(text)
}
