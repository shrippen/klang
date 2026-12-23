//! Resizing in linear light, so a smaller picture is as bright as the larger one.

use std::sync::LazyLock;

use super::Level;

/// Linear light of an sRGB byte, in 65535ths.
static DECODE: LazyLock<[u16; 256]> = LazyLock::new(|| {
    std::array::from_fn(|v| {
        let v = v as f32 / 255.0;
        let light = if v <= 0.040_45 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        };
        (light * 65535.0).round() as u16
    })
});

/// And back.
static ENCODE: LazyLock<Vec<u8>> = LazyLock::new(|| {
    (0..=u16::MAX)
        .map(|light| {
            let v = f32::from(light) / 65535.0;
            let out = if v <= 0.003_130_8 {
                v * 12.92
            } else {
                1.055 * v.powf(1.0 / 2.4) - 0.055
            };
            (out * 255.0).round() as u8
        })
        .collect()
});

/// A picture as light: three numbers a pixel.
pub struct Light {
    pub size: [u32; 2],
    values: Vec<u16>,
}

/// What of the source lies under each pixel of a row `to` long: from where, how much each.
fn spans(from: u32, to: u32) -> Vec<(usize, Vec<f32>)> {
    let step = from as f32 / to as f32;
    (0..to)
        .map(|i| {
            let (a, b) = (i as f32 * step, (i + 1) as f32 * step);
            let first = (a as usize).min(from as usize - 1);
            let end = (b.ceil() as usize).clamp(first + 1, from as usize);
            let weights = (first..end)
                .map(|at| ((b.min(at as f32 + 1.0) - a.max(at as f32)) / step).max(0.0))
                .collect();
            (first, weights)
        })
        .collect()
}

/// Every pixel of the new size is the mean of what lies under it. `C` numbers a pixel.
fn resample<const C: usize>(values: &[f32], from: [u32; 2], to: [u32; 2]) -> Vec<f32> {
    let [w, h] = from.map(|n| n as usize);
    let [nw, nh] = to.map(|n| n as usize);
    let across = spans(from[0], to[0]);
    let mut wide = vec![0.0; nw * h * C];
    for y in 0..h {
        for (x, (first, weights)) in across.iter().enumerate() {
            for (i, weight) in weights.iter().enumerate() {
                let at = (y * w + first + i) * C;
                for c in 0..C {
                    wide[(y * nw + x) * C + c] += values[at + c] * weight;
                }
            }
        }
    }

    let mut out = vec![0.0; nw * nh * C];
    for (y, (first, weights)) in spans(from[1], to[1]).iter().enumerate() {
        let row = &mut out[y * nw * C..][..nw * C];
        for (i, weight) in weights.iter().enumerate() {
            let above = &wide[(first + i) * nw * C..][..nw * C];
            for (to, value) in row.iter_mut().zip(above) {
                *to += value * weight;
            }
        }
    }
    out
}

/// Coverage (already linear) at a smaller size.
pub fn shrunk(coverage: &[u8], from: [u32; 2], to: [u32; 2]) -> Vec<u8> {
    if from == to {
        return coverage.to_vec();
    }
    let values: Vec<f32> = coverage.iter().map(|&v| f32::from(v)).collect();
    let out = resample::<1>(&values, from, to);
    out.iter().map(|v| v.round() as u8).collect()
}

/// The mean of every two by two numbers of `C` a pixel; an odd last row or column counts twice.
pub fn halved<const C: usize, T>(values: &[T], size: [u32; 2]) -> (Vec<T>, [u32; 2])
where
    T: Copy + Into<u32> + TryFrom<u32> + Default,
{
    let small = size.map(|n| (n / 2).max(1));
    let [w, h] = size.map(|n| n as usize);
    let mut out = Vec::with_capacity((small[0] * small[1]) as usize * C);
    for y in 0..small[1] as usize {
        let rows = [(2 * y).min(h - 1), (2 * y + 1).min(h - 1)];
        for x in 0..small[0] as usize {
            let columns = [(2 * x).min(w - 1), (2 * x + 1).min(w - 1)];
            for c in 0..C {
                let at = |i: usize, j: usize| values[(rows[j] * w + columns[i]) * C + c].into();
                let sum: u32 = at(0, 0) + at(1, 0) + at(0, 1) + at(1, 1);
                out.push(T::try_from((sum + 2) / 4).unwrap_or_default());
            }
        }
    }
    (out, small)
}

impl Light {
    pub fn new(size: [u32; 2], rgba: &[u8]) -> Self {
        let values = rgba
            .as_chunks::<4>()
            .0
            .iter()
            .flat_map(|p| [0, 1, 2].map(|c| DECODE[usize::from(p[c])]))
            .collect();
        Self { size, values }
    }

    pub fn resized(&self, to: [u32; 2]) -> Self {
        let values = if self.size == to {
            self.values.clone()
        } else {
            let values: Vec<f32> = self.values.iter().map(|&v| f32::from(v)).collect();
            let out = resample::<3>(&values, self.size, to);
            out.iter().map(|v| v.round() as u16).collect()
        };
        Self { size: to, values }
    }

    /// Larger, to the right and downwards: the last column and row go on.
    pub fn drawn_out(&self, to: [u32; 2]) -> Self {
        let [w, h] = self.size.map(|n| n as usize);
        let mut values = Vec::with_capacity((to[0] * to[1] * 3) as usize);
        for y in 0..to[1] as usize {
            let row = &self.values[y.min(h - 1) * w * 3..][..w * 3];
            values.extend_from_slice(row);
            for _ in w..to[0] as usize {
                values.extend_from_slice(&row[(w - 1) * 3..]);
            }
        }
        Self { size: to, values }
    }

    /// Opaque RGBA in sRGB at this size and `count - 1` halvings of it.
    pub fn levels(&self, count: u32) -> Vec<Level> {
        let rgba = |values: &[u16], size| {
            let bytes = values
                .as_chunks::<3>()
                .0
                .iter()
                .flat_map(|p| {
                    let [r, g, b] = p.map(|v| ENCODE[usize::from(v)]);
                    [r, g, b, u8::MAX]
                })
                .collect();
            Level { size, bytes }
        };
        let mut levels = vec![rgba(&self.values, self.size)];
        let (mut values, mut size) = (self.values.clone(), self.size);
        for _ in 1..count {
            (values, size) = halved::<3, u16>(&values, size);
            levels.push(rgba(&values, size));
        }
        levels
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn smaller_is_as_bright() {
        // Black and white, half each: half the light, 188 in sRGB (not 128).
        let rgba: Vec<u8> = (0..64 * 64)
            .flat_map(|i| [if (i + i / 64) % 2 == 0 { 255 } else { 0 }; 4])
            .collect();
        let light = Light::new([64, 64], &rgba);
        for level in light.levels(7).iter().skip(1) {
            assert!(level.bytes[0].abs_diff(188) <= 1, "{:?}", level.size);
        }
        let odd = light.resized([21, 13]).levels(1);
        let mean: f32 = odd[0]
            .bytes
            .iter()
            .step_by(4)
            .map(|&v| f32::from(DECODE[usize::from(v)]) / 65535.0)
            .sum::<f32>()
            / (21.0 * 13.0);
        assert!((mean - 0.5).abs() < 0.01, "{mean}");
    }

    #[test]
    fn every_byte_comes_back() {
        assert!((0..=255).all(|v| ENCODE[usize::from(DECODE[v])] == v as u8));
    }
}
