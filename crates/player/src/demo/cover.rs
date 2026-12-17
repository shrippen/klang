//! Abstract album covers from nothing but the album id, so the same id always looks the same
//! and different ids differ: a colour gradient with a few discs on it.
//!
//! ```text
//!  ┌───────────┐   gradient between two hues, tilted by the id
//!  │ ◯    ●    │   discs: place, size and hue also from the id
//!  │      ◯    │
//!  └───────────┘   written as a 24-bit BMP, which Qt reads without a plugin
//! ```

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use super::fnv;

const MIN_SIZE: u32 = 8;
const MAX_SIZE: u32 = 1024;
const DISCS: u64 = 3;
const HUES: u64 = 360;
const GRADIENT_HUE_SPAN: u64 = 120;
const GRADIENT_HUE_MIN: f32 = 60.0;
const GRADIENT_SATURATION: f32 = 0.55;
const GRADIENT_VALUE_LOW: f32 = 0.35;
const GRADIENT_VALUE_HIGH: f32 = 0.95;
const DISC_SATURATION: f32 = 0.6;
const DISC_VALUE: f32 = 0.9;
const DISC_RADIUS_MIN: f32 = 0.08;
const DISC_RADIUS_SPAN: f32 = 0.25;
/// Fraction of the disc's colour over the gradient.
const DISC_OPACITY: f32 = 0.75;
const HASH_RANGE: f32 = 1000.0;

const BMP_HEADER: u32 = 54;
const BMP_INFO: u32 = 40;
const BMP_BITS: u16 = 24;
const BMP_PIXELS_PER_METRE: u32 = 2835;
const ROW_ALIGN: usize = 4;

struct Disc {
    x: f32,
    y: f32,
    radius: f32,
    rgb: [f32; 3],
}

/// What an id looks like; every number comes from `fnv(id + salt)`.
struct Look {
    from: [f32; 3],
    to: [f32; 3],
    /// Direction of the gradient.
    angle: f32,
    discs: Vec<Disc>,
}

/// A fixed number in 0..1 for `id` and a salt naming what it decides.
fn unit(id: &str, salt: &str) -> f32 {
    (fnv(&format!("{id}/{salt}")) % HASH_RANGE as u64) as f32 / HASH_RANGE
}

fn look(id: &str) -> Look {
    let hue = fnv(&format!("{id}/hue")) % HUES;
    let span = fnv(&format!("{id}/span")) % GRADIENT_HUE_SPAN;
    let other = hue as f32 + GRADIENT_HUE_MIN + span as f32;
    let discs = (0..DISCS)
        .map(|n| {
            let disc_hue = (fnv(&format!("{id}/disc-hue{n}")) % HUES) as f32;
            Disc {
                x: unit(id, &format!("x{n}")),
                y: unit(id, &format!("y{n}")),
                radius: DISC_RADIUS_MIN + DISC_RADIUS_SPAN * unit(id, &format!("r{n}")),
                rgb: rgb(disc_hue, DISC_SATURATION, DISC_VALUE),
            }
        })
        .collect();

    Look {
        from: rgb(hue as f32, GRADIENT_SATURATION, GRADIENT_VALUE_LOW),
        to: rgb(other, GRADIENT_SATURATION, GRADIENT_VALUE_HIGH),
        angle: unit(id, "angle") * std::f32::consts::TAU,
        discs,
    }
}

/// Hue in degrees, saturation and value 0..1 to red, green, blue 0..1.
fn rgb(hue: f32, saturation: f32, value: f32) -> [f32; 3] {
    let sector = (hue.rem_euclid(360.0)) / 60.0;
    let chroma = value * saturation;
    let second = chroma * (1.0 - (sector % 2.0 - 1.0).abs());
    let base = value - chroma;
    let (r, g, b) = match sector as u32 {
        0 => (chroma, second, 0.0),
        1 => (second, chroma, 0.0),
        2 => (0.0, chroma, second),
        3 => (0.0, second, chroma),
        4 => (second, 0.0, chroma),
        _ => (chroma, 0.0, second),
    };

    [r + base, g + base, b + base]
}

fn mix(from: [f32; 3], to: [f32; 3], at: f32) -> [f32; 3] {
    [0, 1, 2].map(|i| from[i] + (to[i] - from[i]) * at)
}

/// The colour at `(x, y)`, both 0..1 from the top left.
fn pixel(look: &Look, x: f32, y: f32) -> [f32; 3] {
    // Position along the gradient direction, 0..1 across the square.
    let (sin, cos) = look.angle.sin_cos();
    let along = ((x - 0.5) * cos + (y - 0.5) * sin) * std::f32::consts::FRAC_1_SQRT_2 + 0.5;
    let mut color = mix(look.from, look.to, along.clamp(0.0, 1.0));

    for disc in &look.discs {
        if (x - disc.x).hypot(y - disc.y) <= disc.radius {
            color = mix(color, disc.rgb, DISC_OPACITY);
        }
    }

    color
}

/// A bottom-up 24-bit BMP of `look`, `size` pixels square.
fn bmp(look: &Look, size: u32) -> Vec<u8> {
    let side = size as usize;
    let row = (side * 3).div_ceil(ROW_ALIGN) * ROW_ALIGN;
    let data = (row * side) as u32;
    let mut out = Vec::with_capacity((BMP_HEADER + data) as usize);
    out.extend(b"BM");
    out.extend((BMP_HEADER + data).to_le_bytes());
    out.extend(0u32.to_le_bytes());
    out.extend(BMP_HEADER.to_le_bytes());
    out.extend(BMP_INFO.to_le_bytes());
    out.extend(size.to_le_bytes());
    out.extend(size.to_le_bytes());
    out.extend(1u16.to_le_bytes());
    out.extend(BMP_BITS.to_le_bytes());
    out.extend(0u32.to_le_bytes());
    out.extend(data.to_le_bytes());
    out.extend(BMP_PIXELS_PER_METRE.to_le_bytes());
    out.extend(BMP_PIXELS_PER_METRE.to_le_bytes());
    out.extend(0u32.to_le_bytes());
    out.extend(0u32.to_le_bytes());

    // Rows run bottom to top; pixels are blue, green, red.
    for line in (0..side).rev() {
        for column in 0..side {
            let x = (column as f32 + 0.5) / size as f32;
            let y = (line as f32 + 0.5) / size as f32;
            let [r, g, b] = pixel(look, x, y);
            out.extend([b, g, r].map(|c| (c * f32::from(u8::MAX)).round() as u8));
        }
        out.resize(out.len() + row - side * 3, 0);
    }

    out
}

/// Writes the cover of album `id` to `to`, through a part file like a download; each write
/// has its own, so two of the same cover at once do not take it from each other.
pub(super) fn write(id: &str, size: u32, to: &Path) -> Result<(), String> {
    let size = size.clamp(MIN_SIZE, MAX_SIZE);
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let mut name = to.as_os_str().to_owned();
    name.push(format!(".{}-{n}.part", std::process::id()));
    let part = PathBuf::from(name);

    std::fs::write(&part, bmp(&look(id), size))
        .map_err(|why| format!("{}: {why}", part.display()))?;
    std::fs::rename(&part, to).map_err(|why| format!("{}: {why}", to.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two demo libraries may draw the same cover at once (the tests of klang-ui do).
    #[test]
    fn two_writers_of_one_cover_do_not_disturb_each_other() {
        const ROUNDS: u32 = 200;
        let dir = std::env::temp_dir().join(format!("klang-draw-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let draw = || -> Vec<String> {
            let to = |n| dir.join(format!("a-{n}.cover"));
            (0..ROUNDS)
                .filter_map(|n| write("a", MIN_SIZE, &to(n)).err())
                .collect()
        };
        let failed = std::thread::scope(|scope| {
            let other = scope.spawn(draw);
            [draw(), other.join().unwrap()].concat()
        });
        let _ = std::fs::remove_dir_all(dir);
        assert!(failed.is_empty(), "{failed:?}");
    }
}
