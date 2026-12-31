//! Biquad filters (RBJ cookbook), transposed direct form II.
//!
//! Coefficients glide linearly to a new target, so a changed filter does not click.

use std::f32::consts::PI;

use crate::settings::FilterKind;

/// `[b0, b1, b2, a1, a2]`, already divided by a0.
pub type Coeffs = [f32; 5];

/// Passes the signal through unchanged.
pub const IDENTITY: Coeffs = [1.0, 0.0, 0.0, 0.0, 0.0];

/// Gains closer to 0 dB than this make a peak or shelf an identity.
const FLAT_DB: f32 = 1e-4;

/// Corner frequencies stay within this fraction of the sample rate.
const MAX_HZ_RATIO: f32 = 0.49;

/// Butterworth Q, the usual for pass filters and shelves.
pub const Q_BUTTERWORTH: f32 = std::f32::consts::FRAC_1_SQRT_2;

fn normalised(b: [f32; 3], a: [f32; 3]) -> Coeffs {
    [
        b[0] / a[0],
        b[1] / a[0],
        b[2] / a[0],
        a[1] / a[0],
        a[2] / a[0],
    ]
}

/// Coefficients of `kind` at `hz`; `gain_db` counts for peak and shelves only.
pub fn design(kind: FilterKind, rate: u32, hz: f32, gain_db: f32, q: f32) -> Coeffs {
    let gainful = matches!(
        kind,
        FilterKind::Peak | FilterKind::LowShelf | FilterKind::HighShelf
    );
    if gainful && gain_db.abs() < FLAT_DB {
        return IDENTITY;
    }
    let rate = rate as f32;
    let w0 = 2.0 * PI * hz.clamp(1.0, rate * MAX_HZ_RATIO) / rate;
    let (sw, cw) = w0.sin_cos();
    let alpha = sw / (2.0 * q.max(0.05));
    let a = 10f32.powf(gain_db / 40.0);
    let sa = 2.0 * a.sqrt() * alpha;
    let poles = [1.0 + alpha, -2.0 * cw, 1.0 - alpha];
    match kind {
        FilterKind::Peak => normalised(
            [1.0 + alpha * a, -2.0 * cw, 1.0 - alpha * a],
            [1.0 + alpha / a, -2.0 * cw, 1.0 - alpha / a],
        ),
        FilterKind::LowShelf => normalised(
            [
                a * ((a + 1.0) - (a - 1.0) * cw + sa),
                2.0 * a * ((a - 1.0) - (a + 1.0) * cw),
                a * ((a + 1.0) - (a - 1.0) * cw - sa),
            ],
            [
                (a + 1.0) + (a - 1.0) * cw + sa,
                -2.0 * ((a - 1.0) + (a + 1.0) * cw),
                (a + 1.0) + (a - 1.0) * cw - sa,
            ],
        ),
        FilterKind::HighShelf => normalised(
            [
                a * ((a + 1.0) + (a - 1.0) * cw + sa),
                -2.0 * a * ((a - 1.0) + (a + 1.0) * cw),
                a * ((a + 1.0) + (a - 1.0) * cw - sa),
            ],
            [
                (a + 1.0) - (a - 1.0) * cw + sa,
                2.0 * ((a - 1.0) - (a + 1.0) * cw),
                (a + 1.0) - (a - 1.0) * cw - sa,
            ],
        ),
        FilterKind::LowPass => {
            let b = (1.0 - cw) / 2.0;
            normalised([b, 1.0 - cw, b], poles)
        }
        FilterKind::HighPass => {
            let b = (1.0 + cw) / 2.0;
            normalised([b, -(1.0 + cw), b], poles)
        }
        FilterKind::Notch => normalised([1.0, -2.0 * cw, 1.0], poles),
    }
}

/// An all-pass: flat magnitude, phase turning around `hz`. For decorrelation.
pub fn allpass(rate: u32, hz: f32, q: f32) -> Coeffs {
    let w0 = 2.0 * PI * hz.clamp(1.0, rate as f32 * MAX_HZ_RATIO) / rate as f32;
    let (sw, cw) = w0.sin_cos();
    let alpha = sw / (2.0 * q.max(0.05));
    normalised(
        [1.0 - alpha, -2.0 * cw, 1.0 + alpha],
        [1.0 + alpha, -2.0 * cw, 1.0 - alpha],
    )
}

/// A biquad over `N` interleaved channels sharing one set of coefficients.
pub struct Biquad<const N: usize> {
    cur: Coeffs,
    target: Coeffs,
    step: Coeffs,
    left: usize,
    z: [[f32; 2]; N],
}

impl<const N: usize> Default for Biquad<N> {
    fn default() -> Self {
        Biquad::new()
    }
}

impl<const N: usize> Biquad<N> {
    /// Starts as an identity.
    pub fn new() -> Biquad<N> {
        Biquad {
            cur: IDENTITY,
            target: IDENTITY,
            step: [0.0; 5],
            left: 0,
            z: [[0.0; 2]; N],
        }
    }

    /// Starts at `coeffs` without a glide.
    pub fn with(coeffs: Coeffs) -> Biquad<N> {
        let mut b = Biquad::new();
        b.cur = coeffs;
        b.target = coeffs;
        b
    }

    /// Glides to `target` over `frames` frames.
    pub fn set(&mut self, target: Coeffs, frames: usize) {
        if target == self.target {
            return;
        }
        self.target = target;
        if frames == 0 {
            self.cur = target;
            self.left = 0;
            return;
        }
        for i in 0..5 {
            self.step[i] = (target[i] - self.cur[i]) / frames as f32;
        }
        self.left = frames;
    }

    /// Identity, settled, nothing ringing: processing would change nothing.
    pub fn idle(&self) -> bool {
        self.left == 0 && self.cur == IDENTITY && self.z.iter().all(|z| *z == [0.0; 2])
    }

    /// Forgets what rings.
    pub(crate) fn reset(&mut self) {
        self.z = [[0.0; 2]; N];
    }

    /// Zeroes a state that has all but died away: left to itself it turns denormal and slow.
    pub(crate) fn flush(&mut self) {
        const TINY: f32 = 1e-12; // -240 dB
        for z in &mut self.z {
            // Both at once: one alone can keep the other going.
            if z.iter().all(|z| z.abs() < TINY) {
                *z = [0.0; 2];
            }
        }
    }

    /// One frame through the filter.
    pub fn tick(&mut self, x: [f32; N]) -> [f32; N] {
        if self.left > 0 {
            self.left -= 1;
            match self.left {
                0 => self.cur = self.target,
                _ => {
                    for i in 0..5 {
                        self.cur[i] += self.step[i];
                    }
                }
            }
        }
        let [b0, b1, b2, a1, a2] = self.cur;
        let mut y = [0.0; N];
        for c in 0..N {
            y[c] = b0 * x[c] + self.z[c][0];
            self.z[c][0] = b1 * x[c] - a1 * y[c] + self.z[c][1];
            self.z[c][1] = b2 * x[c] - a2 * y[c];
        }
        y
    }

    /// Filters interleaved frames in place.
    pub fn run(&mut self, buf: &mut [f32]) {
        if self.idle() {
            return;
        }
        for frame in buf.as_chunks_mut::<N>().0 {
            *frame = self.tick(*frame);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: u32 = 48_000;

    /// RMS gain of a filter on a sine at `hz`, after settling.
    fn gain_at(c: Coeffs, hz: f32) -> f32 {
        let mut f = Biquad::<1>::with(c);
        let (mut ein, mut eout) = (0.0, 0.0);
        for n in 0..RATE as usize {
            let x = (2.0 * PI * hz * n as f32 / RATE as f32).sin();
            let y = f.tick([x])[0];
            if n >= RATE as usize / 2 {
                ein += x * x;
                eout += y * y;
            }
        }
        (eout / ein).sqrt()
    }

    #[test]
    fn peak_gains_at_center() {
        let g = gain_at(design(FilterKind::Peak, RATE, 1000.0, 6.0, 1.0), 1000.0);
        assert!((crate::to_db(g) - 6.0).abs() < 0.05);
    }

    #[test]
    fn shelves_gain_at_their_side() {
        let low = design(FilterKind::LowShelf, RATE, 200.0, 6.0, Q_BUTTERWORTH);
        assert!((crate::to_db(gain_at(low, 20.0)) - 6.0).abs() < 0.2);
        assert!(crate::to_db(gain_at(low, 8000.0)).abs() < 0.2);
        let high = design(FilterKind::HighShelf, RATE, 4000.0, -6.0, Q_BUTTERWORTH);
        assert!((crate::to_db(gain_at(high, 15000.0)) + 6.0).abs() < 0.3);
    }

    #[test]
    fn pass_and_notch_cut() {
        let lp = design(FilterKind::LowPass, RATE, 1000.0, 0.0, Q_BUTTERWORTH);
        assert!(gain_at(lp, 8000.0) < 0.02);
        let hp = design(FilterKind::HighPass, RATE, 1000.0, 0.0, Q_BUTTERWORTH);
        assert!(gain_at(hp, 50.0) < 0.01);
        let notch = design(FilterKind::Notch, RATE, 1000.0, 0.0, 4.0);
        assert!(gain_at(notch, 1000.0) < 0.01);
    }

    #[test]
    fn allpass_keeps_magnitude() {
        let g = gain_at(allpass(RATE, 1000.0, 0.7), 700.0);
        assert!((g - 1.0).abs() < 0.01);
    }

    #[test]
    fn flat_band_is_identity() {
        let c = design(FilterKind::Peak, RATE, 1000.0, 0.0, 1.0);
        assert_eq!(c, IDENTITY);
    }

    #[test]
    fn glide_is_continuous() {
        let mut f = Biquad::<1>::new();
        let mut last = 0.0;
        let mut worst: f32 = 0.0;
        for n in 0..4000 {
            if n == 1000 {
                f.set(design(FilterKind::Peak, RATE, 1000.0, 12.0, 1.0), 960);
            }
            let x = (2.0 * PI * 1000.0 * n as f32 / RATE as f32).sin();
            let y = f.tick([x])[0];
            worst = worst.max((y - last).abs());
            last = y;
        }
        // A 12 dB boost of unit sine peaks near 4; a click would jump past a sine's own slope.
        assert!(worst < 1.2, "{worst}");
    }
}
