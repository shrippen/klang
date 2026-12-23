//! Sparse sounds placed over the loop: drops, crackle, bells, knocks, chirps, voices.

use std::f32::consts::{FRAC_PI_4, PI, TAU};

use super::synth::{Color, Rng, Source};
use super::{FRAMES, RATE, Ring};
use crate::biquad::{self, Biquad};
use crate::settings::FilterKind;

/// Semitones of the major pentatonic scale over C.
const PENTATONIC: [u32; 5] = [0, 2, 4, 7, 9];
/// Step 0 of the scale: C3.
const ROOT_HZ: f32 = 130.81;
/// No attack is shorter: nothing startles.
const MIN_ATTACK: f32 = 0.003;
/// The exponential decay falls 60 dB over an event's decay time.
const DECAY_NEPERS: f32 = 6.9;

/// Frequency of `step` of the pentatonic scale; 5 steps are an octave.
fn note(step: u32) -> f32 {
    let semitones = 12 * (step / 5) + PENTATONIC[(step % 5) as usize];
    ROOT_HZ * 2f32.powf(semitones as f32 / 12.0)
}

#[derive(Clone, Copy)]
pub(super) enum Pitch {
    /// Scale steps, lowest and highest.
    Scale(u32, u32),
    /// Any frequency in the range.
    Hz(f32, f32),
}

impl Pitch {
    fn pick(self, rng: &mut Rng) -> f32 {
        match self {
            Pitch::Scale(lo, hi) => note(lo + (rng.unit() * (hi - lo + 1) as f32) as u32),
            Pitch::Hz(lo, hi) => rng.between((lo, hi)),
        }
    }
}

#[derive(Clone, Copy)]
pub(super) enum Sound {
    /// A struck or dripping tone: `glide` is its end frequency over its start.
    Tone {
        pitch: Pitch,
        glide: f32,
        partials: &'static [f32],
    },
    /// Band-passed noise: crackle, clacks, clinks, steps.
    Burst { hz: (f32, f32), q: f32 },
    /// Noise in quick uneven strokes: pencil, brush.
    Scratch { hz: (f32, f32), strokes: f32 },
    /// A far voice: a buzzing tone through a mouth-like filter, in syllables.
    Voice { hz: (f32, f32) },
    /// Wood under load: slow ticks of a resonance.
    Creak { hz: (f32, f32) },
    /// Short and long beeps.
    Morse { hz: f32 },
}

#[derive(Clone, Copy)]
pub(super) enum Timing {
    /// Anywhere.
    Scattered,
    /// Evenly over the loop, from `phase` (of one gap) on, off by up to `jitter` gaps.
    Steady { phase: f32, jitter: f32 },
}

#[derive(Clone, Copy)]
pub(super) struct Events {
    pub sound: Sound,
    pub timing: Timing,
    pub count: u32,
    /// Seconds.
    pub attack: f32,
    pub decay: f32,
    /// -1 left .. 1 right; each event lands up to `spread` around it.
    pub pan: f32,
    pub spread: f32,
}

pub(super) fn render(e: Events, level: f32, rng: &mut Rng) -> Ring {
    let mut out = vec![[0.0; 2]; FRAMES];
    let gap = FRAMES as f32 / e.count as f32;
    for i in 0..e.count {
        let (start, loud) = match e.timing {
            Timing::Scattered => (rng.unit() * FRAMES as f32, rng.between((0.4, 1.0))),
            Timing::Steady { phase, jitter } => {
                let at = i as f32 + phase + jitter * rng.signed();
                (
                    at.rem_euclid(e.count as f32) * gap,
                    rng.between((0.85, 1.0)),
                )
            }
        };
        let pan = (e.pan + e.spread * rng.signed()).clamp(-1.0, 1.0);
        let (sin, cos) = ((pan + 1.0) * FRAC_PI_4).sin_cos();
        let wave = wave(&e, rng);
        for (n, x) in wave.iter().enumerate() {
            let at = (start as usize + n) % FRAMES;
            let x = x * level * loud;
            out[at][0] += x * cos;
            out[at][1] += x * sin;
        }
    }
    out
}

/// One event, peak 1.
fn wave(e: &Events, rng: &mut Rng) -> Vec<f32> {
    let attack = e.attack.max(MIN_ATTACK);
    let len = ((attack + e.decay) * RATE as f32) as usize;
    let mut x = match e.sound {
        Sound::Tone {
            pitch,
            glide,
            partials,
        } => tone(pitch.pick(rng), glide, partials, len),
        Sound::Burst { hz, q } => burst(rng.between(hz), q, len, rng),
        Sound::Scratch { hz, strokes } => scratch(rng.between(hz), strokes, len, rng),
        Sound::Voice { hz } => voice(rng.between(hz), len, rng),
        Sound::Creak { hz } => creak(rng.between(hz), len, rng),
        Sound::Morse { hz } => morse(hz, len, rng),
    };
    envelope(&mut x, attack, e.decay);
    let peak = x.iter().fold(f32::MIN_POSITIVE, |p, v| p.max(v.abs()));
    x.iter_mut().for_each(|v| *v /= peak);
    x
}

/// Raised-cosine attack, exponential decay that ends at zero.
fn envelope(x: &mut [f32], attack: f32, decay: f32) {
    for (n, v) in x.iter_mut().enumerate() {
        let t = n as f32 / RATE as f32;
        *v *= match t < attack {
            true => 0.5 - 0.5 * (PI * t / attack).cos(),
            false => {
                let done = ((t - attack) / decay).min(1.0);
                (-DECAY_NEPERS * done).exp() * (1.0 - done)
            }
        };
    }
}

fn tone(hz: f32, glide: f32, partials: &[f32], len: usize) -> Vec<f32> {
    let mut turns = 0.0f64;
    (0..len)
        .map(|n| {
            turns += (hz * glide.powf(n as f32 / len as f32)) as f64 / RATE as f64;
            partials
                .iter()
                .enumerate()
                .map(|(k, r)| {
                    let turn = (turns * *r as f64).fract() as f32;
                    (TAU * turn).sin() / (1 + k * k) as f32
                })
                .sum()
        })
        .collect()
}

fn filtered(filter: FilterKind, hz: f32, q: f32) -> Biquad<1> {
    Biquad::with(biquad::design(filter, RATE, hz, 0.0, q))
}

fn burst(hz: f32, q: f32, len: usize, rng: &mut Rng) -> Vec<f32> {
    let mut top = filtered(FilterKind::LowPass, hz, q);
    let mut floor = filtered(FilterKind::HighPass, hz * 0.5, 0.7);
    let mut source = Source::default();
    (0..len)
        .map(|_| floor.tick(top.tick([source.next(Color::White, rng)]))[0])
        .collect()
}

fn scratch(hz: f32, strokes: f32, len: usize, rng: &mut Rng) -> Vec<f32> {
    let mut x = burst(hz, 1.2, len, rng);
    let mut phase = rng.unit();
    let mut speed = strokes;
    for v in &mut x {
        phase += speed / RATE as f32;
        if phase >= 1.0 {
            phase -= 1.0;
            speed = strokes * rng.between((0.7, 1.4));
        }
        *v *= (PI * phase).sin().powi(2);
    }
    x
}

/// Syllables per second of a far voice.
const SYLLABLES: f32 = 3.5;

fn voice(hz: f32, len: usize, rng: &mut Rng) -> Vec<f32> {
    let mut mouth = filtered(FilterKind::LowPass, 500.0, 3.0);
    let (mut phase, mut syllable) = (0.0f32, 1.0f32);
    let (mut pitch, mut loud) = (hz, 0.0);
    (0..len)
        .map(|_| {
            syllable += SYLLABLES / RATE as f32;
            if syllable >= 1.0 {
                syllable = 0.0;
                pitch = hz * rng.between((0.85, 1.2));
                loud = rng.between((0.2, 1.0));
                let vowel = rng.between((350.0, 900.0));
                let to = biquad::design(FilterKind::LowPass, RATE, vowel, 0.0, 3.0);
                mouth.set(to, RATE as usize / 20);
            }
            phase = (phase + pitch / RATE as f32).fract();
            let buzz: f32 = (1..=8)
                .map(|k| (TAU * phase * k as f32).sin() / k as f32)
                .sum();
            mouth.tick([buzz * loud * (PI * syllable).sin().powi(2)])[0]
        })
        .collect()
}

fn creak(hz: f32, len: usize, rng: &mut Rng) -> Vec<f32> {
    let mut body = filtered(FilterKind::LowPass, hz, 9.0);
    let mut phase = 0.0f32;
    let rate = rng.between((18.0, 30.0));
    (0..len)
        .map(|n| {
            // The ticks slow down as the wood gives way.
            phase += rate * (1.0 - 0.6 * n as f32 / len as f32) / RATE as f32;
            let tick = if phase >= 1.0 {
                rng.between((0.5, 1.0))
            } else {
                0.0
            };
            phase = phase.fract();
            body.tick([tick])[0]
        })
        .collect()
}

/// Seconds of a morse dot; a dash is three.
const DOT_SECONDS: f32 = 0.09;
/// Fade of each beep's ends.
const KEY_SECONDS: f32 = 0.008;

fn morse(hz: f32, len: usize, rng: &mut Rng) -> Vec<f32> {
    let mut x = vec![0.0; len];
    let dot = (DOT_SECONDS * RATE as f32) as usize;
    let key = KEY_SECONDS * RATE as f32;
    let mut start = 0;
    loop {
        let on = if rng.unit() < 0.5 { dot } else { 3 * dot };
        if start + on > len {
            return x;
        }
        for n in 0..on {
            let edge = (n.min(on - n) as f32 / key).min(1.0);
            x[start + n] = edge * (TAU * hz * n as f32 / RATE as f32).sin();
        }
        let pause = if rng.unit() < 0.25 { 4 } else { 1 };
        start += on + pause * dot;
    }
}
