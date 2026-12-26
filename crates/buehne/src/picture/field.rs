//! A distance field from coverage: how far each pixel is from the letters' edge. Read with
//! linear filtering, its zero is a sharp edge at any magnification.

use super::{Level, scale};

/// Pixels of distance the field holds to each side of an edge; as in `kernel.wgsl`.
const SPREAD: f32 = 16.0;
/// Coverage from which a pixel counts as inside.
const HALF: u8 = 128;
const FAR: f32 = 1e12;

/// Squared distance to the nearest zero along a line of squared heights `f`, after
/// Felzenszwalb and Huttenlocher: the lower envelope of the parabolas on each place.
fn along(f: &[f32], out: &mut [f32], hull: &mut [usize], from: &mut [f32]) {
    let cross = |a: usize, b: usize| {
        let (x, y) = (a as f32, b as f32);
        ((f[a] + x * x) - (f[b] + y * y)) / (2.0 * (x - y))
    };
    let mut last = 0;
    hull[0] = 0;
    from[0] = -FAR;
    for q in 1..f.len() {
        let mut s = cross(q, hull[last]);
        while s <= from[last] {
            last -= 1;
            s = cross(q, hull[last]);
        }
        last += 1;
        hull[last] = q;
        from[last] = s;
    }

    let mut k = 0;
    for (q, out) in out.iter_mut().enumerate() {
        while k < last && from[k + 1] < q as f32 {
            k += 1;
        }
        let d = q as f32 - hull[k] as f32;
        *out = d * d + f[hull[k]];
    }
}

/// Distance of every pixel to the nearest of the marked ones.
fn distances(marked: impl Fn(usize) -> bool, size: [usize; 2]) -> Vec<f32> {
    let [w, h] = size;
    let mut grid: Vec<f32> = (0..w * h)
        .map(|i| if marked(i) { 0.0 } else { FAR })
        .collect();
    let longest = w.max(h);
    let (mut line, mut out) = (vec![0.0; longest], vec![0.0; longest]);
    let (mut hull, mut from) = (vec![0; longest], vec![0.0; longest]);
    for x in 0..w {
        for y in 0..h {
            line[y] = grid[y * w + x];
        }
        along(&line[..h], &mut out[..h], &mut hull, &mut from);
        for y in 0..h {
            grid[y * w + x] = out[y];
        }
    }
    for row in grid.chunks_exact_mut(w) {
        line[..w].copy_from_slice(row);
        along(&line[..w], row, &mut hull, &mut from);
    }
    grid.iter().map(|d| d.sqrt()).collect()
}

/// Pixels to the edge, inside above 0. A half covered pixel says itself where the edge runs.
fn signed(cover: &[u8], size: [usize; 2]) -> Vec<f32> {
    let to_inside = distances(|i| cover[i] >= HALF, size);
    let to_outside = distances(|i| cover[i] < HALF, size);
    (0..cover.len())
        .map(|i| match cover[i] {
            0 => 0.5 - to_inside[i],
            u8::MAX => to_outside[i] - 0.5,
            part => f32::from(part) / 255.0 - 0.5,
        })
        .collect()
}

/// A layer of `room` with the `size` pixels of `cover` at its upper left: two bytes a pixel,
/// coverage and distance, at all sizes down to one pixel.
pub fn levels(cover: &[u8], size: [u32; 2], room: [u32; 2]) -> Vec<Level> {
    let [w, _] = size.map(|n| n as usize);
    let [rw, rh] = room.map(|n| n as usize);
    let mut laid = vec![0; rw * rh];
    for (to, from) in laid.chunks_exact_mut(rw).zip(cover.chunks_exact(w)) {
        to[..w].copy_from_slice(from);
    }

    let mut bytes: Vec<u8> = laid
        .iter()
        .zip(signed(&laid, [rw, rh]))
        .flat_map(|(&c, d)| {
            let held = (d / SPREAD).clamp(-1.0, 1.0) * 0.5 + 0.5;
            [c, (held * 255.0).round() as u8]
        })
        .collect();
    let mut size = room;
    let mut levels = vec![Level {
        size,
        bytes: bytes.clone(),
    }];
    while size != [1, 1] {
        (bytes, size) = scale::halved::<2, u8>(&bytes, size);
        levels.push(Level {
            size,
            bytes: bytes.clone(),
        });
    }
    levels
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_field_counts_pixels_from_the_edge() {
        // Covered from x = 4 on.
        let cover: Vec<u8> = (0..12 * 3)
            .map(|i| if i % 12 >= 4 { 255 } else { 0 })
            .collect();
        let d = signed(&cover, [12, 3]);
        assert_eq!(d[12..19], [-3.5, -2.5, -1.5, -0.5, 0.5, 1.5, 2.5]);
    }
}
