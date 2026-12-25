use crate::{monitor::Monitor, Result};
use std::ffi::OsStr;
use std::fs;
use std::process::{Child, Command, Stdio};
use std::thread::sleep;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

fn base(name: &str) -> Result<String> {
    let stamp = SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos();
    let path = format!("target/aether/{name}-{stamp}-{}", std::process::id());
    fs::File::create_new(format!("{path}.log"))?;
    Ok(path)
}

fn machine(qemu: &OsStr, name: &str) -> Command {
    let mut cmd = Command::new(qemu);
    cmd.args([
        "-machine",
        "pc",
        "-accel",
        "tcg",
        "-smp",
        "1",
        "-m",
        "256M",
        "-vga",
        "std",
        "-nic",
        "none",
        "-no-reboot",
        "-no-shutdown",
        "-monitor",
        "none",
        "-drive",
        "file=target/aether/aether.img,format=raw,if=ide,snapshot=on",
        "-serial",
        &format!("file:{name}.log"),
        "-name",
        "Aether OS",
    ]);
    cmd
}

fn attach_notes(cmd: &mut Command, path: &str) -> Result<()> {
    use notebook::{DISK_SIZE, SERIAL, VOLUME};
    use std::io::{ErrorKind, Read, Write};
    match fs::File::create_new(path) {
        Ok(mut disk) => {
            disk.set_len(DISK_SIZE)?;
            disk.write_all(VOLUME)?;
            disk.sync_all()?;
        }
        Err(e) if e.kind() == ErrorKind::AlreadyExists => {
            let m = fs::symlink_metadata(path)?;
            if !m.is_file() || m.len() != DISK_SIZE {
                return Err("Unexpected notes file. Kept unchanged.".into());
            }
            let mut header = [0; 512];
            fs::File::open(path)?.read_exact(&mut header)?;
            if !header.starts_with(VOLUME) {
                return Err("Invalid notes volume. Kept unchanged.".into());
            }
        }
        Err(e) => return Err(e.into()),
    }
    cmd.args([
        "-drive",
        &format!("file={path},format=raw,if=none,id=notes,cache=writethrough"),
        "-device",
        &format!("ide-hd,drive=notes,bus=ide.0,unit=1,serial={SERIAL}"),
    ]);
    Ok(())
}

pub fn run(qemu: &OsStr) -> Result<()> {
    let output = Command::new(qemu).args(["-display", "help"]).output()?;
    let help = format!(
        "{}\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    let backend = ["gtk", "sdl"]
        .into_iter()
        .find(|&s| help.lines().any(|l| l.trim() == s))
        .ok_or("QEMU needs GTK or SDL")?;
    let display = if backend == "gtk" {
        "gtk,zoom-to-fit=on"
    } else {
        "sdl"
    };
    let name = base("run")?;
    let name = name.as_str();
    println!("Opening {display}. Serial log {name}.log");
    fs::create_dir_all("data")?;
    let mut cmd = machine(qemu, name);
    attach_notes(&mut cmd, "data/notes.img")?;
    let status = cmd.args(["-display", display]).status()?;
    if !status.success() {
        return Err(format!("QEMU exited with {status}").into());
    }
    Ok(())
}

// The child handle is the only process we ever signal, including error paths.
struct Guest(Child);
impl Drop for Guest {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}
impl Guest {
    fn read(&mut self, log: &str) -> Result<Option<(usize, usize)>> {
        if let Some(status) = self.0.try_wait()? {
            return Err(format!("QEMU exited early ({status}), see {log}").into());
        }
        let text = fs::read_to_string(log)?;
        boot_log::inspect(&text).map_err(|e| format!("{e} in {log}: {text:?}").into())
    }
}

pub fn check(qemu: &OsStr, timeout: Duration, hold: Option<u64>) -> Result<()> {
    let name = base(match hold {
        None => "smoke",
        Some(0) => "capture",
        Some(_) => "soak",
    })?;
    let disk = format!("{name}.img");
    verify(qemu, timeout, hold, &name, &disk, None)
}
pub fn interact(qemu: &OsStr, timeout: Duration) -> Result<()> {
    let first = base("interact")?;
    let disk = format!("{first}.img");
    verify(qemu, timeout, Some(0), &first, &disk, Some(0))?;
    for i in 1..=2 {
        verify(qemu, timeout, Some(0), &base("restart")?, &disk, Some(i))?;
    }
    println!("PASS desktop input and two restarts");
    Ok(())
}
fn verify(
    qemu: &OsStr,
    timeout: Duration,
    hold: Option<u64>,
    name: &str,
    disk: &str,
    trial: Option<u8>,
) -> Result<()> {
    let log = format!("{name}.log");
    println!("Serial log {log}");
    let mut cmd = machine(qemu, name);
    attach_notes(&mut cmd, disk)?;
    cmd.args(["-display", "none"]);
    if hold.is_some() {
        cmd.args(["-qmp", "stdio"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped());
    }
    let start = Instant::now();
    let mut vm = Guest(cmd.spawn()?);
    let dims = loop {
        if start.elapsed() >= timeout {
            return Err(format!("boot timed out, see {log}").into());
        }
        if let Some(size) = vm.read(&log)? {
            break size;
        }
        sleep(Duration::from_millis(25));
    };
    println!(
        "READY {}x{} observed after {} ms",
        dims.0,
        dims.1,
        start.elapsed().as_millis()
    );
    sleep(Duration::from_millis(400));
    if let Some(seconds) = hold {
        let mut monitor = Monitor::connect(&mut vm.0)?;
        monitor.inspect_idle()?;
        let text = fs::read_to_string(&log)?;
        let (usable, free) = boot_log::memory(text.lines().nth(3).ok_or("no memory log")?)?;
        let mut scene =
            crate::interaction::Scene::new(dims, usable, free, trial.unwrap_or_default());
        let clock = scene.check(&mut monitor, name)?;
        if trial == Some(0) {
            scene.exercise(&mut monitor, name)?;
        } else if trial.is_some() {
            scene.check_focus(&mut monitor, name)?;
        }
        if seconds > 0 {
            let since = Instant::now();
            let duration = Duration::from_secs(seconds);
            let mut last_check = since;
            while since.elapsed() < duration {
                sleep(Duration::from_secs(1).min(duration.saturating_sub(since.elapsed())));
                if vm.read(&log)? != Some(dims) {
                    return Err("serial state changed".into());
                }
                if last_check.elapsed() >= Duration::from_secs(60) {
                    println!("{} s elapsed", since.elapsed().as_secs());
                    monitor.inspect_idle()?;
                    last_check = Instant::now();
                }
            }
            monitor.inspect_idle()?;
            let after = scene.check(&mut monitor, &format!("{name}-end"))?;
            if seconds >= 3 && clock == after {
                return Err("Guest uptime did not advance".into());
            }
            println!(
                "Idle check passed after {} seconds",
                since.elapsed().as_secs()
            );
        }
    }
    if vm.read(&log)? != Some(dims) {
        return Err("guest lost READY".into());
    }
    println!("PASS {log}");
    Ok(())
}
