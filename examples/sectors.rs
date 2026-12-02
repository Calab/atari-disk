//! Look at, or change, one sector of a disk image.
//!
//! ```text
//! cargo run --example sectors -- GAMES.ATR 360          # hex dump of the VTOC
//! cargo run --example sectors -- GAMES.ATR 1 E5         # fill with $E5
//! ```
//!
//! Sectors are numbered from 1, as DOS numbers them: sector 360 is the
//! VTOC (the free-sector map) on a DOS 2 disk, and 361 the start of the
//! directory. This works on any image, even
//! one with no file system the library knows. Filling a sector changes
//! the disk, and can damage it: use a copy.

use atari_disk::DiskImage;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if !(2..=3).contains(&args.len()) {
        eprintln!("usage: cargo run --example sectors -- DISK.ATR SECTOR [FILL-BYTE-IN-HEX]");
        std::process::exit(2);
    }
    let path = &args[0];
    let n: u32 = args[1].parse()?;

    let mut image = DiskImage::from_bytes(&std::fs::read(path)?)?;

    // A bad sector number is an error, not a panic.
    let bytes = image.sector(n)?;
    println!("{path}, sector {n} ({} bytes):", bytes.len());
    for (i, row) in bytes.chunks(16).enumerate() {
        let hex: Vec<String> = row.iter().map(|b| format!("{b:02X}")).collect();
        let text: String = row
            .iter()
            .map(|&b| {
                if (0x20..0x7F).contains(&b) {
                    b as char
                } else {
                    '.'
                }
            })
            .collect();
        println!("{:03X}: {}  {text}", i * 16, hex.join(" "));
    }

    if let Some(fill) = args.get(2) {
        let byte = u8::from_str_radix(fill, 16)?;
        // `write_sector` takes exactly one sector's worth of bytes. That's
        // the disk's sector size, except in the first three sectors of a
        // double-density disk, which hold 128 bytes: ask `sector_len`.
        let fill = vec![byte; image.sector_len(n)];
        image.write_sector(n, &fill)?;
        std::fs::write(path, image.to_bytes())?;
        println!("Filled the sector with ${byte:02X} and saved {path}.");
    }
    Ok(())
}
