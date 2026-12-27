#![forbid(unsafe_code)]
mod image;
mod interaction;
mod monitor;
mod vm;

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

fn main() -> Result<()> {
    let mut args = std::env::args_os().skip(1);
    let task = args.next().unwrap_or_else(|| "build".into());
    if task == "build" {
        return image::build(false);
    }
    #[cfg(feature = "uefi")]
    if task == "uefi" {
        return image::build(true);
    }
    let qemu = args.next().ok_or("expected path to QEMU")?;
    let seconds = args
        .next()
        .ok_or("expected boot timeout")?
        .to_string_lossy()
        .parse::<u64>()?;
    if !(1..=600).contains(&seconds) {
        return Err("boot timeout must be 1..600 seconds".into());
    }
    let timeout = std::time::Duration::from_secs(seconds);
    match task.to_str() {
        Some("latency") => vm::latency(&qemu, timeout),
        Some("interact") => vm::interact(&qemu, timeout),
        Some("run") => vm::run(&qemu, false),
        Some("private") => vm::run(&qemu, true),
        Some("traffic")=>vm::traffic(&qemu,timeout),
        Some("privacy") => vm::privacy(&qemu),
        Some("smoke") => {
            for n in 1..=2 {
                println!("Cold boot {n}");
                vm::check(&qemu, timeout, None)?;
            }
            Ok(())
        }
        Some("capture") => vm::check(&qemu, timeout, Some(0)),
        Some("soak") => {
            let hold = args
                .next()
                .ok_or("expected duration")?
                .to_string_lossy()
                .parse::<u64>()?;
            if !(1..=7200).contains(&hold) {
                return Err("soak duration must be 1..7200 seconds".into());
            }
            vm::check(&qemu, timeout, Some(hold))
        }
        _ => Err(
            "expected build, run, private, privacy, traffic, latency, smoke, capture, interact or soak"
                .into(),
        ),
    }
}
