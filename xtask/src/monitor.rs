//! Test-only QMP over a private pipe. COM1 always goes to a separate file.
use crate::Result;
use framebuffer::{Format, Screen};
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

    pub fn inspect_idle(&mut self) -> Result<()> {
        let status = self.send(json!({"execute":"query-status"}))?;
        if status["running"] != true {
            return Err(format!("VM stopped: {status}").into());
        }
        let regs=self.send(json!({"execute":"human-monitor-command","arguments":{"command-line":"info registers"}}))?;
        let state = regs
            .as_str()
            .and_then(|s| s.lines().find(|s| s.contains("RFL=")))
            .ok_or("missing CPU state")?;
        let flags = state
            .split("RFL=")
            .nth(1)
            .and_then(|s| s.split_whitespace().next())
            .ok_or("missing flags")?;
        if !state.contains("HLT=1") || u64::from_str_radix(flags, 16)? & 0x200 != 0 {
            return Err(format!("expected halted CPU with interrupts masked: {state}").into());
        }
        println!("CPU halted, IF=0");
        Ok(())
    }

    pub fn capture(&mut self, base: &str, dims: (usize, usize)) -> Result<()> {
        // Compare the entire lossless RGB scanout, including the title and numbers.
        let path = format!("{base}.ppm");
        self.send(json!({"execute":"screendump","arguments":{"filename":path,"format":"ppm"}}))?;
        let pixels = std::fs::read(&path)?;
        verify(&pixels, dims)?;
        std::fs::remove_file(path)?;
        let png = format!("{base}.png");
        self.send(json!({"execute":"screendump","arguments":{"filename":png,"format":"png"}}))?;
        println!("All {} pixels matched. QEMU capture {png}", dims.0 * dims.1);
        Ok(())
    }
}

fn verify(ppm: &[u8], (w, h): (usize, usize)) -> Result<()> {
    let header = format!("P6\n{w} {h}\n255\n");
    let data = ppm
        .strip_prefix(header.as_bytes())
        .ok_or("QEMU dimensions or PPM header mismatch")?;
    let len = w
        .checked_mul(h)
        .and_then(|n| n.checked_mul(3))
        .ok_or("pixel count overflow")?;
    if len != data.len() || len > 64 * 1024 * 1024 {
        return Err("invalid scanout size".into());
    }
    let mut expected = vec![0; len];
    Screen::new(&mut expected, w, h, w, 3, Format::Rgb)?.splash(env!("CARGO_PKG_VERSION"))?;
    if let Some(i) = data.iter().zip(&expected).position(|(a, b)| a != b) {
        return Err(format!("first scanout mismatch at {},{}", i / 3 % w, i / 3 / w).into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_black_truncated_and_wrong_resolution_frames() {
        let mut ppm = b"P6\n360 180\n255\n".to_vec();
        assert!(verify(&ppm, (360, 180)).is_err());
        ppm.resize(ppm.len() + 360 * 180 * 3, 0);
        assert!(verify(&ppm, (360, 180)).is_err());
        assert!(verify(&ppm, (720, 90)).is_err());
        assert!(verify(b"invalid", (360, 180)).is_err());
    }
}
