extern crate alloc;
#[path = "../../../kernel/src/internet/http.rs"]
mod http;
use gx_parser::{body, parse, resolve};
use http::public;
#[path = "../../gx-tls/src/request.rs"]
mod request;
use request::Site;

fn message(mode: u8, host: &str, mime: &str, text: &str) -> Vec<u8> {
    let mut v = vec![mode, host.len() as u8];
    v.extend_from_slice(host.as_bytes());
    v.extend_from_slice(
        format!(
            "HTTP/1.1 200 OK\r\nContent-Type: {mime}\r\nContent-Length: {}\r\n\r\n{text}",
            text.len()
        )
        .as_bytes(),
    );
    v
}
#[test]
fn fixed_certificate_time_expires_after_suspend() {
    assert!(http::within_exchange(100, 120));
    assert!(!http::within_exchange(100, 121));
    assert!(!http::within_exchange(100, 99));
    assert!(!http::within_exchange(0, u64::MAX));
}
#[test]
fn current_utc_only() {
    assert_eq!(http::epoch(2026010100000), Some(1767225600));
    assert_eq!(
        http::epoch(2028022900000).unwrap() + 86400,
        http::epoch(2028030100000).unwrap()
    );
    for packed in [
        2026022900000,
        2026130100000,
        2026120186400,
        2026000000000,
        0,
        u64::MAX,
    ] {
        assert!(http::epoch(packed).is_none())
    }
}
#[test]
fn clock_rollback_or_invalid_sample_cannot_reset_the_trust_floor() {
    let mut guard = http::ClockGuard::default();
    let date = 2026010100000;
    assert_eq!(guard.check(Some(date + 40), 5), Some(1767225640));
    assert_eq!(guard.check(None, 6), None);
    assert_eq!(guard.check(Some(0), 7), None);
    assert_eq!(guard.check(Some(date + 39), 8), None);
    assert_eq!(guard.check(Some(date + 42), 105), Some(1767225642));
    assert_eq!(guard.check(Some(date + 43), 104), None);
    assert_eq!(guard.check(Some(date + 41), 106), None);
}
#[test]
fn frequent_checks_cannot_hide_a_stalled_clock() {
    let mut guard = http::ClockGuard::default();
    let date = 2026123186399;
    for tick in 0..300 {
        assert!(guard.check(Some(date), tick).is_some());
    }
    assert_eq!(guard.check(Some(date), 300), None);
    assert!(guard.check(Some(2027010100002), 301).is_some());
    assert!(guard.check(Some(2027010110002), 302).is_some());
    assert_eq!(guard.check(Some(2027010110002), 602), None);
}
#[test]
fn request_policy() {
    let mut out = [0; 4096];
    assert_eq!(parse(b"\x06https://example.com/path", &mut out), Ok(11));
    assert_eq!(&out[..11], b"example.com");
    assert!(parse(&[6, 255], &mut out).is_err());
    let s = Site::parse("https://example.com/path").unwrap();
    assert!(s
        .request()
        .starts_with("GET /path HTTP/1.1\r\nHost: example.com\r\n"));
    assert_eq!(s.dns(false).host, "cloudflare-dns.com");
    assert_eq!(s.dns(true).host, "dns.google");
    assert!(Site::parse("https://www.youtube.com/embed/jNQXAC9IVRw")
        .unwrap()
        .request()
        .starts_with("GET /oembed?"));
    for s in [
        "http://example.com",
        "https://x",
        "https://127.0.0.1",
        "https://a.local",
        "https://example.com:80",
        "https://example.com//a",
        "https://a.org/../b",
        "https://a.org/%20",
        "https://a.org/\r\n",
        "https://a.org/?token",
        "https://a.org#x",
        "https://user@site.com",
        "https://www.youtube.com/embed/1234",
    ] {
        assert!(Site::parse(s).is_none(), "{s}");
        assert!(parse(format!("\x06{s}").as_bytes(), &mut out).is_err());
    }
}
#[test]
fn privileged_address_check_is_independent() {
    for a in [
        [10, 0, 2, 2],
        [127, 0, 0, 1],
        [172, 16, 0, 1],
        [169, 254, 169, 254],
        [100, 127, 0, 1],
        [224, 0, 0, 1],
        [192, 168, 1, 1],
        [0, 1, 1, 1],
        [198, 19, 0, 1],
        [255; 4],
    ] {
        assert!(public(&a).is_none())
    }
    assert!(public(&[1, 1, 1]).is_none());
    assert_eq!(public(&[1; 4]), Some([1; 4]));
}
#[test]
fn dns_checks_question_alias_and_private_answers() {
    let raw = r#"{"Status":0,"TC":false,"Question":[{"name":"example.com.","type":1}],"Answer":[{"name":"example.com.","type":5,"data":"cdn.example.com."},{"name":"cdn.example.com.","type":1,"data":"1.1.1.1"}]}"#;
    assert_eq!(resolve(raw.as_bytes(), "example.com"), Ok([1; 4]));
    assert!(resolve(raw.as_bytes(), "other.com").is_err());
    for (a, b) in [
        ("1.1.1.1", "127.0.0.1"),
        ("false", "true"),
        ("cdn.example.com.", "example.com."),
        ("\"Status\":0", "\"Status\":0,\"Status\":0"),
    ] {
        assert!(resolve(raw.replace(a, b).as_bytes(), "example.com").is_err());
    }
    let mut out = [0; 4096];
    for (mode, mime) in [(0, "application/dns-json"), (4, "application/json")] {
        assert_eq!(
            parse(&message(mode, "example.com", mime, raw), &mut out),
            Ok(4)
        );
        assert_eq!(out[..4], [1; 4]);
    }
}
#[test]
fn strict_framing() {
    let html = "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\n";
    for invalid in [
        "Content-Length: 2\r\nContent-Length: 2",
        "Content-Length: 2\r\nTransfer-Encoding: chunked",
        "Transfer-Encoding: gzip",
        "Content-Length: +2",
        "Content-Length: 99999",
        "Content-Length: 1",
        "Content-Disposition: attachment",
        "Content-Type: text/html",
        "Content-Encoding: gzip",
    ] {
        assert!(body(format!("{html}{invalid}\r\n\r\nxy").as_bytes(), "text/html").is_err())
    }
    let data = format!("{html}Transfer-Encoding: chunked\r\n\r\n2\r\nxy\r\n0\r\n\r\n");
    for n in 0..data.len() {
        assert!(body(&data.as_bytes()[..n], "text/html").unwrap().is_none())
    }
    assert_eq!(
        body(data.as_bytes(), "text/html")
            .unwrap()
            .unwrap()
            .0
            .as_slice(),
        b"xy"
    );
    assert!(body(data.replace("200", "302").as_bytes(), "text/html").is_err());
}
#[test]
fn text_and_video_cannot_inject_link_fields() {
    let mut output = [0; 4096];
    let docs = [
        message(
            2,
            "example.org",
            "text/html",
            "<title>Hello</title><script>untrusted</script><p>Visible|text</p>",
        ),
        message(2, "example.org", "text/plain", "Visible|text"),
        message(
            3,
            "www.youtube.com",
            "application/json",
            r#"{"type":"video","provider_name":"YouTube","title":"Visible|text","author_name":"A","html":"untrusted"}"#,
        ),
    ];
    for data in docs {
        let n = parse(&data, &mut output).unwrap();
        let text = std::str::from_utf8(&output[..n]).unwrap();
        assert_eq!(text.matches('|').count(), 2);
        assert!(text.contains("Visible text") && !text.contains("untrusted"));
        for i in 0..data.len() {
            for value in [0, 0xff, b'"', b'{', b'|', b'\r', b'<', b'\\'] {
                let mut mutated = data.clone();
                mutated[i] = value;
                if let Ok(n) = parse(&mutated, &mut output) {
                    assert!(n <= 4096);
                    if n > 4 {
                        assert!(output[..n].iter().all(|b| (32..=126).contains(b)))
                    }
                }
            }
        }
    }
}

#[test]
fn passive_markup_and_entities_are_bounded() {
    let html = r#"<title>A &amp; B</title><!-- <p>private</p> -->
        <script>if (1 < 2) { "</scripted>" }</script>
        <div data-value=">hidden">A<b>BC</b>&nbsp;&#68; &#x45;</div>
        <style>a>b{color:red}</style><p>&lt;img&gt; &#124; end</p>"#;
    let output = gx_parser::render(html.as_bytes(), "example.org", false).unwrap();
    assert_eq!(output.as_str(), "TLSv1.3|A & B|ABC D E <img> end");
    for incomplete in ["<p title='>", "<!--", "<script>open", "<style></stylex>"] {
        assert!(gx_parser::render(incomplete.as_bytes(), "example.org", false).is_err());
    }
    for n in 0..html.len() {
        if let Ok(page) = gx_parser::render(&html.as_bytes()[..n], "example.org", false) {
            assert!(!page.contains("hidden") && !page.contains("private"));
            assert_eq!(page.matches('|').count(), 2);
        }
    }
    let body = "&#x41;".repeat(5000);
    let page = gx_parser::render(body.as_bytes(), "example.org", false).unwrap();
    assert_eq!(page.split('|').next_back().unwrap().len(), 3800);
}

#[test]
fn links_require_explicit_safe_targets() {
    let html = r#"<a title="a > b" HREF = 'https://example.org/test'>Test</a>
       <a href="https://example.org/test">Repeat</a><a href="https://example.com/">Next</a>"#;
    let page = gx_parser::render(html.as_bytes(), "example.com", false).unwrap();
    assert_eq!(
        page.as_str(),
        "TLSv1.3|example.com|Test Repeat Next|https://example.org/test|https://example.com/"
    );
    for markup in [
        "<a href='https://example.org/a' href='https://example.org/b'>",
        "<a title=\"href='https://example.org/'\">",
        "<a href='http://example.org'>",
        "<a href='https://127.0.0.1/'>",
        "<a href='https://example.org/../secret'>",
        "<a href='javascript:foo'>",
        "<a href='https://user@example.org/'>",
        "<a href='//example.org'>",
        "<a href='https://example.org/|bad'>",
        "<a href='https://example.org/?track=1'>",
        "<script><a href='https://example.org'></script>",
        "<!-- <a href='https://example.org'> -->",
        "<img src='https://example.org'>",
        "&lt;a href='https://example.org'&gt;",
    ] {
        let body = format!("visible{markup}");
        let page = gx_parser::render(body.as_bytes(), "example.com", false).unwrap();
        assert_eq!(page.matches('|').count(), 2, "{markup}");
    }
    let mut input = String::new();
    for i in 0..10 {
        input.push_str(&format!("<a href='https://example.org/{i}'>link</a>"));
    }
    let page = gx_parser::render(input.as_bytes(), "example.com", false).unwrap();
    assert_eq!(page.matches('|').count(), 8);
    for n in 0..html.len() {
        if let Ok(part) = gx_parser::render(&html.as_bytes()[..n], "example.com", false) {
            for url in part.split('|').skip(3) {
                assert!(matches!(
                    url,
                    "https://example.org/test" | "https://example.com/"
                ));
            }
        }
    }
}

#[test]
fn script_document_requires_exact_policy_and_complete_frame() {
    let fixture = include_str!("script.http");
    let frame = |http: &str| [&b"\x08\x0bexample.org"[..], http.as_bytes()].concat();
    let mut out = [0; 4096];
    let full = frame(fixture);
    let n = parse(&full, &mut out).unwrap();
    assert_eq!(
        &out[..n],
        b"var nums=[6,7];document.body.textContent=nums[0]*nums[1];"
    );
    for i in 13..full.len() {
        assert_eq!(parse(&full[..i], &mut out), Ok(0));
    }
    for changed in [
        fixture.replacen("nonce-abc", "nonce-xyz", 1),
        fixture.replace("nonce=\"abc", "nonce=\"xyz"),
        fixture.replace(
            "Content-Security-Policy",
            "Content-Security-Policy-Report-Only",
        ),
        fixture.replace(
            "Content-Length",
            "Content-Security-Policy: script-src 'none'\r\nContent-Length",
        ),
        fixture.replace("text/html", "text/plain"),
        fixture.replace("utf-8", "utf-7"),
        fixture.replace("nums[0]", "<script"),
        fixture.replace("var nums", "var\0nums"),
        fixture.replace("\r\n", "\n"),
        fixture.replace("default-src 'none'", "default-src *"),
        fixture.replace("nonce=\"", "src  =\""),
        format!("{fixture}x"),
    ] {
        assert!(parse(&frame(&changed), &mut out).is_err(), "{changed}");
    }
    // Every one-bit change in the HTTP response must either stay within
    // the script grammar, be incomplete, or fail. Never return HTML as code.
    let mut changed = full.clone();
    for i in 13..full.len() {
        for bit in 0..8 {
            changed[i] ^= 1 << bit;
            if let Ok(len @ 1..) = parse(&changed, &mut out) {
                assert_eq!(len, n);
                assert!(out[..len]
                    .iter()
                    .all(|b| matches!(b, 9 | 10 | 13 | 32..=126) && *b != b'<'));
                let start = full.len() - b"</script></body></html>".len() - n;
                assert_eq!(&out[..len], &changed[start..start + n]);
            }
            changed[i] = full[i];
        }
    }
    for len in [0, 1, 1024, 1025] {
        let script = "x".repeat(len);
        let html = fixture.split_once("\r\n\r\n").unwrap().1;
        let (prefix, tail) = html.split_once("var nums").unwrap();
        let body = format!("{prefix}{script}</script></body></html>");
        assert!(tail.ends_with("</script></body></html>"));
        let headers = fixture.split_once("Content-Length:").unwrap().0;
        let text = format!("{headers}Content-Length: {}\r\n\r\n{body}", body.len());
        let res = parse(&frame(&text), &mut out);
        if (1..=1024).contains(&len) {
            assert_eq!(res, Ok(len));
        } else {
            assert!(res.is_err());
        }
    }
    let mut normal = full;
    normal[0] = 2;
    assert_eq!(parse(&normal, &mut out), Ok(n + 1));
    assert_eq!(out[0], 0);
}

#[test]
fn strict_http_line_endings_and_header_bound() {
    let data = b"HTTP/1.1 200 OK\r\nContent-Length: 1\r\nContent-Type: text/plain\r\n\r\nx";
    for (i, byte) in data.iter().enumerate() {
        if *byte == b'\r' {
            let mut broken = data.to_vec();
            broken.remove(i);
            assert!(body(&broken, "text/html").is_err());
        }
    }
    let mut large = b"HTTP/1.1 200 OK\r\nX: ".to_vec();
    large.resize(12288, b'x');
    assert!(body(&large, "text/html").is_err());
}

#[test]
fn verification_time_is_current_and_bounded() {
    let mut clock = http::ClockGuard::default();
    let midnight = 2027010100000;
    let start = clock.check(Some(midnight), 0).unwrap();
    assert_eq!(
        clock.exchange_time(Some(midnight + 6), 600, start),
        Some(start + 6)
    );
    assert_eq!(clock.exchange_time(None, 610, start), None);
    assert_eq!(clock.exchange_time(Some(midnight + 5), 620, start), None);
    assert_eq!(clock.exchange_time(Some(midnight + 21), 625, start), None);
}

#[test]
fn ordinary_html_dispatches_only_authorized_flat_dom() {
    let fixture = include_str!("dom.http");
    let frame = |s: &str| [&b"\x02\x0bexample.org"[..], s.as_bytes()].concat();
    let mut out = [0; 4096];
    let full = frame(fixture);
    let n = parse(&full, &mut out).unwrap();
    assert!(out[..n].starts_with(b"\0h1|label|Total|p|price|6|output|answer|pending|\x1f"));
    for end in 13..full.len() {
        assert_eq!(parse(&full[..end], &mut out), Ok(0));
    }
    for invalid in [
        fixture.replace("id=\"price\"", "id=\"label\""),
        fixture.replace("Total", "To|al"),
        fixture.replace("Total", "a<b>c"),
        fixture.replace("Total", "a&bcd"),
        fixture.replace("nonce-abc", "nonce-zzz"),
        fixture.replace("script-src", "connect-src"),
        fixture.replace("text/html", "text/plain"),
        fixture.replace("pending", "bad\x1frow"),
        fixture.replace("<p id=", "<i id="),
        fixture.replace("</p>", "</b>"),
        fixture.replace("id=\"answer\"", "onload=\"x\" "),
    ] {
        if let Ok(n) = parse(&frame(&invalid), &mut out) {
            assert!(n == 0 || out[..n].starts_with(b"TLSv1.3|"));
        }
    }
    for i in 13..full.len() {
        let mut bytes = full.clone();
        for bit in 0..8 {
            bytes[i] ^= 1 << bit;
            if let Ok(n @ 1..) = parse(&bytes, &mut out) {
                if out[0] == 0 {
                    let (rows, code) =
                        out[1..n].split_at(out[1..n].iter().position(|b| *b == 31).unwrap());
                    assert!(rows.len() <= 1024 && code.len() <= 1025);
                    assert!(!code[1..].contains(&31));
                } else {
                    assert!(out[..n].starts_with(b"TLSv1.3|"));
                }
            }
            bytes[i] = full[i];
        }
    }
}
