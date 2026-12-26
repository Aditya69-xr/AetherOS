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

// Windows QEMU rejects dump-guest-core=off. Windows host dumps remain in scope
// for the operator. Other hosts must support the restriction or fail to boot.
const MACHINE: &str = if cfg!(windows) {
    "pc"
} else {
    "pc,dump-guest-core=off"
};
fn machine(qemu: &OsStr, name: Option<&str>) -> Command {
    let serial = name.map_or_else(|| String::from("null"), |s| format!("file:{s}.log"));
    let mut cmd = Command::new(qemu);
    let res = std::env::var("AETHER_DISPLAY").unwrap_or_default();
    let code = match res.as_str() {
        "720" => "7",
        "1080" => "1",
        _ => "9",
    };
    let ram = match std::env::var("AETHER_RAM").as_deref() {
        Ok("256") => "256M",
        Ok("2048") => "2048M",
        Ok("1024") => "1024M",
        _ => "4096M",
    };
    cmd.args([
        "-rtc",
        "base=localtime",
        "-fw_cfg",
        &format!("name=opt/aether/display,string={code}"),
        "-machine",
        MACHINE,
        "-accel",
        "tcg",
        "-smp",
        "1",
        "-m",
        ram,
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
        &serial,
        "-parallel",
        "none",
        "-name",
        if name.is_none() {
            "Aether OS - RAM only"
        } else {
            "Aether OS"
        },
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

pub fn run(qemu: &OsStr, private: bool) -> Result<()> {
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
        "gtk,zoom-to-fit=off"
    } else {
        "sdl"
    };
    let mut cmd = if private {
        println!("Opening a RAM-only guest without a notes disk");
        machine(qemu, None)
    } else {
        let name = base("run")?;
        println!("Opening {display}. Serial log {name}.log");
        fs::create_dir_all("data")?;
        let mut command = machine(qemu, Some(&name));
        attach_notes(&mut command, "data/notes.img")?;
        command
    };
    if std::env::var("AETHER_DISPLAY").as_deref() == Ok("1080") {
        cmd.arg("-full-screen");
    }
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
pub fn latency(qemu: &OsStr, timeout: Duration) -> Result<()> {
    let name = base("latency")?;
    verify(
        qemu,
        timeout,
        Some(0),
        &name,
        &format!("{name}.img"),
        Some(9),
    )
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
    let mut cmd = machine(qemu, Some(name));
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
            let want = match std::env::var("AETHER_DISPLAY").as_deref() {
                Ok("720") => (1280, 720),
                Ok("1080") => (1920, 1080),
                _ => (1600, 900),
            };
            if size != want {
                return Err(format!("requested {want:?} got {size:?}, see {log}").into());
            }
            let text = fs::read_to_string(&log)?;
            let (usable, _) = boot_log::memory(text.lines().nth(3).ok_or("missing memory")?)?;
            let mb = match std::env::var("AETHER_RAM").as_deref() {
                Ok("256") => 256,
                Ok("2048") => 2048,
                Ok("1024") => 1024,
                _ => 4096,
            };
            if !(mb - 32..=mb).contains(&(usable >> 20)) {
                return Err("unexpected frame capacity".into());
            }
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
        if trial == Some(9) {
            monitor.latency(name, dims)?;
            if vm.read(&log)? != Some(dims) {
                return Err("guest failed during measurement".into());
            }
            return Ok(());
        }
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

/// Exercise exactly the private launch device set with a test-only QMP pipe.
/// No serial file, user data, or writeable secondary media available.
pub fn privacy(qemu: &OsStr) -> Result<()> {
    let dims = match std::env::var("AETHER_DISPLAY").as_deref() {
        Ok("720") => (1280, 720),
        Ok("1080") => (1920, 1080),
        _ => (1600, 900),
    };
    for i in 0..2 {
        let mut cmd = machine(qemu, None);
        cmd.args(["-display", "none", "-qmp", "stdio"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped());
        let mut vm = Guest(cmd.spawn()?);
        let mut m = Monitor::connect(&mut vm.0)?;
        m.private_devices()?;
        let id = SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos();
        let name = format!("target/aether/ram-{id}");
        let mut scene = crate::interaction::Scene::ephemeral(dims);
        sleep(Duration::from_millis(1600));
        scene.check(&mut m, &name)?;
        m.inspect_idle()?;
        if i == 0 {
            scene.ram_note(&mut m, &name)?
        }
    }
    println!("PASS private guest dropped the synthetic note on restart");
    Ok(())
}
// Test-only NIC on an internal QEMU hub with no other peers or host backend.
// Capture from power-on. The control boots the NIC firmware instead of Aether.
pub fn traffic(qemu: &OsStr, timeout: Duration) -> Result<()> {
    let dims = match std::env::var("AETHER_DISPLAY").as_deref() {
        Ok("720") => (1280, 720),
        Ok("1080") => (1920, 1080),
        _ => (1600, 900),
    };
    for control in [true, false] {
        let stamp = SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos();
        let name = format!("target/aether/ram-traffic-{stamp}-{}", std::process::id());
        let path = format!("{name}.pcap");
        fs::File::create_new(&path)?;
        let mut command = machine(qemu, None);
        command
            .args([
                "-display",
                "none",
                "-qmp",
                "stdio",
                "-netdev",
                "hubport,id=lab,hubid=7",
                "-device",
                "e1000,netdev=lab",
                "-object",
                &format!("filter-dump,id=record,netdev=lab,file={path}"),
                "-boot",
                if control {
                    "order=n,strict=on"
                } else {
                    "order=c,strict=on"
                },
            ])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped());
        let mut guest = Guest(command.spawn()?);
        let mut monitor = Monitor::connect(&mut guest.0)?;
        if control {
            let start = Instant::now();
            while fs::metadata(&path)?.len() <= 24 {
                if guest.0.try_wait()?.is_some() || start.elapsed() > timeout {
                    return Err("no firmware packet recorded on isolated hub".into());
                }
                sleep(Duration::from_millis(100));
            }
        } else {
            let mut scene = crate::interaction::Scene::ephemeral(dims);
            scene.check(&mut monitor, &name)?;
            scene.ram_note(&mut monitor, &name)?;
            scene.browser(&mut monitor, &name)?;
            scene.reset_private(&mut monitor, &name)?;
            sleep(Duration::from_secs(5));
            monitor.inspect_idle()?;
        }
        monitor.quit()?;
        let deadline = Instant::now() + Duration::from_secs(8);
        loop {
            if let Some(status) = guest.0.try_wait()? {
                if !status.success() {
                    return Err("capture shutdown failed".into());
                }
                break;
            }
            if Instant::now() > deadline {
                return Err("capture shutdown timeout".into());
            }
            sleep(Duration::from_millis(50));
        }
        let bytes = fs::metadata(&path)?.len();
        if bytes > 16 * 1024 * 1024 {
            return Err("capture too large".into());
        }
        let data = fs::read(&path)?;
        if !valid_capture(&data, control) {
            return Err(
                format!("invalid capture or unexpected traffic {path} ({bytes} bytes)").into(),
            );
        }
        println!(
            "PASS {} {path} ({bytes} bytes)",
            if control {
                "firmware packet detected"
            } else {
                "zero guest packets"
            }
        );
    }
    Ok(())
}

// Windows QEMU writes little-endian classic pcap, link type Ethernet.
fn valid_capture(data: &[u8], control: bool) -> bool {
    if data.len() < 24
        || data[..8] != [0xd4, 0xc3, 0xb2, 0xa1, 2, 0, 4, 0]
        || data[20..24] != [1, 0, 0, 0]
    {
        return false;
    }
    if !control {
        return data.len() == 24;
    }
    if data.len() < 54 {
        return false;
    }
    let len = u32::from_le_bytes(data[32..36].try_into().unwrap()) as usize;
    (14..=data.len() - 40).contains(&len)
}
#[test]
fn capture_requires_header_and_detects_any_extra_byte() {
    let mut buf = vec![
        0xd4, 0xc3, 0xb2, 0xa1, 2, 0, 4, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0xff, 0xff, 0, 0, 1, 0, 0, 0,
    ];
    assert!(valid_capture(&buf, false));
    assert!(!valid_capture(&buf, true));
    assert!(!valid_capture(&buf[..23], false));
    buf.push(0);
    assert!(!valid_capture(&buf, false));
    buf.resize(54, 0);
    buf[32] = 14;
    assert!(valid_capture(&buf, true));
    assert!(!valid_capture(&buf, false));
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn private_launch_has_no_persistent_media_or_logs() {
        let cmd = machine(OsStr::new("qemu"), None);
        let args: Vec<_> = cmd.get_args().map(|s| s.to_str().unwrap()).collect();
        for (key, v) in [
            ("-nic", "none"),
            ("-machine", MACHINE),
            ("-monitor", "none"),
            ("-serial", "null"),
            ("-parallel", "none"),
        ] {
            assert!(args.windows(2).any(|a| a == [key, v]))
        }
        assert_eq!(args.iter().filter(|&&a| a == "-drive").count(), 1);
        assert!(args.iter().any(|a| a.ends_with("snapshot=on")));
        assert!(!args
            .iter()
            .any(|a| a.contains("notes.img") || a.contains(".log") || a.contains("netdev")));
    }
}
