use super::*;

pub type CalcPort = fn(u8) -> Option<[u8; 48]>;
#[derive(Default)]
pub struct Calculator {
    port: Option<CalcPort>,
    preview: String,
    entry: String,
    left: Option<i64>,
    op: u8,
    done: bool,
}
const SCALE: i64 = 1_000_000;
const KEYS: &[u8] = b"C<%/789*456-123+00.=";
fn value(s: &str) -> Option<i64> {
    let (whole, fraction) = s
        .trim_start_matches('-')
        .split_once('.')
        .unwrap_or((s.trim_start_matches('-'), ""));
    let n = whole.parse::<i64>().ok()?.checked_mul(SCALE)?;
    let f = if fraction.is_empty() {
        0
    } else {
        fraction.parse::<i64>().ok()? * 10_i64.pow(6 - fraction.len() as u32)
    };
    Some(n.checked_add(f)? * if s.starts_with('-') { -1 } else { 1 })
}
fn display(n: i64) -> String {
    let a = n.unsigned_abs();
    let s = format!(
        "{}{}.{:06}",
        if n < 0 { "-" } else { "" },
        a / 1000000,
        a % 1000000
    );
    s.trim_end_matches('0').trim_end_matches('.').into()
}
impl Calculator {
    pub fn step(&mut self, b: u8) -> [u8; 48] {
        self.key(b);
        let mut out = [0; 48];
        out[..self.entry.len()].copy_from_slice(self.entry.as_bytes());
        out[24..24 + self.preview.len()].copy_from_slice(self.preview.as_bytes());
        out
    }
    pub(super) fn attach(&mut self, port: CalcPort) {
        if self.port.is_none() {
            self.port = Some(port);
            self.key(b'C');
        }
    }
    fn key(&mut self, b: u8) {
        if !KEYS.contains(&b) {
            return;
        }
        if let Some(port) = self.port {
            let Some(out) = port(b) else {
                self.preview.clear();
                self.entry = "Unavailable".into();
                return;
            };
            self.entry = label(&out[..24]);
            self.preview = label(&out[24..]);
        } else {
            self.local(b);
            self.preview = self
                .left
                .map(|n| format!("{}  {}", display(n), self.op as char))
                .unwrap_or_default();
        }
    }
    fn local(&mut self, b: u8) {
        if b == b'C' || self.entry == "Error" || (self.done && (b.is_ascii_digit() || b == b'.')) {
            *self = Self::default()
        }
        self.done = false;
        match b {
            b'<' => {
                self.entry.pop();
            }
            b'0'..=b'9' | b'.' => {
                if self.entry.len() >= 14
                    || self
                        .entry
                        .split_once('.')
                        .is_some_and(|(_, f)| b == b'.' || f.len() >= 6)
                {
                    return;
                }
                if b == b'.' && (self.entry.is_empty() || self.entry == "-") {
                    self.entry.push('0')
                }
                self.entry.push(b as char)
            }
            b'-' if self.entry.is_empty() => self.entry.push('-'),
            b'+' | b'-' | b'*' | b'/' | b'=' | b'%' => {
                if self.entry.is_empty() {
                    if self.left.is_some() && b != b'=' && b != b'%' {
                        self.op = b
                    }
                    return;
                }
                let result = value(&self.entry).and_then(|v| {
                    if b == b'%' {
                        return Some(v / 100);
                    }
                    let Some(a) = self.left else { return Some(v) };
                    match self.op {
                        b'+' => a.checked_add(v),
                        b'-' => a.checked_sub(v),
                        b'*' => {
                            i64::try_from(i128::from(a) * i128::from(v) / i128::from(SCALE)).ok()
                        }
                        b'/' if v != 0 => {
                            i64::try_from(i128::from(a) * i128::from(SCALE) / i128::from(v)).ok()
                        }
                        _ => None,
                    }
                });
                let Some(n) = result.filter(|n| n.unsigned_abs() < 9_000_000_000_000_000_000)
                else {
                    self.entry = "Error".into();
                    self.left = None;
                    return;
                };
                if b == b'=' || b == b'%' {
                    self.entry = display(n);
                    self.done = true;
                    if b == b'=' {
                        self.left = None
                    }
                } else {
                    self.left = Some(n);
                    self.op = b;
                    self.entry.clear()
                }
            }
            _ => (),
        }
    }
    pub fn bounds(w: i32, h: i32) -> Rect {
        let height = (h - 58).min(428);
        rect((w - 320) / 2, TOP + (h - TOP - height) / 2, 320, height)
    }
    fn cell(r: Rect, i: usize) -> Rect {
        let step = (r.h - 112) / 5;
        rect(
            r.x + 14 + (i % 4) as i32 * 74,
            r.y + 101 + (i / 4) as i32 * step,
            68,
            step - 5,
        )
    }
    pub fn click(&mut self, r: Rect, x: i32, y: i32) -> bool {
        if !r.contains(x, y) || (x > r.x + 270 && y < r.y + 44) {
            return false;
        }
        for (i, &b) in KEYS.iter().enumerate() {
            if Self::cell(r, i).contains(x, y) {
                self.key(b);
                if i == 17 {
                    self.key(b)
                }
            }
        }
        true
    }
    pub fn input(&mut self, k: Key) -> bool {
        match k {
            Key::Esc | Key::Close | Key::Alt(b'w' | b'c') => return false,
            Key::Text(b) => self.key(b.to_ascii_uppercase()),
            Key::Enter => self.key(b'='),
            Key::Back => self.key(b'<'),
            _ => (),
        }
        true
    }
    pub fn draw(&self, c: &mut Canvas) {
        let r = Self::bounds(c.w, c.h);
        c.shadow(r);
        c.round(r, 10, EDGE);
        c.round(r.inset(1), 9, BAR);
        c.text(r.x + 18, r.y + 12, "Calculator", HEAD, TEXT);
        c.text(r.x + 290, r.y + 12, "x", HEAD, DIM);
        if !self.preview.is_empty() {
            c.text(r.x + 18, r.y + 39, &self.preview, SMALL, DIM);
        }
        let s = if self.entry.is_empty() {
            "0"
        } else {
            self.entry.as_str()
        };
        c.text(r.x + 300 - width(MONO, s), r.y + 63, s, MONO, TEXT);
        for (i, &b) in KEYS.iter().enumerate() {
            let cell = Self::cell(r, i);
            c.round(
                cell,
                5,
                if b == b'=' {
                    MINT
                } else if b.is_ascii_digit() {
                    PANEL
                } else {
                    EDGE
                },
            );
            c.center(
                cell,
                if i == 17 {
                    "00"
                } else {
                    core::str::from_utf8(&KEYS[i..=i]).unwrap()
                },
                HEAD,
                if b == b'=' { BAR } else { TEXT },
            );
        }
    }
}

fn label(data: &[u8]) -> String {
    let s = data.split(|&v| v == 0).next().unwrap_or_default();
    if s.len() > 23 || !s.iter().all(|b| b.is_ascii_graphic() || *b == 32) {
        return "Error".into();
    }
    core::str::from_utf8(s).unwrap_or("Error").into()
}
impl Drop for Calculator {
    fn drop(&mut self) {
        if let Some(port) = self.port.take() {
            port(0);
        }
        zeroize::Zeroize::zeroize(&mut self.entry);
        zeroize::Zeroize::zeroize(&mut self.preview);
    }
}
#[test]
fn calculator_protocol() {
    let mut calc = Calculator::default();
    for b in b"123+" {
        calc.step(*b);
    }
    let r = calc.step(b'7');
    assert_eq!(label(&r[..24]), "7");
    assert_eq!(label(&r[24..]), "123  +");
    assert_eq!(label(&calc.step(b'=')[..24]), "130");
    assert_eq!(label(&[255; 24]), "Error");
    assert_eq!(label(&[b'1'; 24]), "Error");
    assert_eq!(label(&calc.step(b'C')[..24]), "");
}

pub fn now(base: Option<u64>, ticks: u64) -> (String, String) {
    let Some(base) = base else {
        return ("--:--:--".into(), "Clock unavailable".into());
    };
    let mut date = base / 100000;
    let mut seconds = base % 100000 + ticks.min(86400 * 366);
    while seconds >= 86400 {
        seconds -= 86400;
        let y = date / 10000;
        let m = date / 100 % 100;
        let end = match m {
            4 | 6 | 9 | 11 => 30,
            2 if y.is_multiple_of(4) && (!y.is_multiple_of(100) || y.is_multiple_of(400)) => 29,
            2 => 28,
            _ => 31,
        };
        date = if date % 100 < end {
            date + 1
        } else if m == 12 {
            (y + 1) * 10000 + 101
        } else {
            y * 10000 + (m + 1) * 100 + 1
        };
    }
    (
        format!(
            "{:02}:{:02}:{:02}",
            seconds / 3600,
            seconds / 60 % 60,
            seconds % 60
        ),
        format!(
            "{:02} / {:02} / {}",
            date % 100,
            date / 100 % 100,
            date / 10000
        ),
    )
}
#[test]
fn arithmetic_and_clock() {
    for (seq, expected) in [
        ("12.5*4=", "50"),
        ("-1/4=", "-0.25"),
        ("1/0=", "Error"),
        ("123+7=", "130"),
        ("1-4=", "-3"),
        ("50%", "0.5"),
    ] {
        let mut c = Calculator::default();
        for b in seq.bytes() {
            c.key(b)
        }
        assert_eq!(c.entry, expected);
    }
    assert_eq!(
        now(Some(20261231 * 100000 + 86399), 1),
        ("00:00:00".into(), "01 / 01 / 2027".into())
    );
}
