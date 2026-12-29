//! One local expression, one address space. No networking or service IPC.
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
    if !(1..=96).contains(&source.len()) || !source.bytes().all(|b| (32..=126).contains(&b)) {
        return None;
    }
    let mut input = Zeroizing::new([0u8; 106]);
    input[..10].copy_from_slice(b"AETHERJS01");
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
    let _ = writeln!(crate::Serial, "JS_ISOLATION_OK");
    Ok(())
}
