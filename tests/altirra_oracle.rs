//! Check the writer against the real DOS 2.0S, run in AltirraSDL (headless).
//! Each scenario is a list of changes (write a file, delete, rename, lock,
//! unlock) made to a freshly formatted disk twice: once by this crate, once by
//! a BASIC program run on an Atari with DOS 2.0S. The VTOC, the directory and
//! every sector of every file, but for the unused end of each file's last
//! sector (which DOS fills from its buffer), must then be the same.
//!
//! Needs AltirraSDL (built, see `private/tools/ad.py`), python3, and a DOS 2.0S
//! boot disk at `private/tmp/replay/dos.atr` (not published). Skipped when
//! they are missing, and ignored unless asked for:
//!
//! ```text
//! cargo test --test altirra_oracle -- --ignored --nocapture
//! SEEDS=3 or SEEDS=1-6 picks scenarios
//! ```

use atari_disk::{Container, Layout, SectorUse, Volume};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

#[derive(Debug, Clone)]
enum Op {
    Write(String, usize),
    Delete(String),
    Rename(String, String),
    Lock(String),
    Unlock(String),
}

/// The BASIC program that does the ops on drive 2. File byte `k` is
/// `k % 255 + 1`, which is what `A$` (CHR$(1) to CHR$(255)) prints.
fn program(ops: &[Op]) -> String {
    let mut s = String::from(
        "5 POKE 1536,0\n10 DIM A$(255),N$(20):FOR I=1 TO 255:A$(I,I)=CHR$(I):NEXT I\n",
    );
    let mut line = 20;
    for op in ops {
        match op {
            Op::Write(name, size) => s += &format!("{line} N$=\"D2:{name}\":N={size}:GOSUB 1000\n"),
            Op::Delete(name) => s += &format!("{line} XIO 33,#1,0,0,\"D2:{name}\"\n"),
            Op::Rename(a, b) => s += &format!("{line} XIO 32,#1,0,0,\"D2:{a},{b}\"\n"),
            Op::Lock(name) => s += &format!("{line} XIO 35,#1,0,0,\"D2:{name}\"\n"),
            Op::Unlock(name) => s += &format!("{line} XIO 36,#1,0,0,\"D2:{name}\"\n"),
        }
        line += 1;
    }
    s += &format!("{line} POKE 1536,1:PRINT \"DONE\":END\n");
    s += "1000 OPEN #1,8,0,N$\n";
    s += "1010 IF N>=255 THEN PRINT #1;A$;:N=N-255:GOTO 1010\n";
    s += "1020 IF N>0 THEN PRINT #1;A$(1,N);\n";
    s += "1030 CLOSE #1:RETURN\n";
    s
}

fn data(size: usize) -> Vec<u8> {
    (0..size).map(|k| (k % 255) as u8 + 1).collect()
}

/// The same op done by this crate.
fn apply(vol: &mut Volume, op: &Op) -> atari_disk::Result<()> {
    match op {
        Op::Write(name, size) => vol.write(name, &data(*size), None),
        Op::Delete(name) => vol.delete(name),
        Op::Rename(a, b) => vol.rename(a, b),
        Op::Lock(name) => vol.lock(name),
        Op::Unlock(name) => vol.unlock(name),
    }
}

struct Rng(u64);
impl Rng {
    fn next(&mut self, n: u64) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (self.0 >> 33) % n
    }
}

/// A scenario: random ops this crate can do (so DOS must too).
fn scenario(seed: u64, blank: &Volume) -> (Vec<Op>, Volume) {
    let mut rng = Rng(seed);
    let mut vol = Volume::open(blank.image().clone()).unwrap();
    let mut names: Vec<String> = Vec::new();
    let mut ops = Vec::new();
    let mut counter = 0;
    let wanted = 6 + rng.next(8);
    let mut tries = 0;
    while ops.len() < wanted as usize && tries < 100 {
        tries += 1;
        counter += 1;
        let size = match rng.next(8) {
            0 => 0,
            1 => [1, 124, 125, 126, 249, 250, 251][rng.next(7) as usize],
            2 => 125 * (1 + rng.next(20)) as usize,
            3 => 5000 + rng.next(10_000) as usize,
            _ => rng.next(3000) as usize,
        };
        let pick = |rng: &mut Rng| names[rng.next(names.len() as u64) as usize].clone();
        let op = match rng.next(14) {
            0..=7 => Op::Write(format!("FILE{counter}"), size),
            8..=10 if !names.is_empty() => Op::Delete(pick(&mut rng)),
            11 | 12 if !names.is_empty() => Op::Rename(pick(&mut rng), format!("NEW{counter}")),
            13 if !names.is_empty() => {
                let n = pick(&mut rng);
                if vol.entry(&n).map(|e| e.locked).unwrap_or(false) {
                    Op::Unlock(n)
                } else {
                    Op::Lock(n)
                }
            }
            _ => continue,
        };
        // (A zero-byte file isn't something BASIC's OPEN/CLOSE leaves out, but
        // keep to what DOS is sure to do the same.)
        if apply(&mut vol, &op).is_err() {
            continue;
        }
        names = vol
            .list("")
            .unwrap()
            .into_iter()
            .map(|e| e.name_text())
            .collect();
        ops.push(op);
    }
    (ops, vol)
}

struct Tools {
    dir: PathBuf,
    script: PathBuf,
}

fn tools() -> Option<Tools> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let dir = root.join("private/tmp/replay");
    let script = root.join("private/tools/ad.py");
    let exe = PathBuf::from(std::env::var("HOME").ok()?)
        .join("AltirraSDL/build/linux-release/src/AltirraSDL/AltirraSDL");
    let python = Command::new("python3")
        .arg("--version")
        .stdout(Stdio::null())
        .status()
        .is_ok();
    (python && exe.exists() && script.exists()).then_some(Tools { dir, script })
}

/// Run the ops on the real DOS from this blank disk, and give back the disk.
fn real(t: &Tools, tag: &str, dos: &Path, blank: &[u8], ops: &[Op]) -> Vec<u8> {
    let (bas, work, boot) = (
        t.dir.join(format!("{tag}.bas")),
        t.dir.join(format!("{tag}.atr")),
        t.dir.join(format!("{tag}_boot.atr")),
    );
    std::fs::write(&bas, program(ops)).unwrap();
    std::fs::write(&work, blank).unwrap();
    std::fs::copy(dos, &boot).unwrap();
    // (The most it waits: it stops as soon as the program says it is done.)
    let frames = 3000 + 3000 * ops.len();
    let status = Command::new("python3")
        .env("SDL_VIDEODRIVER", "dummy")
        .arg("-I")
        .arg(&t.script)
        .arg("run")
        .arg(&boot)
        .arg(&work)
        .arg(&bas)
        .arg(frames.to_string())
        .arg(t.dir.join(format!("{tag}.png")))
        .status()
        .unwrap();
    assert!(status.success(), "{tag}: ad.py failed");
    let after = std::fs::read(&work).unwrap();
    assert_ne!(after, blank, "{tag}: DOS changed nothing: did it run?");
    after
}

/// What differs between our disk and DOS's, as text: the VTOC, the directory,
/// each file's links and used data, but not the unused end of a last sector or
/// sectors nothing uses.
fn differences(ours: &Volume, theirs: &Volume) -> Vec<String> {
    let map = ours.sector_map().unwrap();
    let mut out = Vec::new();
    for (n, used_as) in map.iter().enumerate().skip(1) {
        let (a, b) = (
            ours.read_sector(n as u32).unwrap(),
            theirs.read_sector(n as u32).unwrap(),
        );
        let compared = match used_as {
            SectorUse::System => 100,
            SectorUse::Directory(_) => a.len(),
            // Data, then the three bytes of file number and link; the last
            // sector's used count is in the third.
            SectorUse::File(_) => {
                let size = a.len();
                let used = usize::from(a[size - 1]);
                if a[size - 2] == 0 && a[size - 3] & 3 == 0 {
                    used.min(size - 3)
                } else {
                    size - 3
                }
            }
            _ => 0,
        };
        let mut bad = a[..compared] != b[..compared];
        if matches!(used_as, SectorUse::File(_)) {
            let size = a.len();
            bad |= a[size - 3..] != b[size - 3..];
        }
        if bad {
            let at = (0..compared).find(|&k| a[k] != b[k]).unwrap_or(compared);
            out.push(format!(
                "sector {n} ({:?}) differs at byte {at}: ours {:02X?}, theirs {:02X?}",
                used_as,
                &a[at.min(a.len())..(at + 6).min(a.len())],
                &b[at.min(b.len())..(at + 6).min(b.len())]
            ));
        }
    }
    out
}

fn seeds() -> std::ops::RangeInclusive<u64> {
    // (SEEDS=2 runs one scenario, SEEDS=1-6 a range.)
    std::env::var("SEEDS").ok().map_or(1..=4, |v| {
        let (a, b) = v.split_once('-').unwrap_or((&v, &v));
        a.parse().unwrap()..=b.parse().unwrap()
    })
}

/// Replay scenarios on a blank disk of this layout with this DOS booted: the
/// path is under the crate (a boot disk in `samples/` or `private/tmp/replay/`).
fn replay(layout: Layout, dos: &str) {
    let Some(t) = tools() else {
        println!("AltirraSDL or python3 not found: skipped");
        return;
    };
    let dos = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(dos);
    if !dos.exists() {
        println!("{} not found: skipped", dos.display());
        return;
    }
    let blank = Volume::format(layout, Container::Atr).unwrap();
    let mut failures = 0;
    for seed in seeds() {
        let (ops, vol) = scenario(seed, &blank);
        let tag = format!("{layout:?}{seed}");
        let theirs = real(&t, &tag, &dos, &blank.image().to_bytes(), &ops);
        std::fs::write(
            t.dir.join(format!("{tag}_ours.atr")),
            vol.image().to_bytes(),
        )
        .unwrap();
        let theirs = Volume::open(atari_disk::DiskImage::from_bytes(&theirs).unwrap()).unwrap();
        let diff = differences(&vol, &theirs);
        if diff.is_empty() {
            println!("{layout:?} scenario {seed}: identical ({} ops)", ops.len());
        } else {
            failures += 1;
            println!("{layout:?} scenario {seed}: {} sectors differ", diff.len());
            for d in diff.iter().take(4) {
                println!("  {d}");
            }
            for op in &ops {
                println!("    {op:?}");
            }
        }
        // What the real DOS wrote is sound as far as validate can tell.
        assert_eq!(theirs.validate().unwrap(), [], "{seed}: DOS's disk");
        assert_eq!(vol.validate().unwrap(), [], "{seed}: our disk");
    }
    assert_eq!(failures, 0, "{failures} scenarios differ from the real DOS");
}

#[test]
#[ignore = "needs AltirraSDL and a DOS 2.0S disk"]
fn the_writer_matches_the_real_dos_2() {
    replay(Layout::Dos2Single, "private/tmp/replay/dos.atr");
}

#[test]
#[ignore = "needs AltirraSDL and a MyDOS 4.5 disk"]
fn the_writer_matches_the_real_mydos() {
    replay(Layout::MyDosSingle, "samples/MyDOS/SD MyDOS45.atr");
}
