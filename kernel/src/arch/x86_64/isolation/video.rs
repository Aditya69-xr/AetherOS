//! One disposable VP8 process per play. No input from the network or disk.
use super::{service::Process, Exit, Memory};
use crate::{devices, Serial};
use alloc::{vec, vec::Vec};
use core::fmt::Write;
use x86_64::instructions::interrupts::without_interrupts;

#[derive(Default)]
pub struct Video {
    active: Option<Process>,
    id: u64,
    frame: Vec<u32>,
    filled: usize,
    deadline: u64,
    paused: bool,
}

impl Video {
    fn release(&mut self, memory: &mut Memory) {
        if let Some(p) = self.active.take() {
            if !p.reap(memory) {
                crate::fail("video frame count");
            }
            self.frame = Vec::new();
            let _ = Serial.write_str("VIDEO_REAP_OK\n");
        }
    }

    pub fn cancel_stale(&mut self, desk: &super::ui::Portal, memory: &mut Memory) {
        if self.active.is_some() && desk.video_session().map(|s| s.0) != Some(self.id) {
            self.release(memory);
        }
    }

    pub fn poll(
        &mut self,
        desk: &mut super::ui::Portal,
        memory: &mut Memory,
        offset: u64,
        selectors: (u16, u16),
    ) {
        let Some((id, playing)) = desk.video_session() else {
            return;
        };
        if !playing {
            if !self.paused {
                let _ = Serial.write_str("VIDEO_PAUSED\n");
            }
            self.paused = true;
            return;
        }
        self.paused = false;
        let now = devices::ticks();
        if self.active.is_none() {
            let Ok(process) = Process::launch(
                memory,
                offset,
                selectors,
                &[0; 10],
                20,
                include_bytes!(env!("AETHER_VIDEO")),
                12000,
            ) else {
                desk.video_error();
                let _ = Serial.write_str("VIDEO_LOAD_ERROR\n");
                return;
            };
            self.active = Some(process);
            self.frame = vec![0; 320 * 180];
            self.filled = 0;
            self.deadline = now;
            self.id = id;
            let _ = Serial.write_str("VIDEO_STARTED\n");
        }
        if now < self.deadline {
            return;
        }
        match self.advance() {
            Ok(false) => (),
            Ok(true) => {
                desk.publish_video(&mut self.frame);
                self.deadline = now + 5;
                if desk.video_session().is_none() {
                    self.release(memory);
                    let _ = Serial.write_str("VIDEO_DONE\n");
                }
            }
            Err(reason) => {
                self.release(memory);
                desk.video_error();
                let _ = writeln!(Serial, "VIDEO_ERROR {reason}");
            }
        }
    }

    fn advance(&mut self) -> Result<bool, &'static str> {
        let p = self.active.as_mut().ok_or("missing video process")?;
        // Yield to input and scanout after one frame or a preemption.
        for _ in 0..64 {
            p.remaining = p.remaining.checked_sub(1).ok_or("dispatch limit")?;
            match without_interrupts(|| p.task.step())? {
                None => return Ok(false),
                Some(Exit::Service) => {
                    let n = (self.frame.len() - self.filled).min(1024);
                    if p.task.context.di != n as u64 {
                        return Err("chunk length");
                    }
                    let chunks = p.mailbox().as_chunks::<4>().0;
                    for (out, word) in self.frame[self.filled..self.filled + n]
                        .iter_mut()
                        .zip(chunks)
                    {
                        *out = u32::from_le_bytes(*word) & 0x00ff_ffff;
                    }
                    self.filled += n;
                    p.task.context.ax = n as u64;
                    if self.filled == self.frame.len() {
                        self.filled = 0;
                        p.task.slices = 0;
                        return Ok(true);
                    }
                }
                Some(Exit::Budget) => return Err("frame deadline"),
                Some(Exit::Code(_)) => return Err("early exit"),
                _ => return Err("trap"),
            }
        }
        Ok(false)
    }
}
