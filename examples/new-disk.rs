//! Make a new, blank, formatted disk image.
//!
//! ```text
//! cargo run --example new-disk -- NEW.ATR dos2
//! cargo run --example new-disk -- NEW.ATR sparta "MY DISK"
//! ```
//!
//! The container comes from the file's extension (`.atr` or `.xfd`). The
//! kind of disk is one of `dos2` (DOS 2.0S, 720 × 128 bytes), `dos2d`
//! (DOS 2.0D, 720 × 256), `dos25` (DOS 2.5, 1040 × 128), `mydos`,
//! `mydosd` (double density), `sparta` or `spartad`. The optional name is
//! the volume name, which only SpartaDOS keeps.

use atari_disk::{Container, Layout, Volume, atascii::ascii_to_atascii};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if !(2..=3).contains(&args.len()) {
        eprintln!("usage: cargo run --example new-disk -- NEW.ATR KIND [NAME]");
        std::process::exit(2);
    }
    let path = &args[0];
    let container = match path
        .rsplit('.')
        .next()
        .map(str::to_ascii_lowercase)
        .as_deref()
    {
        Some("atr") => Container::Atr,
        Some("xfd") => Container::Xfd,
        _ => return Err("the file name must end in .atr or .xfd".into()),
    };
    let layout = match args[1].as_str() {
        "dos2" => Layout::Dos2Single,
        "dos2d" => Layout::Dos2Double,
        "dos25" => Layout::Dos25Enhanced,
        "mydos" => Layout::MyDosSingle,
        "mydosd" => Layout::MyDosDouble,
        "sparta" => Layout::SpartaSingle,
        "spartad" => Layout::SpartaDouble,
        other => return Err(format!("unknown kind {other:?}").into()),
    };

    // A blank data disk, ready for files. (It holds no DOS, so it can't be
    // booted: see `Volume::make_bootable`.)
    let mut vol = Volume::format(layout, container)?;
    if let Some(name) = args.get(2) {
        vol.set_volume_name(ascii_to_atascii(name)?)?;
    }

    // `create_new` refuses to overwrite a file that is already there.
    use std::io::Write;
    std::fs::File::create_new(path)?.write_all(&vol.image().to_bytes())?;

    println!(
        "Made {path}: {}, {} sectors free.",
        vol.file_system().name(),
        vol.free_sectors()
    );
    Ok(())
}
