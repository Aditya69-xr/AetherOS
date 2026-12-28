//! Bounded terminal text tools. The process returns one integer, never a pointer.
//! Four 14-bit fields cover the entire 8 KiB note limit.
pub const LIMIT: usize = 8192;
const TAG: u64 = 0x51 << 56;
const MASK: u64 = (1 << 14) - 1;

pub fn scan(input: &[u8]) -> u64 {
    if input.len() > LIMIT {
        return 0;
    }
    let mut lines = 0usize;
    let mut words = 0usize;
    let mut word = false;
    let mut head = input.len();
    let mut starts = [0usize; 10];
    for (i, &b) in input.iter().enumerate() {
        if i == 0 || input[i - 1] == b'\n' {
            if lines == 10 {
                head = i;
            }
            starts[lines % 10] = i;
            lines += 1;
        }
        let next = !b.is_ascii_whitespace();
        if next && !word {
            words += 1;
        }
        word = next;
    }
    let tail = if lines > 10 { starts[lines % 10] } else { 0 };
    TAG | lines as u64 | ((words as u64) << 14) | ((head as u64) << 28) | ((tail as u64) << 42)
}

#[derive(Debug, PartialEq)]
pub struct Report {
    pub lines: usize,
    pub words: usize,
    pub head_end: usize,
    pub tail_start: usize,
}

pub fn validate(code: u64, text: &str) -> Option<Report> {
    if code >> 56 != TAG >> 56 || text.len() > LIMIT {
        return None;
    }
    let field = |shift: u32| ((code >> shift) & MASK) as usize;
    let (lines, words, head_end, tail_start) = (field(0), field(14), field(28), field(42));
    let n = text.len();
    let boundary =
        |i: usize| i > 0 && i < n && text.as_bytes()[i - 1] == b'\n' && text.is_char_boundary(i);
    if lines > n
        || (lines == 0) != text.is_empty()
        || words > n.div_ceil(2)
        || (lines <= 10 && (head_end != n || tail_start != 0))
        || (lines > 10 && (!boundary(head_end) || !boundary(tail_start)))
    {
        return None;
    }
    Some(Report {
        lines,
        words,
        head_end,
        tail_start,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn lines_words_and_windows_match_strings() {
        for s in [
            "",
            "\n",
            "  one two\r\n  \nthree\t\t",
            "a\nb\nc\nd\ne\nf\ng\nh\ni\nj\nk",
            "é\n\nrepeat\n",
            "\n\n\n\n\n\n\n\n\n\n\n\n",
        ] {
            let report = validate(scan(s.as_bytes()), s).unwrap();
            let n = s.lines().count();
            assert_eq!(report.lines, n);
            assert_eq!(report.words, s.split_ascii_whitespace().count());
            assert!(s[..report.head_end].lines().eq(s.lines().take(10)));
            assert!(s[report.tail_start..]
                .lines()
                .eq(s.lines().skip(n.saturating_sub(10))));
        }
    }
    #[test]
    fn bounded_results_only() {
        assert_eq!(scan(&[b'x'; LIMIT + 1]), 0);
        assert!(validate(0, "").is_none());
        let data = [b'\n'; LIMIT];
        let text = core::str::from_utf8(&data).unwrap();
        let code = scan(&data);
        let r = validate(code, text).unwrap();
        assert_eq!((r.lines, r.tail_start), (LIMIT, LIMIT - 10));
        assert!(validate(code | (MASK << 28), text).is_none());
        assert!(validate(code | (MASK << 42), text).is_none());
        assert!(validate(code | (MASK << 14), text).is_none());
        assert!(validate(code, &"a".repeat(LIMIT)).is_none());
    }
}
