//! Listening samples of the Klangzauber variants.
//!
//! ```text
//!  cargo run --release -p klang-dsp --example klangzauber -- <out dir> <song.wav>…
//! ```
//! For each song (48 kHz stereo WAV, 16 bit or float): the original and every variant at half
//! and full amount, all as loud as the original, as `<song>.<variant>.<percent>.wav`. Prints
//! how far each moved the loudness by itself. Writes `tails.js`: the answer of each variant
//! to a click, for a picture of its tail.

#![expect(clippy::print_stdout, reason = "a tool that says what it measured")]

use std::error::Error;
use std::fmt::Write as _;
use std::path::Path;

use klang_dsp::loudness::Meter;
use klang_dsp::magic::{Magic, Variant};
use klang_dsp::{db, to_db};

const RATE: u32 = 48_000;
const BLOCK: usize = 512;
const AMOUNTS: [f32; 2] = [0.5, 1.0];
/// No sample of a song's versions goes above this.
const CEILING_DB: f32 = -1.0;
/// One point of the tail's picture, and how many there are at most.
const POINT_S: f32 = 0.05;
const POINTS: usize = 160;

type Failure = Box<dyn Error>;

fn main() -> Result<(), Failure> {
    let mut args = std::env::args().skip(1);
    let out = args.next().ok_or("usage: <out dir> <song.wav>…")?;
    let out = Path::new(&out);
    for song in args {
        render(Path::new(&song), out)?;
    }
    std::fs::write(out.join("tails.js"), tails())?;
    Ok(())
}

fn name(variant: Variant) -> &'static str {
    match variant {
        Variant::Room => "room",
        Variant::Hall => "hall",
        Variant::Cathedral => "cathedral",
        Variant::NextDoor => "next-door",
        Variant::OldRecord => "old-record",
        Variant::Dream => "dream",
    }
}

fn played(variant: Variant, amount: f32, input: &[f32]) -> Vec<f32> {
    let mut magic = Magic::new(RATE, variant, amount);
    let mut out = input.to_vec();
    for block in out.chunks_mut(BLOCK * 2) {
        magic.process(block);
    }
    out
}

fn loudness(x: &[f32]) -> f32 {
    let mut meter = Meter::new(RATE);
    meter.feed(x);
    meter.integrated()
}

fn render(song: &Path, out: &Path) -> Result<(), Failure> {
    let stem = song.file_stem().and_then(|s| s.to_str()).ok_or("no name")?;
    let original = read_wav(song)?;
    let target = loudness(&original);

    // Every version at the original's loudness.
    let mut versions = vec![("original".to_string(), original.clone())];
    for variant in Variant::ALL {
        for amount in AMOUNTS {
            let mut x = played(variant, amount, &original);
            let moved = loudness(&x) - target;
            let percent = (amount * 100.0) as u32;
            println!("{stem} {} {percent}: {moved:+.2} LU", name(variant));
            let gain = db(-moved);
            x.iter_mut().for_each(|s| *s *= gain);
            versions.push((format!("{}.{percent}", name(variant)), x));
        }
    }

    // One gain for all of a song, so none clips and they stay equally loud.
    let peak = versions
        .iter()
        .flat_map(|(_, x)| x)
        .fold(0.0f32, |peak, s| peak.max(s.abs()));
    let gain = (db(CEILING_DB) / peak).min(1.0);
    println!("{stem}: all versions {:+.2} dB", to_db(gain));
    for (version, mut x) in versions {
        x.iter_mut().for_each(|s| *s *= gain);
        write_wav(&out.join(format!("{stem}.{version}.wav")), &x)?;
    }
    Ok(())
}

/// The level after a click in steps of `POINT_S`, in dB, per variant and amount.
fn tails() -> String {
    let point = (RATE as f32 * POINT_S) as usize;
    let mut click = vec![0.0; point * POINTS * 2];
    click[0] = 0.5;
    click[1] = 0.5;

    let mut js = format!("const TAIL_STEP = {POINT_S};\nconst TAILS = {{\n");
    for variant in Variant::ALL {
        let _ = write!(js, "  \"{}\": {{", name(variant));
        for amount in AMOUNTS {
            let out = played(variant, amount, &click);
            let levels: Vec<String> = out
                .chunks(point * 2)
                .map(|c| {
                    let power = c.iter().map(|s| s * s).sum::<f32>() / c.len() as f32;
                    format!("{:.1}", to_db(power.sqrt()))
                })
                .collect();
            let percent = (amount * 100.0) as u32;
            let _ = write!(js, "\"{percent}\": [{}], ", levels.join(","));
        }
        js.push_str("},\n");
    }
    js.push_str("};\n");
    js
}

/// Reads a stereo WAV of `RATE`, 16 bit or 32 bit float.
fn read_wav(path: &Path) -> Result<Vec<f32>, Failure> {
    let bytes = std::fs::read(path)?;
    if bytes.get(..4) != Some(b"RIFF") || bytes.get(8..12) != Some(b"WAVE") {
        return Err("not a WAV file".into());
    }
    let mut at = 12;
    let mut bits = 0;
    while let Some(head) = bytes.get(at..at + 8) {
        let len = u32::from_le_bytes(head[4..8].try_into()?) as usize;
        let body = &bytes[at + 8..bytes.len().min(at + 8 + len)];
        if &head[..4] == b"fmt " {
            let field = |i: usize| body.get(i..i + 2).map(|b| u16::from_le_bytes([b[0], b[1]]));
            let rate = body.get(4..8).ok_or("short fmt")?;
            if field(2) != Some(2) || u32::from_le_bytes(rate.try_into()?) != RATE {
                return Err("wants 48 kHz stereo".into());
            }
            bits = field(14).ok_or("short fmt")?;
        }
        if &head[..4] == b"data" {
            return samples(body, bits);
        }
        at += 8 + len + len % 2;
    }
    Err("no data".into())
}

fn samples(data: &[u8], bits: u16) -> Result<Vec<f32>, Failure> {
    match bits {
        16 => Ok(data
            .as_chunks::<2>()
            .0
            .iter()
            .map(|b| f32::from(i16::from_le_bytes(*b)) / 32_768.0)
            .collect()),
        32 => Ok(data
            .as_chunks::<4>()
            .0
            .iter()
            .map(|b| f32::from_le_bytes(*b))
            .collect()),
        other => Err(format!("{other} bit not read").into()),
    }
}

/// Writes interleaved stereo as a 32 bit float WAV.
fn write_wav(path: &Path, x: &[f32]) -> Result<(), Failure> {
    const FLOAT: u16 = 3;
    const HEADER: u32 = 44;
    let data = u32::try_from(x.len() * 4)?;
    let mut out = Vec::with_capacity((HEADER + data) as usize);
    out.extend(b"RIFF");
    out.extend((HEADER - 8 + data).to_le_bytes());
    out.extend(b"WAVEfmt ");
    out.extend(16u32.to_le_bytes());
    out.extend(FLOAT.to_le_bytes());
    out.extend(2u16.to_le_bytes());
    out.extend(RATE.to_le_bytes());
    out.extend((RATE * 8).to_le_bytes());
    out.extend(8u16.to_le_bytes());
    out.extend(32u16.to_le_bytes());
    out.extend(b"data");
    out.extend(data.to_le_bytes());
    out.extend(x.iter().flat_map(|s| s.to_le_bytes()));
    std::fs::write(path, out)?;
    Ok(())
}
