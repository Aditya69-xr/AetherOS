use bootloader::{BiosBoot, BootConfig};
use std::{error::Error, fs, path::Path};

pub fn build(uefi: bool) -> Result<(), Box<dyn Error>> {
    let elf = Path::new("target/x86_64-unknown-none/release/kernel");
    if !elf.is_file() {
        return Err("Missing bare-metal kernel. Run dev.ps1 build first.".into());
    }
    let directory = Path::new("target/aether");
    fs::create_dir_all(directory)?;
    let mut config = BootConfig::default();
    config.frame_buffer.minimum_framebuffer_width = Some(1024);
    config.frame_buffer.minimum_framebuffer_height = Some(768);
    config.frame_buffer_logging = false;
    config.serial_logging = false;

    // Publish only a complete image. An interrupted build leaves the last boot intact.
    let temp = directory.join(format!("aether-{}.tmp", std::process::id()));
    let image = directory.join(if uefi {
        "aether-uefi.img"
    } else {
        "aether.img"
    });
    if uefi {
        #[cfg(feature = "uefi")]
        bootloader::UefiBoot::new(elf)
            .set_boot_config(&config)
            .create_disk_image(&temp)?;
        #[cfg(not(feature = "uefi"))]
        return Err("UEFI build feature required".into());
    } else {
        BiosBoot::new(elf)
            .set_boot_config(&config)
            .create_disk_image(&temp)?;
    }
    fs::rename(temp, &image)?;
    println!(
        "{} image {} ({} bytes)",
        if uefi { "UEFI" } else { "BIOS" },
        image.display(),
        image.metadata()?.len()
    );
    Ok(())
}
