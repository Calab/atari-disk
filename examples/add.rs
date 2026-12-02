//! Copy a file from this computer onto an Atari disk image.
//!
//! ```text
//! cargo run --example add -- GAMES.ATR HELLO.COM hello.com
//! cargo run --example add -- GAMES.ATR "GAMES>HELLO.COM" hello.com
//! ```
//!
//! The bytes are stored as they are, so a program should already be in
//! the Atari's binary load format. The disk is changed in memory, then
//! saved. Keep a backup of any disk you care about.

use atari_disk::{DiskImage, Volume, atascii::ascii_to_atascii};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [image_path, name, file_path] = args.as_slice() else {
        eprintln!("usage: cargo run --example add -- DISK.ATR NAME FILE");
        std::process::exit(2);
    };

    let mut vol = Volume::open(DiskImage::from_bytes(&std::fs::read(image_path)?)?)?;
    let data = std::fs::read(file_path)?;
    let name = ascii_to_atascii(name)?;

    // Refused (with a plain-English error) if the name is bad, the file
    // exists already, or the disk is full. A refused write changes
    // nothing: every change is all or nothing. The `None` is the date and
    // time to give the file, which only SpartaDOS keeps: pass
    // `Some(Timestamp::new(..)?)` to set one.
    // To replace an existing file, call `vol.set_overwrite(true)` first.
    vol.write(&name, &data, None)?;

    // Save: write the new image beside the old one, then swap it in, so
    // a crash part-way can't leave a half-written disk.
    let temp = format!("{image_path}.tmp");
    std::fs::write(&temp, vol.image().to_bytes())?;
    std::fs::rename(&temp, image_path)?;

    println!(
        "Added {} bytes to {image_path}; {} sectors free.",
        data.len(),
        vol.free_sectors()
    );
    Ok(())
}
