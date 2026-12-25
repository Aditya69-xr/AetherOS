//! Test-only QMP over a private pipe. COM1 always goes to a separate file.
use crate::Result;

use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Write};
use std::process::{Child, ChildStdin};
use std::sync::mpsc::{sync_channel, Receiver};
use std::time::{Duration, Instant};

pub struct Monitor {
    writer: ChildStdin,
    replies: Receiver<String>,
}

impl Monitor {
    pub fn connect(child: &mut Child) -> Result<Self> {
        let reader = BufReader::new(child.stdout.take().ok_or("no QMP stdout")?);
        let writer = child.stdin.take().ok_or("no QMP stdin")?;
        let (tx, replies) = sync_channel(16);
        std::thread::spawn(move || {
            for line in reader.lines().map_while(std::result::Result::ok) {
                if tx.send(line).is_err() {
                    break;
                }
            }
        });
        let mut monitor = Self { writer, replies };
        let hello = monitor.receive()?;
        if hello.get("QMP").is_none() {
            return Err("missing QMP greeting".into());
        }
        monitor.send(json!({"execute":"qmp_capabilities"}))?;
        Ok(monitor)
    }

    fn receive(&self) -> Result<Value> {
        let deadline = Instant::now() + Duration::from_secs(8);
        loop {
            let line = self
                .replies
                .recv_timeout(deadline.saturating_duration_since(Instant::now()))?;
            let response: Value = serde_json::from_str(&line)?;
            if response.get("event").is_some() {
                continue;
            }
            if let Some(e) = response.get("error") {
                return Err(format!("QMP error: {e}").into());
            }
            return Ok(response);
        }
    }

    fn send(&mut self, request: Value) -> Result<Value> {
        writeln!(self.writer, "{request}")?;
        self.writer.flush()?;
        self.receive()?
            .get("return")
            .cloned()
            .ok_or("invalid QMP reply".into())
    }

    pub fn hmp(&mut self, cmd: &str) -> Result<String> {
        let reply =
            self.send(json!({"execute":"human-monitor-command","arguments":{"command-line":cmd}}))?;
        Ok(reply.as_str().ok_or("invalid monitor response")?.to_owned())
    }
    pub fn inspect_idle(&mut self) -> Result<()> {
        let status = self.send(json!({"execute":"query-status"}))?;
        if status["running"] != true {
            return Err(format!("VM stopped: {status}").into());
        }
        for _ in 0..50 {
            let regs = self.hmp("info registers")?;
            let state = regs
                .lines()
                .find(|s| s.contains("RFL="))
                .ok_or("missing CPU state")?;
            let flags = state
                .split("RFL=")
                .nth(1)
                .and_then(|s| s.split_whitespace().next())
                .ok_or("missing flags")?;
            if state.contains("HLT=1") && u64::from_str_radix(flags, 16)? & 0x200 != 0 {
                println!("CPU idle between interrupts, IF=1");
                return Ok(());
            }
            std::thread::sleep(Duration::from_millis(13));
        }
        Err("CPU did not reach interruptible idle".into())
    }
    pub fn capture(
        &mut self,
        base: &str,
        dims: (usize, usize),
        expected: &[u8],
    ) -> Result<Vec<u8>> {
        let ppm = format!("{base}.ppm");
        let png = format!("{base}.png");
        let start = Instant::now();
        let clock = loop {
            self.send(json!({"execute":"screendump","arguments":{"filename":ppm,"format":"ppm"}}))?;
            let bytes = std::fs::read(&ppm)?;
            match verify(&bytes, dims, expected) {
                Ok(()) => {
                    let (w, h) = dims;
                    let data = &bytes[bytes.len() - w * h * 3..];
                    break data
                        .chunks_exact(w * 3)
                        .skip(14)
                        .take(24)
                        .flat_map(|row| row[(w - 85) * 3..].iter().copied())
                        .collect();
                }
                Err(e) if start.elapsed() > Duration::from_secs(3) => {
                    self.send(
                        json!({"execute":"screendump","arguments":{"filename":png,"format":"png"}}),
                    )?;
                    return Err(format!("{e}. See {png}").into());
                }
                Err(_) => std::thread::sleep(Duration::from_millis(60)),
            }
        };
        std::fs::remove_file(ppm)?;
        self.send(json!({"execute":"screendump","arguments":{"filename":png,"format":"png"}}))?;
        println!("Matched desktop except live uptime. QEMU capture {png}");
        Ok(clock)
    }
}

fn verify(ppm: &[u8], (w, h): (usize, usize), expected: &[u8]) -> Result<()> {
    let header = format!("P6\n{w} {h}\n255\n");
    let data = ppm
        .strip_prefix(header.as_bytes())
        .ok_or("QEMU dimensions or PPM header mismatch")?;
    let len = w
        .checked_mul(h)
        .and_then(|n| n.checked_mul(3))
        .ok_or("pixel count overflow")?;
    if w < 640 || h < 400 || data.len() != len || expected.len() != len {
        return Err("invalid scanout size".into());
    }
    for y in 0..h {
        let start = y * w * 3;
        // Only the independently ticking uptime digits can differ.
        let end = start + 3 * if (14..38).contains(&y) { w - 85 } else { w };
        if let Some(i) = data[start..end]
            .iter()
            .zip(&expected[start..end])
            .position(|(a, b)| a != b)
        {
            return Err(format!("first mismatch at {},{y}", i / 3).into());
        }
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_wrong_size_and_different_pixels() {
        let mut ppm = b"P6\n640 480\n255\n".to_vec();
        let len = ppm.len();
        let expected = vec![0xfe; 640 * 480 * 3];
        assert!(verify(&ppm, (640, 480), &expected).is_err());
        ppm.extend_from_slice(&expected);
        assert!(verify(&ppm, (640, 480), &expected).is_ok());
        assert!(verify(&ppm, (800, 480), &expected).is_err());
        ppm[len + (640 * 16 + 610) * 3] = 0;
        assert!(verify(&ppm, (640, 480), &expected).is_ok());
        ppm[len + (640 * 140 + 110) * 3] = 0;
        assert!(verify(&ppm, (640, 480), &expected).is_err());
    }
}
