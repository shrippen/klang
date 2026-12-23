//! The layers of a scene and the two continuous generators: coloured noise and drones.

use std::f32::consts::{FRAC_PI_2, TAU};

use super::events::{self, Events};
use super::{FRAMES, RATE, Ring, SECONDS};
use crate::biquad::{self, Biquad, Q_BUTTERWORTH};
use crate::settings::FilterKind;

/// Seeded xorshift, so a mode always sounds the same.
pub(super) struct Rng(u64);

impl Rng {
    /// Seeded from the mode's name and the layer's place in its recipe (FNV-1a).
    pub fn new(mode: &str, layer: usize) -> Rng {
        const OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
        const PRIME: u64 = 0x100_0000_01b3;
        let seed = mode
            .bytes()
            .chain([layer as u8])
            .fold(OFFSET, |h, b| (h ^ b as u64).wrapping_mul(PRIME));
        Rng(seed.max(1))
    }

    /// 0..1
    pub fn unit(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 40) as f32 / (1u64 << 24) as f32
    }

    /// -1..1
    pub fn signed(&mut self) -> f32 {
        self.unit() * 2.0 - 1.0
    }

    pub fn between(&mut self, (lo, hi): (f32, f32)) -> f32 {
        lo + (hi - lo) * self.unit()
    }
}

#[derive(Clone, Copy)]
pub(super) enum Color {
    White,
    Pink,
    Brown,
}

#[derive(Clone, Copy)]
pub(super) struct Noise {
    pub color: Color,
    pub filter: FilterKind,
    pub hz: f32,
    pub q: f32,
    /// How many octaves the filter moves up and down.
    pub octaves: f32,
}

#[derive(Clone, Copy)]
pub(super) struct Drone {
    pub hz: f32,
    /// Partials as multiples of `hz`, each quieter than the one before.
    pub ratios: &'static [f32],
    /// Beats per loop between a partial and its twin.
    pub beats: u32,
}

#[derive(Clone, Copy)]
pub(super) enum Kind {
    Noise(Noise),
    Drone(Drone),
    Events(Events),
}

#[derive(Clone, Copy)]
pub(super) struct Layer {
    pub kind: Kind,
    /// RMS of noise and drones, peak of an event.
    pub level: f32,
    /// Share that goes into the reverb.
    pub send: f32,
    /// Swells per loop, and how deep: 1 falls to silence in between.
    pub cycles: u32,
    pub depth: f32,
}

impl Layer {
    pub const fn new(kind: Kind, level: f32) -> Layer {
        Layer {
            kind,
            level,
            send: 0.0,
            cycles: 1,
            depth: 0.0,
        }
    }

    pub const fn send(mut self, send: f32) -> Layer {
        self.send = send;
        self
    }

    pub const fn swell(mut self, cycles: u32, depth: f32) -> Layer {
        self.cycles = cycles;
        self.depth = depth;
        self
    }

    /// Moves a noise layer's filter, once per swell cycle.
    pub const fn sweep(mut self, octaves: f32) -> Layer {
        if let Kind::Noise(mut n) = self.kind {
            n.octaves = octaves;
            self.kind = Kind::Noise(n);
        }
        self
    }

    pub fn render(&self, rng: &mut Rng) -> Ring {
        let mut out = match self.kind {
            Kind::Noise(n) => noise(n, self.cycles, self.level, rng),
            Kind::Drone(d) => drone(d, self.level, rng),
            Kind::Events(e) => events::render(e, self.level, rng),
        };
        self.apply_swell(&mut out, rng);
        out
    }

    fn apply_swell(&self, out: &mut Ring, rng: &mut Rng) {
        if self.depth == 0.0 {
            return;
        }
        let phase = rng.unit();
        for (n, frame) in out.iter_mut().enumerate() {
            let up = 0.5 + 0.5 * lfo(n, self.cycles, phase);
            let gain = 1.0 - self.depth + self.depth * up * up;
            frame[0] *= gain;
            frame[1] *= gain;
        }
    }
}

/// A sine with whole cycles per loop.
fn lfo(frame: usize, cycles: u32, phase: f32) -> f32 {
    let turn = (frame % FRAMES) as f64 * cycles as f64 / FRAMES as f64;
    (TAU * (turn as f32 + phase)).sin()
}

/// One sample of coloured noise per call.
#[derive(Default)]
pub(super) struct Source {
    pink: [f32; 3],
    brown: f32,
}

impl Source {
    pub fn next(&mut self, color: Color, rng: &mut Rng) -> f32 {
        let white = rng.signed();
        match color {
            Color::White => white,
            Color::Pink => {
                // Paul Kellet's economy filter.
                let p = &mut self.pink;
                p[0] = 0.99765 * p[0] + white * 0.099046;
                p[1] = 0.963 * p[1] + white * 0.296_516;
                p[2] = 0.57 * p[2] + white * 1.052_691;
                p[0] + p[1] + p[2] + white * 0.1848
            }
            Color::Brown => {
                self.brown = (self.brown + white * 0.02) / 1.02;
                self.brown
            }
        }
    }
}

/// Frames between two new filter coefficients of a sweep.
const SWEEP_STEP: usize = 64;
/// Overlap of a noise layer's end with its start.
const FADE: usize = 2 * RATE as usize;
/// Run-in that lets the filters settle before the first frame kept.
const SETTLE: usize = RATE as usize / 2;

fn noise(n: Noise, cycles: u32, level: f32, rng: &mut Rng) -> Ring {
    let phase = rng.unit();
    let mut sources = [Source::default(), Source::default()];
    let at = |frame: usize| {
        let hz = n.hz * 2f32.powf(n.octaves * lfo(frame, cycles, phase));
        biquad::design(n.filter, RATE, hz, 0.0, n.q)
    };
    let mut filter = Biquad::<2>::with(at(0));
    let mut raw = Vec::with_capacity(FRAMES + FADE);
    for i in 0..SETTLE + FRAMES + FADE {
        let frame = (i + FRAMES - SETTLE) % FRAMES;
        if n.octaves != 0.0 && i % SWEEP_STEP == 0 {
            filter.set(at(frame + SWEEP_STEP), SWEEP_STEP);
        }
        let x = [0, 1].map(|c| sources[c].next(n.color, rng));
        let y = filter.tick(x);
        if i >= SETTLE {
            raw.push(y);
        }
    }
    let mut out = fold(raw);
    scale_to_rms(&mut out, level);
    out
}

/// Crossfades what runs past the loop's end onto its start, at equal power.
fn fold(mut raw: Ring) -> Ring {
    for i in 0..FADE {
        let (up, down) = (FRAC_PI_2 * i as f32 / FADE as f32).sin_cos();
        for c in 0..2 {
            raw[i][c] = raw[i][c] * up + raw[FRAMES + i][c] * down;
        }
    }
    raw.truncate(FRAMES);
    raw
}

fn scale_to_rms(out: &mut Ring, level: f32) {
    let sum: f64 = out.as_flattened().iter().map(|x| (x * x) as f64).sum();
    let rms = (sum / (2 * out.len()) as f64).sqrt() as f32;
    let gain = level / rms.max(f32::MIN_POSITIVE);
    out.as_flattened_mut().iter_mut().for_each(|x| *x *= gain);
}

/// The nearest frequency with whole cycles in a loop.
fn whole(hz: f32) -> f32 {
    (hz * SECONDS as f32).round() / SECONDS as f32
}

/// Detuned pairs of partials; left and right beat differently.
fn drone(d: Drone, level: f32, rng: &mut Rng) -> Ring {
    let mut out = vec![[0.0f32; 2]; FRAMES];
    for (k, ratio) in d.ratios.iter().enumerate() {
        let base = whole(d.hz * ratio);
        let amp = 1.0 / (1 + k * k) as f32;
        for c in 0..2 {
            let twin = base + (d.beats as usize + c + k) as f32 / SECONDS as f32;
            for hz in [base, twin] {
                add_sine(&mut out, c, hz, amp, rng.unit());
            }
        }
    }
    scale_to_rms(&mut out, level);
    out
}

fn add_sine(out: &mut Ring, channel: usize, hz: f32, amp: f32, phase: f32) {
    let cycles = (hz * SECONDS as f32).round() as u32;
    for (n, frame) in out.iter_mut().enumerate() {
        frame[channel] += amp * lfo(n, cycles, phase);
    }
}

pub(super) const fn noise_layer(
    color: Color,
    filter: FilterKind,
    hz: f32,
    q: f32,
    level: f32,
) -> Layer {
    let noise = Noise {
        color,
        filter,
        hz,
        q,
        octaves: 0.0,
    };
    Layer::new(Kind::Noise(noise), level)
}

/// Noise under `hz`.
pub(super) const fn low(color: Color, hz: f32, level: f32) -> Layer {
    noise_layer(color, FilterKind::LowPass, hz, Q_BUTTERWORTH, level)
}

pub(super) const fn drone_layer(hz: f32, ratios: &'static [f32], beats: u32, level: f32) -> Layer {
    Layer::new(Kind::Drone(Drone { hz, ratios, beats }), level)
}
