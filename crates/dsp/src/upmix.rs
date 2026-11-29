//! Stereo to a surround [`Layout`].
//!
//! ```text
//!  L,R ─▶ source ─┬─▶ FL, FR, C ───────────────────────────────────▶ front channels
//!                 ├─▶ ambience AL, AR ─▶ all-pass ─▶ delay ─▶ gain ─▶ SL, SR (and BL, BR)
//!                 └─▶ delayed L+R ─▶ low-pass ─▶ gain ───────────────▶ LFE
//! ```
//!
//! The source is either a fixed matrix or the spectral splitter. Both delay the signal
//! by [`LATENCY`] frames, so switching the method does not shift the sound.

mod spectral;

use std::f32::consts::{FRAC_1_SQRT_2, SQRT_2};

use crate::biquad::{Biquad, Q_BUTTERWORTH, allpass, design};
use crate::db;
use crate::layout::Layout;
use crate::settings::{FilterKind, UpmixMethod, UpmixSettings};
use crate::util::{Delay, Glide, glide_frames};
use spectral::{Spectral, Split, Steer};

/// Frames of delay of an upmix.
pub const LATENCY: usize = spectral::FFT;

/// Share of the ambience that stays in the fronts when surrounds take the rest.
const FRONT_AMBIENT: f32 = 0.7;

/// The back pair sits later than the side pair, as a factor of the surround delay.
const BACK_DELAY_FACTOR: f32 = 1.5;

/// Longest surround delay the buffers hold.
const MAX_DELAY_SECONDS: f32 = 0.25;

/// All-pass corners per rear channel: different phase turns, so the channels decorrelate.
const ALLPASS_Q: f32 = 0.7;
const ALLPASS_HZ: [[f32; 3]; 4] = [
    [250.0, 900.0, 3000.0],
    [330.0, 1200.0, 4100.0],
    [200.0, 700.0, 2300.0],
    [400.0, 1500.0, 5200.0],
];

impl Layout {
    fn has_center(self) -> bool {
        matches!(self, Layout::Surround51 | Layout::Surround71)
    }

    fn has_surround(self) -> bool {
        matches!(self, Layout::Quad | Layout::Surround51 | Layout::Surround71)
    }

    fn has_back(self) -> bool {
        self == Layout::Surround71
    }

    fn has_lfe(self) -> bool {
        self != Layout::Quad && self != Layout::Stereo
    }
}

enum Source {
    Matrix { dl: Delay, dr: Delay, center: Glide },
    Spectral(Box<Spectral>),
}

impl Source {
    fn new(method: UpmixMethod, steer: Steer) -> Source {
        match method {
            UpmixMethod::Spectral => Source::Spectral(Box::new(Spectral::new(steer))),
            UpmixMethod::Matrix => {
                let mut dl = Delay::new(LATENCY);
                let mut dr = Delay::new(LATENCY);
                dl.set_len(LATENCY);
                dr.set_len(LATENCY);
                Source::Matrix {
                    dl,
                    dr,
                    center: Glide::new(steer.center),
                }
            }
        }
    }

    fn steer(&mut self, steer: Steer, frames: usize) {
        match self {
            Source::Spectral(s) => s.steer(steer),
            Source::Matrix { center, .. } => center.set(steer.center, frames),
        }
    }

    fn tick(&mut self, l: f32, r: f32) -> Split {
        match self {
            Source::Spectral(s) => s.tick(l, r),
            Source::Matrix { dl, dr, center } => {
                let (l, r) = (dl.push(l), dr.push(r));
                let part = center.next() * (l + r) / 2.0;
                let amb = (l - r) * FRAC_1_SQRT_2;
                Split {
                    fl: l - part,
                    fr: r - part,
                    c: part * SQRT_2,
                    al: amb,
                    ar: -amb,
                    dl: l,
                    dr: r,
                }
            }
        }
    }
}

/// The surround channels: ambience decorrelated by all-pass chains and delayed.
struct Rear {
    chains: [[Biquad<1>; 3]; 4],
    delays: [Delay; 4],
    gain: Glide,
}

impl Rear {
    fn new(rate: u32) -> Rear {
        let max = (MAX_DELAY_SECONDS * rate as f32) as usize;
        Rear {
            chains: std::array::from_fn(|i| {
                std::array::from_fn(|j| Biquad::with(allpass(rate, ALLPASS_HZ[i][j], ALLPASS_Q)))
            }),
            delays: std::array::from_fn(|_| Delay::new(max)),
            gain: Glide::new(0.0),
        }
    }

    fn set(&mut self, rate: u32, s: &UpmixSettings, layout: Layout, frames: usize) {
        let split = if layout.has_back() {
            FRAC_1_SQRT_2
        } else {
            1.0
        };
        self.gain.set(db(s.surround_db) * split, frames);
        let side = (s.surround_delay_ms / 1000.0 * rate as f32) as usize;
        let back = (side as f32 * BACK_DELAY_FACTOR) as usize;
        for (i, d) in self.delays.iter_mut().enumerate() {
            d.set_len(if i < 2 { side } else { back });
        }
    }

    /// Ambience in, `[sl, sr, bl, br]` out.
    fn tick(&mut self, al: f32, ar: f32, layout: Layout) -> [f32; 4] {
        let g = self.gain.next();
        let mut out = [0.0; 4];
        let count = if layout.has_back() { 4 } else { 2 };
        for i in 0..count {
            let mut x = if i % 2 == 0 { al } else { ar };
            for ap in &mut self.chains[i] {
                x = ap.tick([x])[0];
            }
            out[i] = self.delays[i].push(x) * g;
        }
        out
    }
}

pub struct Upmix {
    rate: u32,
    layout: Layout,
    method: UpmixMethod,
    source: Source,
    rear: Rear,
    lfe_filter: Biquad<1>,
    lfe_gain: Glide,
}

/// How the settings steer the source for `layout`.
fn steer_for(s: &UpmixSettings, layout: Layout) -> Steer {
    Steer {
        center: if layout.has_center() {
            s.center.clamp(0.0, 1.0)
        } else {
            0.0
        },
        front_ambient: if layout.has_surround() {
            FRONT_AMBIENT
        } else {
            1.0
        },
    }
}

impl Upmix {
    /// An upmix to `layout`; the layout in `settings` is ignored.
    pub fn new(rate: u32, layout: Layout, settings: &UpmixSettings) -> Upmix {
        let mut up = Upmix {
            rate,
            layout,
            method: settings.method,
            source: Source::new(settings.method, steer_for(settings, layout)),
            rear: Rear::new(rate),
            lfe_filter: Biquad::new(),
            lfe_gain: Glide::new(0.0),
        };
        up.apply(settings, 0);
        up
    }

    pub fn update(&mut self, settings: &UpmixSettings) {
        if settings.method != self.method {
            self.method = settings.method;
            self.source = Source::new(settings.method, steer_for(settings, self.layout));
        }
        self.apply(settings, glide_frames(self.rate));
    }

    fn apply(&mut self, s: &UpmixSettings, frames: usize) {
        self.source.steer(steer_for(s, self.layout), frames);
        self.rear.set(self.rate, s, self.layout, frames);
        let lp = design(FilterKind::LowPass, self.rate, s.lfe_hz, 0.0, Q_BUTTERWORTH);
        self.lfe_filter.set(lp, frames);
        self.lfe_gain.set(db(s.lfe_db), frames);
    }

    /// Takes interleaved stereo `input`, fills interleaved `output` of the layout's channels.
    pub fn process(&mut self, input: &[f32], output: &mut [f32]) {
        let channels = self.layout.channels();
        for (x, out) in input
            .as_chunks::<2>()
            .0
            .iter()
            .zip(output.chunks_exact_mut(channels))
        {
            let p = self.source.tick(x[0], x[1]);
            let rear = match self.layout.has_surround() {
                true => self.rear.tick(p.al, p.ar, self.layout),
                false => [0.0; 4],
            };
            let lfe = match self.layout.has_lfe() {
                true => self.lfe_filter.tick([(p.dl + p.dr) / 2.0])[0] * self.lfe_gain.next(),
                false => 0.0,
            };
            let [sl, sr, bl, br] = rear;
            let frame: &[f32] = match self.layout {
                Layout::Stereo => &[p.fl, p.fr],
                Layout::Stereo21 => &[p.fl, p.fr, lfe],
                Layout::Quad => &[p.fl, p.fr, sl, sr],
                Layout::Surround51 => &[p.fl, p.fr, p.c, lfe, sl, sr],
                Layout::Surround71 => &[p.fl, p.fr, p.c, lfe, bl, br, sl, sr],
            };
            out.copy_from_slice(frame);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::PI;

    const RATE: u32 = 48_000;
    const FRAMES: usize = 48_000;

    fn settings(method: UpmixMethod) -> UpmixSettings {
        UpmixSettings {
            method,
            center: 1.0,
            surround_delay_ms: 0.0,
            ..UpmixSettings::default()
        }
    }

    fn tone(n: usize, hz: f32) -> f32 {
        0.3 * (2.0 * PI * hz * n as f32 / RATE as f32).sin()
    }

    /// Per-channel energy of the second half of an upmix of `signal`.
    fn energies(
        layout: Layout,
        s: &UpmixSettings,
        signal: impl Fn(usize) -> (f32, f32),
    ) -> Vec<f32> {
        let mut up = Upmix::new(RATE, layout, s);
        let input: Vec<f32> = (0..FRAMES)
            .flat_map(|n| [signal(n).0, signal(n).1])
            .collect();
        let mut out = vec![0.0; FRAMES * layout.channels()];
        up.process(&input, &mut out);
        let half = out.len() / 2 / layout.channels() * layout.channels();
        (0..layout.channels())
            .map(|c| {
                out[half..]
                    .chunks_exact(layout.channels())
                    .map(|f| f[c] * f[c])
                    .sum()
            })
            .collect()
    }

    #[test]
    fn mono_lands_in_centre() {
        for method in [UpmixMethod::Spectral, UpmixMethod::Matrix] {
            let e = energies(Layout::Surround51, &settings(method), |n| {
                (tone(n, 440.0), tone(n, 440.0))
            });
            let input = e[2] / 2.0;
            // order L R C LFE SL SR
            assert!(
                e[0] < 0.03 * input && e[1] < 0.03 * input,
                "{method:?} {e:?}"
            );
            assert!(
                e[4] < 0.03 * input && e[5] < 0.03 * input,
                "{method:?} {e:?}"
            );
            assert!(e[2] < 2.1 * input, "{method:?} {e:?}");
        }
    }

    #[test]
    fn default_centre_still_dominates() {
        let s = UpmixSettings::default();
        let e = energies(Layout::Surround51, &s, |n| (tone(n, 440.0), tone(n, 440.0)));
        assert!(e[2] > 5.0 * e[0], "{e:?}");
    }

    #[test]
    fn hard_left_stays_left() {
        let e = energies(Layout::Surround51, &settings(UpmixMethod::Spectral), |n| {
            (tone(n, 440.0), 0.0)
        });
        assert!(e[0] > 20.0 * (e[1] + e[2] + e[4] + e[5]), "{e:?}");
    }

    #[test]
    fn noise_reaches_surrounds() {
        let mut seed = [0x1234_5678_u32, 0x9abc_def1];
        let mut noise = |i: usize| {
            seed[i] ^= seed[i] << 13;
            seed[i] ^= seed[i] >> 17;
            seed[i] ^= seed[i] << 5;
            0.5 * (seed[i] as f32 / u32::MAX as f32 - 0.5)
        };
        let pairs: Vec<(f32, f32)> = (0..FRAMES).map(|_| (noise(0), noise(1))).collect();
        let s = UpmixSettings {
            surround_db: 0.0,
            ..settings(UpmixMethod::Spectral)
        };
        let e = energies(Layout::Surround71, &s, |n| pairs[n]);
        // order L R C LFE BL BR SL SR
        let surround = e[4] + e[5] + e[6] + e[7];
        let front = e[0] + e[1];
        assert!(surround > 0.5 * front, "{e:?}");
        assert!(e[2] < 0.2 * front, "{e:?}");
    }

    #[test]
    fn lfe_carries_bass_only() {
        let bass = energies(Layout::Surround51, &UpmixSettings::default(), |n| {
            (tone(n, 50.0), tone(n, 50.0))
        });
        let treble = energies(Layout::Surround51, &UpmixSettings::default(), |n| {
            (tone(n, 5000.0), tone(n, 5000.0))
        });
        assert!(bass[3] > 100.0 * treble[3], "{} {}", bass[3], treble[3]);
    }

    #[test]
    fn layouts_fill_their_channels() {
        for layout in [Layout::Stereo21, Layout::Quad, Layout::Surround71] {
            let e = energies(layout, &settings(UpmixMethod::Matrix), |n| {
                (tone(n, 300.0), tone(n, 300.0) * 0.5)
            });
            assert_eq!(e.len(), layout.channels());
            assert!(e[0] + e[1] > 0.0);
        }
    }
}
