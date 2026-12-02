//! Read one file off an Atari disk image and save it on this computer.
//!
//! ```text
//! cargo run --example extract -- GAMES.ATR PACMAN.COM pacman.com
//! cargo run --example extract -- GAMES.ATR "GAMES>PACMAN.LST" pacman.lst
//! ```
//!
//! The library does no file I/O: this program reads the image file,
//! hands the bytes to the library, and writes out what comes back. The
//! bytes are exactly those in the file on the disk (a text file keeps its
//! ATASCII end-of-line characters, `$9B`).

use atari_disk::{DiskImage, Volume, atascii::ascii_to_atascii};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [image_path, name, out_path] = args.as_slice() else {
        eprintln!("usage: cargo run --example extract -- DISK.ATR NAME OUT-FILE");
        std::process::exit(2);
    };

    // Open the disk: read the file, then give the bytes to the library.
    let vol = Volume::open(DiskImage::from_bytes(&std::fs::read(image_path)?)?)?;

    // Names on the disk are ATASCII bytes. Letters, digits and most
    // punctuation are the same as ASCII, but `ascii_to_atascii` converts
    // anything else too. On MyDOS and SpartaDOS, "DIR>NAME" reaches
    // inside a directory.
    let data = vol.read(ascii_to_atascii(name)?)?;

    std::fs::write(out_path, &data)?;
    println!("Wrote {} bytes to {out_path}.", data.len());
    Ok(())
}
