//! Small maths of the planner: easing, smoothing, splines through samples, chance.

use std::ops::{Add, Mul, Sub};

use super::STEP;

/// 0 below 0, 1 above 1, level at both ends.
pub fn smooth_step(x: f64) -> f64 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

pub fn mix(a: f64, b: f64, share: f64) -> f64 {
    a + (b - a) * share
}

/// `list` blurred with a Gaussian of `sigma` seconds; the ends count on.
pub fn blur(list: &[f64], sigma: f64, step: f64) -> Vec<f64> {
    let reach = (3.0 * sigma / step).ceil() as isize;
    let weights: Vec<f64> = (-reach..=reach)
        .map(|i| (-0.5 * (i as f64 * step / sigma).powi(2)).exp())
        .collect();
    let all: f64 = weights.iter().sum();
    let last = list.len() as isize - 1;
    (0..list.len() as isize)
        .map(|i| {
            let parts = weights.iter().zip(-reach..);
            let sum: f64 = parts
                .map(|(w, j)| w * list[(i + j).clamp(0, last) as usize])
                .sum();
            sum / all
        })
        .collect()
}

/// `list` (one value a `STEP`) changing by at most `most` a second, rising and falling.
pub fn slew(list: &mut [f64], most: f64) {
    let most = most * STEP;
    for i in 1..list.len() {
        list[i] = list[i].clamp(list[i - 1] - most, list[i - 1] + most);
    }
    for i in (1..list.len()).rev() {
        list[i - 1] = list[i - 1].clamp(list[i] - most, list[i] + most);
    }
}

/// The value at `x` samples, on a spline through them (Catmull-Rom): no kinks.
pub fn sample<T>(list: &[T], x: f64) -> T
where
    T: Copy + Add<Output = T> + Sub<Output = T> + Mul<f64, Output = T>,
{
    let last = list.len() - 1;
    let i = (x.floor().max(0.0) as usize).min(last.saturating_sub(1));
    let u = (x - i as f64).clamp(0.0, 1.0);
    let (b, c) = (list[i], list[(i + 1).min(last)]);
    // Beyond an end the line goes on as it came.
    let a = if i == 0 { b + (b - c) } else { list[i - 1] };
    let d = if i + 2 > last {
        c + (c - b)
    } else {
        list[i + 2]
    };
    let slope = (c - a) * 0.5;
    let next = (d - b) * 0.5;
    let square = (c - b) * 3.0 - slope * 2.0 - next;
    let cube = (b - c) * 2.0 + slope + next;
    b + (slope + (square + cube * u) * u) * u
}

/// Chance from a seed (SplitMix64).
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Self(seed)
    }

    /// 0..1.
    pub fn unit(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        ((z ^ (z >> 31)) >> 11) as f64 / (1u64 << 53) as f64
    }

    pub fn between(&mut self, from: f64, to: f64) -> f64 {
        mix(from, to, self.unit())
    }

    /// 0..n.
    pub fn below(&mut self, n: usize) -> usize {
        ((self.unit() * n as f64) as usize).min(n - 1)
    }
}
