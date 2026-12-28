//! Music from a song's tempo, key, scale and energy, so every mode can be heard.
//!
//! ```text
//!  beat   1     2     3     4      one 4/4 bar
//!  kick   X(!)  x     x     x      beat 1 louder
//!  snare        x           x      energy mid or high
//!  hat    . . . . . . . .          eighths, energy high
//!  bass   X                        root of the bar's chord
//!  pad    ───────────────────      triad, a new chord each bar
//! ```
//! The beat is clear enough for the smart mix's analysis to trust it.

use std::f32::consts::TAU;
use std::path::{Path, PathBuf};

pub(super) const RATE: u32 = 22_050;

const BEATS_PER_BAR: usize = 4;
const SNARE_MIN_ENERGY: f32 = 0.45;
const HAT_MIN_ENERGY: f32 = 0.7;
const FADE_S: f32 = 0.5;
const PEAK: f32 = 0.85;

const KICK_S: f32 = 0.18;
const KICK_BASE_HZ: f32 = 50.0;
const KICK_SWEEP_HZ: f32 = 60.0;
const KICK_SWEEP_RATE: f32 = 30.0;
const KICK_DECAY: f32 = 25.0;
const KICK_GAIN: f32 = 1.0;
const KICK_OFFBEAT: f32 = 0.55;
/// Quiet songs get a soft kick, loud ones a hard one.
const KICK_MIN_SCALE: f32 = 0.4;

const SNARE_S: f32 = 0.15;
const SNARE_GAIN: f32 = 0.5;
const SNARE_BODY_HZ: f32 = 180.0;
const SNARE_BODY_GAIN: f32 = 0.3;
const SNARE_BODY_DECAY_S: f32 = 0.03;
const SNARE_NOISE_DECAY_S: f32 = 0.05;

const HAT_S: f32 = 0.04;
const HAT_GAIN: f32 = 0.16;

const BASS_GAIN: f32 = 0.42;
const BASS_OCTAVE_MIDI: u8 = 36;
const BASS_DECAY_S: f32 = 0.6;
const BASS_ATTACK_S: f32 = 0.005;

const PAD_GAIN: f32 = 0.09;
const PAD_MIDI: u8 = 57;
const PAD_ATTACK_S: f32 = 0.25;
const PAD_RELEASE_S: f32 = 0.4;
/// The pad rings on into the next bar so chords melt into each other.
const PAD_OVERLAP_S: f32 = 0.3;
const PAD_DETUNE: f32 = 0.004;

const A4_HZ: f32 = 440.0;
const A4_MIDI: f32 = 69.0;
const SEMITONES: u8 = 12;
const PITCHES: [&str; 12] = [
    "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
];

#[derive(Clone, Copy, PartialEq)]
enum Third {
    Major,
    Minor,
}

/// Chord roots (semitones above the tonic) and thirds of a four-bar loop.
const MAJOR_LOOP: [(u8, Third); 4] = [
    (0, Third::Major),
    (9, Third::Minor),
    (5, Third::Major),
    (7, Third::Major),
];
const MINOR_LOOP: [(u8, Third); 4] = [
    (0, Third::Minor),
    (8, Third::Major),
    (3, Third::Major),
    (7, Third::Major),
];

pub(super) struct Spec {
    pub(super) bpm: f32,
    pub(super) key: String,
    pub(super) scale: String,
    pub(super) energy: f32,
    pub(super) seconds: u32,
}

/// Renders `spec` as a mono 16-bit WAV at `to`, via a temp name beside it.
pub(super) fn write(spec: &Spec, to: &Path) -> Result<(), String> {
    let samples = render(spec);
    let mut name = to.as_os_str().to_owned();
    name.push(".part");
    let part = PathBuf::from(name);

    std::fs::write(&part, wav(&samples)).map_err(|why| format!("{}: {why}", part.display()))?;
    std::fs::rename(&part, to).map_err(|why| format!("{}: {why}", to.display()))
}

pub(super) fn render(spec: &Spec) -> Vec<f32> {
    let total = (spec.seconds * RATE) as usize;
    let mut out = vec![0.0; total];
    let tonic = PITCHES
        .iter()
        .position(|name| *name == spec.key)
        .unwrap_or(0) as u8;
    let minor = spec.scale == "minor";
    let loop_ = if minor { MINOR_LOOP } else { MAJOR_LOOP };
    let beat = RATE as f32 * 60.0 / spec.bpm.max(1.0);

    let mut index = 0;
    loop {
        let at = (index as f32 * beat) as usize;
        if at >= total {
            break;
        }
        let in_bar = index % BEATS_PER_BAR;
        if in_bar == 0 {
            let (offset, third) = loop_[(index / BEATS_PER_BAR) % loop_.len()];
            bar_harmony(&mut out, at, beat, (tonic + offset) % SEMITONES, third);
        }
        drums(&mut out, at, beat, in_bar, spec.energy);
        index += 1;
    }

    finish(&mut out);
    out
}

/// The bass note and the pad chord of one bar.
fn bar_harmony(out: &mut [f32], at: usize, beat: f32, root: u8, third: Third) {
    let bar = beat * BEATS_PER_BAR as f32;
    let bass_len = (BASS_DECAY_S * RATE as f32 * 2.0) as usize;
    let bass_hz = hz(BASS_OCTAVE_MIDI + root);
    for n in 0..bass_len {
        let t = n as f32 / RATE as f32;
        let attack = (t / BASS_ATTACK_S).min(1.0);
        let wave = (TAU * bass_hz * t).sin() + 0.3 * (TAU * 2.0 * bass_hz * t).sin();
        add(
            out,
            at + n,
            BASS_GAIN * attack * (-t / BASS_DECAY_S).exp() * wave,
        );
    }

    let third_steps = if third == Third::Major { 4 } else { 3 };
    let pad_len = bar as usize + (PAD_OVERLAP_S * RATE as f32) as usize;
    let pad_root = PAD_MIDI + root;
    for steps in [0, third_steps, 7] {
        pad_note(out, at, pad_len, hz(pad_root + steps));
    }
}

/// One pad voice: two slightly detuned oscillators with a soft attack and release.
fn pad_note(out: &mut [f32], at: usize, len: usize, freq: f32) {
    let release = PAD_RELEASE_S * RATE as f32;
    for n in 0..len {
        let t = n as f32 / RATE as f32;
        let fade_in = (t / PAD_ATTACK_S).min(1.0);
        let fade_out = ((len - n) as f32 / release).min(1.0);
        let mut wave = 0.0;
        for detune in [1.0 - PAD_DETUNE, 1.0 + PAD_DETUNE] {
            let phase = TAU * freq * detune * t;
            wave += phase.sin() + 0.4 * (2.0 * phase).sin();
        }
        add(out, at + n, PAD_GAIN * fade_in * fade_out * wave);
    }
}

fn drums(out: &mut [f32], at: usize, beat: f32, in_bar: usize, energy: f32) {
    let scale = KICK_MIN_SCALE + (1.0 - KICK_MIN_SCALE) * energy;
    let accent = if in_bar == 0 { KICK_GAIN } else { KICK_OFFBEAT };
    kick(out, at, accent * scale);

    if energy >= SNARE_MIN_ENERGY && in_bar % 2 == 1 {
        snare(out, at, at as u32 ^ 0x9e37_79b9);
    }
    if energy >= HAT_MIN_ENERGY {
        hat(out, at + (beat / 2.0) as usize, at as u32);
    }
}

fn kick(out: &mut [f32], at: usize, gain: f32) {
    for n in 0..(KICK_S * RATE as f32) as usize {
        let t = n as f32 / RATE as f32;
        let sweep = (1.0 - (-t * KICK_SWEEP_RATE).exp()) / KICK_SWEEP_RATE;
        let phase = TAU * (KICK_BASE_HZ * t + KICK_SWEEP_HZ * sweep);
        add(out, at + n, gain * phase.sin() * (-t * KICK_DECAY).exp());
    }
}

fn snare(out: &mut [f32], at: usize, seed: u32) {
    let mut noise = Noise(seed);
    for n in 0..(SNARE_S * RATE as f32) as usize {
        let t = n as f32 / RATE as f32;
        let body = (TAU * SNARE_BODY_HZ * t).sin() * (-t / SNARE_BODY_DECAY_S).exp();
        let hiss = noise.next() * (-t / SNARE_NOISE_DECAY_S).exp();
        add(out, at + n, SNARE_GAIN * (SNARE_BODY_GAIN * body + hiss));
    }
}

/// Differenced noise: the highs without a low rumble.
fn hat(out: &mut [f32], at: usize, seed: u32) {
    let mut noise = Noise(seed);
    let mut last = 0.0;
    for n in 0..(HAT_S * RATE as f32) as usize {
        let t = n as f32 / RATE as f32;
        let value = noise.next();
        add(
            out,
            at + n,
            HAT_GAIN * (value - last) * 0.5 * (1.0 - t / HAT_S),
        );
        last = value;
    }
}

/// White noise in -1..1 from a seed; the same seed gives the same sound.
struct Noise(u32);

impl Noise {
    fn next(&mut self) -> f32 {
        self.0 = self.0.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (self.0 >> 8) as f32 / (1u32 << 23) as f32 - 1.0
    }
}

fn add(out: &mut [f32], at: usize, value: f32) {
    if let Some(sample) = out.get_mut(at) {
        *sample += value;
    }
}

fn hz(midi: u8) -> f32 {
    A4_HZ * 2f32.powf((f32::from(midi) - A4_MIDI) / f32::from(SEMITONES))
}

/// Fades out the end, scales to a peak and rounds off with tanh.
fn finish(out: &mut [f32]) {
    let fade = (FADE_S * RATE as f32) as usize;
    let len = out.len();
    for (n, sample) in out[len.saturating_sub(fade)..].iter_mut().enumerate() {
        *sample *= 1.0 - n as f32 / fade as f32;
    }

    let peak = out
        .iter()
        .fold(0.0f32, |peak, sample| peak.max(sample.abs()));
    if peak <= 0.0 {
        return;
    }
    for sample in out.iter_mut() {
        *sample = (*sample / peak * PEAK * 1.3).tanh();
    }
}

pub(super) fn wav(samples: &[f32]) -> Vec<u8> {
    const HEADER: u32 = 44;
    const BITS: u16 = 16;
    let data = samples.len() as u32 * 2;
    let mut out = Vec::with_capacity((HEADER + data) as usize);
    out.extend(b"RIFF");
    out.extend((HEADER - 8 + data).to_le_bytes());
    out.extend(b"WAVEfmt ");
    out.extend(16u32.to_le_bytes());
    out.extend(1u16.to_le_bytes());
    out.extend(1u16.to_le_bytes());
    out.extend(RATE.to_le_bytes());
    out.extend((RATE * 2).to_le_bytes());
    out.extend(2u16.to_le_bytes());
    out.extend(BITS.to_le_bytes());
    out.extend(b"data");
    out.extend(data.to_le_bytes());
    for sample in samples {
        out.extend(((sample * f32::from(i16::MAX)) as i16).to_le_bytes());
    }
    out
}
