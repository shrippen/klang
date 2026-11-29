//! Frequency-domain split of a stereo signal: direct, centre and ambience.
//!
//! sqrt-Hann STFT, 50 % overlap, overlap-add. Per bin the time-smoothed covariance of
//! L and R gives the principal direction (the direct source and its pan) and how much
//! of the energy lies along it (`rho`, 0 = uncorrelated noise, 1 = one panned source):
//!
//! ```text
//!  L,R ─▶ FFT ─▶ covariance ─▶ direct D = rho · projection on the principal axis
//!                                │
//!                                ├─▶ centre part of D (mid, only if D is centred)  ─▶ C
//!                                ├─▶ fronts = D − centre part + share of the rest  ─▶ FL, FR
//!                                └─▶ ambience A = (L,R) − D                         ─▶ AL, AR
//! ```
//!
//! A hard-panned source has one dominant axis, so it stays where it is: `rho` is 1 and
//! it is not centred. Latency is one FFT length.

use std::f32::consts::SQRT_2;
use std::sync::Arc;

use realfft::num_complex::Complex;
use realfft::{ComplexToReal, RealFftPlanner, RealToComplex};

/// FFT length in frames, and so the latency.
pub const FFT: usize = 2048;
const HOP: usize = FFT / 2;
const BINS: usize = FFT / 2 + 1;

/// Weight of the past in the covariance, per hop.
const TIME_SMOOTH: f32 = 0.75;

/// Bins either side averaged into the covariance.
const FREQ_SPAN: usize = 2;

/// Below this total power a bin counts as silent.
const POWER_FLOOR: f32 = 1e-20;

const OUTPUTS: usize = 5;

/// What leaves the splitter for one frame, `FFT` frames after it came in.
#[derive(Clone, Copy, Default)]
pub struct Split {
    pub fl: f32,
    pub fr: f32,
    pub c: f32,
    pub al: f32,
    pub ar: f32,
    /// The input, delayed to line up with the rest.
    pub dl: f32,
    pub dr: f32,
}

/// How the split is steered.
#[derive(Clone, Copy)]
pub struct Steer {
    /// Share of the centred direct part moved to C, 0 to 1.
    pub center: f32,
    /// Share of the ambience left in the fronts (the rest is for the surrounds).
    pub front_ambient: f32,
}

pub struct Spectral {
    forward: Arc<dyn RealToComplex<f32>>,
    inverse: Arc<dyn ComplexToReal<f32>>,
    window: Vec<f32>,
    input: [Vec<f32>; 2],
    acc: [Vec<f32>; OUTPUTS],
    pos: usize,
    steer: Steer,
    time: Vec<f32>,
    spec: [Vec<Complex<f32>>; 2],
    out: [Vec<Complex<f32>>; OUTPUTS],
    scratch: Vec<Complex<f32>>,
    pll: Vec<f32>,
    prr: Vec<f32>,
    plr: Vec<Complex<f32>>,
}

impl Spectral {
    pub fn new(steer: Steer) -> Spectral {
        let mut planner = RealFftPlanner::<f32>::new();
        let forward = planner.plan_fft_forward(FFT);
        let inverse = planner.plan_fft_inverse(FFT);
        let scratch_len = forward.get_scratch_len().max(inverse.get_scratch_len());
        let window = (0..FFT)
            .map(|i| (std::f32::consts::PI * i as f32 / FFT as f32).sin())
            .collect();
        let bins = || vec![Complex::new(0.0, 0.0); BINS];
        Spectral {
            forward,
            inverse,
            window,
            input: [vec![0.0; FFT], vec![0.0; FFT]],
            acc: std::array::from_fn(|_| vec![0.0; FFT]),
            pos: 0,
            steer,
            time: vec![0.0; FFT],
            spec: [bins(), bins()],
            out: std::array::from_fn(|_| bins()),
            scratch: vec![Complex::new(0.0, 0.0); scratch_len],
            pll: vec![0.0; BINS],
            prr: vec![0.0; BINS],
            plr: bins(),
        }
    }

    pub fn steer(&mut self, steer: Steer) {
        self.steer = steer;
    }

    /// Takes one frame, gives back the frame from `FFT` frames ago.
    pub fn tick(&mut self, l: f32, r: f32) -> Split {
        let slot = self.pos;
        let mut taken = [0.0; OUTPUTS];
        for (t, acc) in taken.iter_mut().zip(self.acc.iter_mut()) {
            *t = acc[slot];
            acc[slot] = 0.0;
        }
        let split = Split {
            fl: taken[0],
            fr: taken[1],
            c: taken[2],
            al: taken[3],
            ar: taken[4],
            dl: self.input[0][slot],
            dr: self.input[1][slot],
        };
        self.input[0][slot] = l;
        self.input[1][slot] = r;
        self.pos = (slot + 1) % FFT;
        if self.pos.is_multiple_of(HOP) {
            self.run_frame();
        }
        split
    }

    /// Transforms the last `FFT` frames, splits them and adds the result to the output.
    fn run_frame(&mut self) {
        for ch in 0..2 {
            for i in 0..FFT {
                self.time[i] = self.input[ch][(self.pos + i) % FFT] * self.window[i];
            }
            let done = self.forward.process_with_scratch(
                &mut self.time,
                &mut self.spec[ch],
                &mut self.scratch,
            );
            debug_assert!(done.is_ok());
        }
        self.update_covariance();
        for k in 0..BINS {
            let bins = self.split_bin(k);
            for (out, v) in self.out.iter_mut().zip(bins) {
                out[k] = v;
            }
        }
        for ch in 0..OUTPUTS {
            self.out[ch][0].im = 0.0;
            self.out[ch][BINS - 1].im = 0.0;
            let done = self.inverse.process_with_scratch(
                &mut self.out[ch],
                &mut self.time,
                &mut self.scratch,
            );
            debug_assert!(done.is_ok());
            for i in 0..FFT {
                self.acc[ch][(self.pos + i) % FFT] += self.time[i] * self.window[i] / FFT as f32;
            }
        }
    }

    fn update_covariance(&mut self) {
        let a = TIME_SMOOTH;
        for k in 0..BINS {
            let (l, r) = (self.spec[0][k], self.spec[1][k]);
            self.pll[k] = a * self.pll[k] + (1.0 - a) * l.norm_sqr();
            self.prr[k] = a * self.prr[k] + (1.0 - a) * r.norm_sqr();
            self.plr[k] = self.plr[k] * a + (l * r.conj()) * (1.0 - a);
        }
    }

    /// Covariance of bin `k`, averaged over its neighbours.
    fn covariance(&self, k: usize) -> (f32, f32, Complex<f32>) {
        let range = k.saturating_sub(FREQ_SPAN)..(k + FREQ_SPAN + 1).min(BINS);
        let mut plr = Complex::new(0.0, 0.0);
        let (mut pll, mut prr) = (0.0, 0.0);
        for j in range {
            pll += self.pll[j];
            prr += self.prr[j];
            plr += self.plr[j];
        }
        (pll, prr, plr)
    }

    /// FL, FR, C, AL, AR of bin `k`.
    fn split_bin(&self, k: usize) -> [Complex<f32>; OUTPUTS] {
        let (l, r) = (self.spec[0][k], self.spec[1][k]);
        let (pll, prr, plr) = self.covariance(k);
        let total = pll + prr;
        if total < POWER_FLOOR {
            return [l, r, Complex::new(0.0, 0.0), l, r];
        }
        let diff = pll - prr;
        let mag = plr.norm();
        let dom = (diff * diff + 4.0 * mag * mag).sqrt();
        let rho = dom / total;
        let cos2 = if dom > POWER_FLOOR { diff / dom } else { 0.0 };
        let (cos_t, sin_t) = (
            ((1.0 + cos2) / 2.0).sqrt(),
            ((1.0 - cos2) / 2.0).max(0.0).sqrt(),
        );
        let phase = if mag > POWER_FLOOR {
            plr / mag
        } else {
            Complex::new(1.0, 0.0)
        };

        // Projection onto the principal axis u = (cos_t * phase, sin_t), scaled by rho.
        let s = phase.conj() * cos_t * l + r * sin_t;
        let dl = s * phase * (cos_t * rho);
        let dr = s * (sin_t * rho);

        // How centred the direct part is: equal level in both, in phase.
        let centred = 2.0 * cos_t * sin_t * phase.re.max(0.0);
        let centre = (dl + dr) * (0.5 * centred * self.steer.center);
        let keep = self.steer.front_ambient;
        [
            dl - centre + (l - dl) * keep,
            dr - centre + (r - dr) * keep,
            centre * SQRT_2,
            l - dl,
            r - dr,
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const KEEP: Steer = Steer {
        center: 1.0,
        front_ambient: 0.7,
    };

    fn energy(v: &[f32]) -> f32 {
        v.iter().map(|x| x * x).sum()
    }

    /// Runs `frames` of a stereo signal; returns per-output sample vectors, warm-up cut.
    fn run(steer: Steer, frames: usize, signal: impl Fn(usize) -> (f32, f32)) -> [Vec<f32>; 5] {
        let mut s = Spectral::new(steer);
        let mut out: [Vec<f32>; 5] = Default::default();
        for n in 0..frames + FFT {
            let (l, r) = if n < frames { signal(n) } else { (0.0, 0.0) };
            let p = s.tick(l, r);
            if n < 2 * FFT {
                continue;
            }
            for (o, v) in out.iter_mut().zip([p.fl, p.fr, p.c, p.al, p.ar]) {
                o.push(v);
            }
        }
        out
    }

    fn tone(n: usize) -> f32 {
        let t = n as f32 / 48_000.0;
        0.3 * (2.0 * std::f32::consts::PI * 440.0 * t).sin()
            + 0.2 * (2.0 * std::f32::consts::PI * 1750.0 * t).sin()
    }

    #[test]
    fn mono_goes_to_centre() {
        let out = run(KEEP, 30_000, |n| (tone(n), tone(n)));
        let input = energy(
            &(2 * FFT..out[0].len() + 2 * FFT)
                .map(tone)
                .collect::<Vec<_>>(),
        );
        assert!(
            energy(&out[0]) < 0.02 * input,
            "{} {}",
            energy(&out[0]),
            input
        );
        assert!(energy(&out[3]) < 0.02 * input);
        // C carries both channels' energy, and never more.
        let c = energy(&out[2]);
        assert!(c > 1.8 * input && c < 2.1 * input, "{c} {input}");
    }

    #[test]
    fn hard_left_stays_left() {
        let out = run(KEEP, 30_000, |n| (tone(n), 0.0));
        let input = energy(
            &(2 * FFT..out[0].len() + 2 * FFT)
                .map(tone)
                .collect::<Vec<_>>(),
        );
        assert!(energy(&out[0]) > 0.95 * input);
        assert!(energy(&out[2]) < 0.01 * input);
        assert!(energy(&out[3]) < 0.02 * input);
        assert!(energy(&out[1]) < 0.01 * input);
    }

    #[test]
    fn noise_goes_to_ambience() {
        let mut seed = [0x1234_5678_u32, 0x9abc_def1];
        let mut noise = |i: usize| {
            seed[i] ^= seed[i] << 13;
            seed[i] ^= seed[i] >> 17;
            seed[i] ^= seed[i] << 5;
            seed[i] as f32 / u32::MAX as f32 - 0.5
        };
        let pairs: Vec<(f32, f32)> = (0..60_000).map(|_| (noise(0), noise(1))).collect();
        let out = run(KEEP, 60_000, |n| pairs[n]);
        let front = energy(&out[0]) + energy(&out[1]);
        let ambient = energy(&out[3]) + energy(&out[4]);
        let centre = energy(&out[2]);
        assert!(ambient > 0.7 * front, "{ambient} {front}");
        assert!(centre < 0.15 * front, "{centre} {front}");
    }
}
