//! Measures how restless presets look and writes the table `src/known.bin`.
//!
//! ```text
//! cargo run --release -p klang-milkdrop --example measure -- \
//!     values <out.tsv> <part>/<parts> <textures|-> <folder>...
//! cargo run --release -p klang-milkdrop --example measure -- \
//!     table crates/milkdrop/src/known.bin <values.tsv>...
//! ```
//!
//! Every preset is drawn at 320x180 with the same made-up sound. The measure: the change of
//! the picture over a tenth of a second, in blocks of 8x8 and without its mean colour, so
//! that grain and flashes of the whole picture do not count; its median over four seconds.
//! `values` goes on where an earlier run of the same file stopped; `parts` runs share the
//! work. A preset with an empty picture or one where nothing moves is marked in the table as
//! standing still, and `Picker` leaves it out.
//!
//! The table was measured with lactea 0.4.0. Run this again, from new values files, when the
//! version of `lactea` changes what presets look like, or for another collection; the run of
//! 12,315 presets takes a good hour.
//!
//! `SEED` and `OFFSET` (seconds into the sound) in the environment vary a run, to see how
//! far the values repeat.
// A command line tool.
#![allow(clippy::print_stdout, clippy::print_stderr)]

#[path = "../src/hash.rs"]
mod hash;

use std::collections::{BTreeMap, HashSet};
use std::f32::consts::TAU;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::Duration;

use klang_milkdrop::{Setup, Shelf, Show, State};

const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
const WIDTH: usize = 320;
const HEIGHT: usize = 180;
const ROW: usize = WIDTH * 4;
/// Pixels a side of the blocks compared.
const BLOCK: usize = 8;
const FPS: u32 = 60;
/// Frames until the picture has settled, and until the end.
const SETTLED: u32 = 2 * FPS;
const END: u32 = 6 * FPS;
/// Frames apart that are compared.
const APART: usize = 6;
/// Spread of the blocks' brightness below which a picture counts as empty.
const EMPTY: f32 = 0.01;
const RATE: u32 = 48_000;
/// A change below this and nothing moves: a still or black picture with a rare flash, which
/// is not calm but broken.
const STILL: f32 = 0.0001;
/// What stands for a preset without a value.
const NONE: &str = "-";
/// The rank byte of a preset that shows nothing or stands still, as `known.rs` reads it.
const STILL_MARK: u8 = u8::MAX;

fn main() -> Result<(), String> {
    let args: Vec<PathBuf> = std::env::args_os().skip(1).map(PathBuf::from).collect();
    match args.as_slice() {
        [what, out, part, textures, folders @ ..] if what.as_os_str() == "values" => {
            values(out, part, textures, folders)
        }
        [what, out, from @ ..] if what.as_os_str() == "table" => table(out, from),
        _ => Err("see the head of measure.rs".into()),
    }
}

/// Appends a line `hash value path` for each preset of this part not yet in `out`.
fn values(out: &Path, part: &Path, textures: &Path, folders: &[PathBuf]) -> Result<(), String> {
    let (part, parts) = part
        .to_str()
        .and_then(|p| p.split_once('/'))
        .and_then(|(a, b)| Some((a.parse::<usize>().ok()?, b.parse::<usize>().ok()?)))
        .ok_or("the part is like 0/3")?;
    let textures: Vec<PathBuf> = match textures.as_os_str() == "-" {
        true => Vec::new(),
        false => vec![textures.to_path_buf()],
    };
    let number = |name| std::env::var(name).ok().and_then(|v| v.parse::<f32>().ok());
    let seed = number("SEED").unwrap_or(1.0) as u32;
    let offset = number("OFFSET").unwrap_or(0.0);

    let done: HashSet<u64> = read(out).into_keys().collect();
    let mut file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(out)
        .map_err(|e| e.to_string())?;
    let card = Card::open()?;

    let shelf = Shelf::scan(folders);
    for preset in shelf.presets().iter().skip(part).step_by(parts.max(1)) {
        let text = std::fs::read(preset.path()).map_err(|e| e.to_string())?;
        let hash = hash::content(&text);
        if done.contains(&hash) {
            continue;
        }
        let setup = Setup {
            format: FORMAT,
            width: WIDTH as u32,
            height: HEIGHT as u32,
            textures: textures.clone(),
            seed: u64::from(seed),
            fps: 60,
        };
        let value = card.measure(setup, preset.path(), seed, offset)?;
        let value = value.map_or(NONE.into(), |v| format!("{v:.6}"));
        writeln!(file, "{hash:016x}\t{value}\t{}", preset.path().display())
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// The values of a file by hash; none for a preset that has no value.
fn read(from: &Path) -> BTreeMap<u64, Option<f32>> {
    let text = std::fs::read(from).unwrap_or_default();
    String::from_utf8_lossy(&text)
        .lines()
        .filter_map(|line| {
            let mut fields = line.split('\t');
            let hash = u64::from_str_radix(fields.next()?, 16).ok()?;
            Some((hash, fields.next()?.parse().ok()))
        })
        .collect()
}

/// Ranks all values that move together, marks the others, and writes them as `known.rs`
/// reads them.
fn table(out: &Path, from: &[PathBuf]) -> Result<(), String> {
    let measured: BTreeMap<u64, Option<f32>> = from
        .iter()
        .flat_map(|f| read(f))
        .map(|(hash, value)| (hash, value.filter(|v| *v >= STILL)))
        .collect();
    let mut sorted: Vec<f32> = measured.values().filter_map(|v| *v).collect();
    sorted.sort_by(f32::total_cmp);
    let last = sorted.len().saturating_sub(1).max(1);
    let highest = usize::from(STILL_MARK - 1);

    // the map is sorted by hash, as the table has to be
    let bytes: Vec<u8> = measured
        .iter()
        .flat_map(|(hash, value)| {
            let rank = value.map_or(STILL_MARK, |value| {
                let below = sorted.partition_point(|v| v.total_cmp(&value).is_lt());
                ((below * highest + last / 2) / last) as u8
            });
            hash.to_le_bytes().into_iter().chain([rank])
        })
        .collect();
    std::fs::write(out, bytes).map_err(|e| e.to_string())?;
    println!("{} presets, {} move", measured.len(), sorted.len());
    Ok(())
}

struct Card {
    device: wgpu::Device,
    queue: wgpu::Queue,
    target: wgpu::Texture,
    buffer: wgpu::Buffer,
}

impl Card {
    fn open() -> Result<Card, String> {
        let instance = wgpu::Instance::default();
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            ..Default::default()
        }))
        .map_err(|e| e.to_string())?;
        let (device, queue) = pollster::block_on(adapter.request_device(&Default::default()))
            .map_err(|e| e.to_string())?;
        let target = device.create_texture(&wgpu::TextureDescriptor {
            label: None,
            size: wgpu::Extent3d {
                width: WIDTH as u32,
                height: HEIGHT as u32,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        // 1280 bytes a row: a multiple of what a copy wants
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: (ROW * HEIGHT) as u64,
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Ok(Card {
            device,
            queue,
            target,
            buffer,
        })
    }

    /// None for a preset that does not load or shows an empty picture.
    fn measure(
        &self,
        setup: Setup,
        preset: &Path,
        seed: u32,
        offset: f32,
    ) -> Result<Option<f32>, String> {
        let mut show = Show::new(&self.device, &self.queue, setup)?;
        let view = self.target.create_view(&Default::default());
        show.set_blend(0.0);
        show.load(preset);
        while *show.state() == State::Loading {
            show.draw(&view, 0.0);
            std::thread::sleep(Duration::from_millis(1));
        }
        if matches!(show.state(), State::Failed(_)) {
            return Ok(None);
        }

        let mut pictures: Vec<Vec<f32>> = Vec::new();
        let mut spread = 0.0;
        for frame in 0..END {
            show.sound(&sound(frame, seed, offset), RATE);
            show.draw(&view, f64::from(frame) / f64::from(FPS));
            if frame < SETTLED {
                continue;
            }
            let mut picture = blocks(&self.pixels()?);
            spread += centre(&mut picture);
            pictures.push(picture);
        }
        if spread / (pictures.len() as f32) < EMPTY {
            return Ok(None);
        }

        let mut changes: Vec<f32> = pictures
            .windows(APART + 1)
            .map(|w| difference(&w[0], &w[APART]))
            .collect();
        changes.sort_by(f32::total_cmp);
        Ok(Some(changes[changes.len() / 2]))
    }

    fn pixels(&self) -> Result<Vec<u8>, String> {
        let mut encoder = self.device.create_command_encoder(&Default::default());
        let layout = wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(ROW as u32),
            rows_per_image: None,
        };
        let into = wgpu::TexelCopyBufferInfo {
            buffer: &self.buffer,
            layout,
        };
        encoder.copy_texture_to_buffer(self.target.as_image_copy(), into, self.target.size());
        self.queue.submit(Some(encoder.finish()));
        self.buffer.slice(..).map_async(wgpu::MapMode::Read, drop);
        self.device
            .poll(wgpu::PollType::wait_indefinitely())
            .map_err(|e| e.to_string())?;
        let pixels = self
            .buffer
            .slice(..)
            .get_mapped_range()
            .map_err(|e| e.to_string())?
            .to_vec();
        self.buffer.unmap();
        Ok(pixels)
    }
}

/// The mean of each block and colour, 0..1.
fn blocks(rgba: &[u8]) -> Vec<f32> {
    let (across, down) = (WIDTH / BLOCK, HEIGHT.div_ceil(BLOCK));
    let mut sums = vec![0.0; across * down * 3];
    let mut counts = vec![0.0; across * down];
    for (at, pixel) in rgba.as_chunks::<4>().0.iter().enumerate() {
        let block = at / WIDTH / BLOCK * across + at % WIDTH / BLOCK;
        counts[block] += 1.0;
        for (colour, &value) in pixel[..3].iter().enumerate() {
            sums[block * 3 + colour] += f32::from(value) / f32::from(u8::MAX);
        }
    }
    for (at, sum) in sums.iter_mut().enumerate() {
        *sum /= counts[at / 3];
    }
    sums
}

/// Takes each colour's mean off and tells the spread that is left.
fn centre(picture: &mut [f32]) -> f32 {
    let blocks = picture.len() / 3;
    let mut spread = 0.0;
    for colour in 0..3 {
        let values = || picture.iter().skip(colour).step_by(3);
        let mean = values().sum::<f32>() / blocks as f32;
        let variance = values().map(|v| (v - mean) * (v - mean)).sum::<f32>() / blocks as f32;
        spread += variance.sqrt() / 3.0;
        for value in picture.iter_mut().skip(colour).step_by(3) {
            *value -= mean;
        }
    }
    spread
}

fn difference(a: &[f32], b: &[f32]) -> f32 {
    a.iter().zip(b).map(|(x, y)| (x - y).abs()).sum::<f32>() / a.len() as f32
}

/// The stereo frames of one picture's time: at 120 beats a minute a kick, a bass that
/// changes its note, a chord that wanders from side to side and a hat off the beat.
fn sound(picture: u32, seed: u32, offset: f32) -> Vec<i16> {
    const BASS_HZ: [f32; 4] = [55.0, 55.0, 65.41, 49.0];
    const CHORD_HZ: [f32; 3] = [220.0, 261.63, 329.63];
    let frames = RATE / FPS;
    let first = (offset * RATE as f32) as u32 + picture * frames;
    // a cheap noise, the same for the same frame and seed
    let white = |n: u32| {
        let mut x = n.wrapping_add(seed.wrapping_mul(0x9E37_79B9));
        x = (x ^ (x >> 16)).wrapping_mul(0x7feb_352d);
        x = (x ^ (x >> 15)).wrapping_mul(0x846c_a68b);
        (x ^ (x >> 16)) as f32 / u32::MAX as f32 * 2.0 - 1.0
    };
    let sample = |v: f32| (v.clamp(-1.0, 1.0) * f32::from(i16::MAX)) as i16;

    (first..first + frames)
        .flat_map(|n| {
            let t = n as f32 / RATE as f32;
            let beat = t % 0.5;
            let sweep = 45.0 * beat + 3.0 * (1.0 - (-beat * 30.0).exp());
            let kick = 0.8 * (-beat * 18.0).exp() * (TAU * sweep).sin();
            let note = BASS_HZ[(t / 2.0) as usize % BASS_HZ.len()];
            let bass = 0.25 * (TAU * note * t).sin() * (0.4 + 0.6 * (beat * 6.0).min(1.0));
            let chord: f32 = CHORD_HZ.iter().map(|f| 0.07 * (TAU * f * t).sin()).sum();
            let off = (t + 0.25) % 0.5;
            let hat = 0.2 * (-off * 45.0).exp() * (white(n) - white(n.wrapping_sub(1)));
            let pan = (TAU * 0.25 * t).sin();
            [
                sample(kick + bass + chord * (1.0 - pan) + hat * 0.6),
                sample(kick + bass + chord * (1.0 + pan) + hat * 1.4),
            ]
        })
        .collect()
}
