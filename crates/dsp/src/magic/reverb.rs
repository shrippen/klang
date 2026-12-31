//! Artificial reverb: a feedback delay network of 16 lines.
//!
//! ```text
//!  in ─▶ pre-delay ─┬─▶ early taps ───────────────────────────────────────┐
//!                   └─▶ 4 all-passes (diffusion) ─▶ ┌─▶ 16 lines ─▶ sum ─┴─▶ out
//!                                                   │      │
//!                                                   │   decay per band (low, mid, high)
//!                                                   └── Hadamard ◀─┘
//! ```
//! All times are in milliseconds and seconds, so every sample rate sounds alike. The line
//! lengths are primes (no common echoes) and wobble slowly (no metallic ringing).

use std::f32::consts::{FRAC_1_SQRT_2, TAU};

use super::recipes::Room;

const LINES: usize = 16;
/// Frames between two steps of the wobble; it is slow enough for that.
const WOBBLE_STEP: usize = 16;
/// The Hadamard matrix of 16 is orthogonal once scaled by 1/√16.
const HADAMARD_SCALE: f32 = 0.25;

/// The longest times a room may ask for; the buffers are made for them.
const MAX_PRE_MS: f32 = 100.0;
const MAX_EARLY_MS: f32 = 120.0;
const MAX_LINE_MS: f32 = 160.0;
const MAX_WOBBLE_MS: f32 = 2.0;

/// Early reflections of each side: (ms at scale 1, gain).
const EARLY: [[(f32, f32); 6]; 2] = [
    [
        (7.1, 0.8),
        (11.3, -0.7),
        (17.9, 0.6),
        (23.3, 0.5),
        (31.1, -0.4),
        (41.9, 0.3),
    ],
    [
        (8.3, 0.8),
        (13.1, 0.7),
        (16.7, -0.6),
        (26.9, -0.5),
        (33.7, 0.4),
        (39.7, -0.3),
    ],
];
/// Makes the early taps of one side as loud as what goes in.
const EARLY_NORM: f32 = 0.71;

const DIFFUSERS_MS: [[f32; 4]; 2] = [[4.77, 3.59, 12.73, 9.31], [5.11, 3.31, 11.87, 9.97]];
const DIFFUSION: f32 = 0.7;

/// Corners between lows, mids and highs.
const LOW_HZ: f32 = 250.0;
const HIGH_HZ: f32 = 4000.0;

/// Sign patterns, one bit set per negative line: rows of the Hadamard matrix.
const OUT_SIGNS: [usize; 2] = [0b0101, 0b0110];
const IN_SIGNS: usize = 0b1011;

/// Below this a value is silence; it keeps the feedback free of denormals.
const TINY: f32 = 1e-12;

fn flush(x: f32) -> f32 {
    if x.abs() < TINY { 0.0 } else { x }
}

fn sign(line: usize, row: usize) -> f32 {
    if (line & row).count_ones().is_multiple_of(2) {
        1.0
    } else {
        -1.0
    }
}

/// A delay line that can be read at any age.
struct Ring {
    buf: Vec<f32>,
    pos: usize,
}

impl Ring {
    fn new(frames: usize) -> Ring {
        Ring {
            buf: vec![0.0; frames.next_power_of_two()],
            pos: 0,
        }
    }

    /// The sample written `age` writes ago, `age` from 1.
    fn read(&self, age: usize) -> f32 {
        self.buf[self.pos.wrapping_sub(age) & (self.buf.len() - 1)]
    }

    fn write(&mut self, x: f32) {
        self.buf[self.pos] = x;
        self.pos = (self.pos + 1) & (self.buf.len() - 1);
    }

    fn clear(&mut self) {
        self.buf.fill(0.0);
    }
}

/// Schroeder all-pass: smears a click without colouring it.
struct AllPass {
    ring: Ring,
    len: usize,
}

impl AllPass {
    fn tick(&mut self, x: f32) -> f32 {
        let old = self.ring.read(self.len);
        let v = flush(x + DIFFUSION * old);
        self.ring.write(v);
        old - DIFFUSION * v
    }
}

/// One line of the network.
struct Line {
    ring: Ring,
    len: f32,
    /// Slow sine for the wobble, turned one step at a time.
    sin: f32,
    cos: f32,
    turn: f32,
    /// Where the line is read now: whole frames and the interpolating all-pass for the rest.
    whole: usize,
    eta: f32,
}

/// What each line does to what comes out of it, side by side so the compiler can take
/// several at a time.
#[derive(Default)]
struct Decay {
    /// Gain per pass for the mids, and what lows and highs get relative to it.
    gain: [f32; LINES],
    low: [f32; LINES],
    high: [f32; LINES],
    low_state: [f32; LINES],
    high_state: [f32; LINES],
    /// State of the interpolating all-pass.
    last: [f32; LINES],
}

pub(super) struct Reverb {
    rate: f32,
    pre: [Ring; 2],
    pre_len: usize,
    early_at: [[usize; 6]; 2],
    early: f32,
    diffusers: [[AllPass; 4]; 2],
    lines: [Line; LINES],
    decay: Decay,
    wobble: f32,
    /// Frames until the wobble's next step.
    due: usize,
    low_step: f32,
    high_step: f32,
    input: f32,
}

/// The next prime from `n` on.
fn prime(n: usize) -> usize {
    let mut n = n.max(3) | 1;
    while (3..)
        .step_by(2)
        .take_while(|d| d * d <= n)
        .any(|d| n.is_multiple_of(d))
    {
        n += 2;
    }
    n
}

impl Reverb {
    pub(super) fn new(rate: u32) -> Reverb {
        let rate = rate as f32;
        let frames = |ms: f32| (ms * rate / 1000.0).ceil() as usize + 4;
        Reverb {
            rate,
            pre: std::array::from_fn(|_| Ring::new(frames(MAX_PRE_MS + MAX_EARLY_MS))),
            pre_len: 1,
            early_at: [[1; 6]; 2],
            early: 0.0,
            diffusers: std::array::from_fn(|side| {
                std::array::from_fn(|i| {
                    let len = prime(frames(DIFFUSERS_MS[side][i]) - 4);
                    AllPass {
                        ring: Ring::new(len + 1),
                        len,
                    }
                })
            }),
            lines: std::array::from_fn(|_| Line {
                // Room for the prime above the longest length.
                ring: Ring::new(frames(MAX_LINE_MS + MAX_WOBBLE_MS) + 512),
                len: 1.0,
                sin: 0.0,
                cos: 1.0,
                turn: 0.0,
                whole: 1,
                eta: 0.0,
            }),
            decay: Decay::default(),
            wobble: 0.0,
            due: 0,
            low_step: 1.0 - (-TAU * LOW_HZ / rate).exp(),
            high_step: 1.0 - (-TAU * HIGH_HZ / rate).exp(),
            input: 0.0,
        }
    }

    /// Takes another room and starts it silent. Allocates nothing.
    pub(super) fn load(&mut self, room: &Room) {
        let per_ms = self.rate / 1000.0;
        let pre = room.pre_ms.min(MAX_PRE_MS);
        self.pre_len = ((pre * per_ms) as usize).max(1);
        self.early = room.early * EARLY_NORM;
        for (at, taps) in self.early_at.iter_mut().zip(&EARLY) {
            for (at, (ms, _)) in at.iter_mut().zip(taps) {
                let ms = (ms * room.early_scale).min(MAX_EARLY_MS);
                *at = self.pre_len + (ms * per_ms) as usize;
            }
        }
        self.wobble = room.wobble_ms.min(MAX_WOBBLE_MS) * per_ms;
        self.load_lines(room);
        self.clear();
    }

    /// Lengths spread evenly on a log scale; each line decays by its own length.
    fn load_lines(&mut self, room: &Room) {
        let [shortest, longest] = room.line_ms.map(|ms| ms.min(MAX_LINE_MS));
        let [low, mid, high] = room.t60;
        let mut lost = 0.0;
        let mut last = 0;
        for (i, line) in self.lines.iter_mut().enumerate() {
            let share = i as f32 / (LINES - 1) as f32;
            let ms = shortest * (longest / shortest).powf(share);
            let len = prime(((ms * self.rate / 1000.0) as usize).max(last + 1));
            last = len;

            // 60 dB of decay after `t` seconds: 10^(-3 · length / t) per pass.
            let seconds = len as f32 / self.rate;
            let gain = |t: f32| 10f32.powf(-3.0 * seconds / t);
            line.len = len as f32;
            let mids = gain(mid);
            self.decay.gain[i] = mids;
            self.decay.low[i] = gain(low) / mids;
            self.decay.high[i] = gain(high) / mids;
            let hz = room.wobble_hz * (0.7 + 0.04 * i as f32);
            line.turn = TAU * hz * WOBBLE_STEP as f32 / self.rate;
            lost += 1.0 - mids * mids;
        }
        // Long and short tails come out about equally loud.
        self.input = (lost / LINES as f32).sqrt() / (LINES as f32 / 2.0).sqrt();
    }

    /// Forgets all that rings.
    pub(super) fn clear(&mut self) {
        self.pre.iter_mut().for_each(Ring::clear);
        for pass in self.diffusers.iter_mut().flatten() {
            pass.ring.clear();
        }
        for (i, line) in self.lines.iter_mut().enumerate() {
            line.ring.clear();
            (line.sin, line.cos) = (TAU * i as f32 / LINES as f32).sin_cos();
        }
        self.decay.low_state = [0.0; LINES];
        self.decay.high_state = [0.0; LINES];
        self.decay.last = [0.0; LINES];
        self.due = 0;
    }

    /// Moves every line's length one step along its sine.
    fn wobble_lines(&mut self) {
        for line in &mut self.lines {
            line.sin += line.turn * line.cos;
            line.cos -= line.turn * line.sin;

            // All-pass interpolation between two samples: no loss of highs.
            let delay = line.len + self.wobble * line.sin;
            line.whole = (delay - 0.5) as usize;
            let part = delay - line.whole as f32;
            line.eta = (1.0 - part) / (1.0 + part);
        }
    }

    /// One stereo frame in, one frame of reverb alone out.
    pub(super) fn tick(&mut self, x: [f32; 2]) -> [f32; 2] {
        let mut out = [0.0; 2];
        let mut fed = [0.0; 2];
        for c in 0..2 {
            self.pre[c].write(x[c]);
            for (at, (_, gain)) in self.early_at[c].iter().zip(&EARLY[c]) {
                out[c] += self.pre[c].read(*at) * gain * self.early;
            }
            let mut y = self.pre[c].read(self.pre_len);
            for pass in &mut self.diffusers[c] {
                y = pass.tick(y);
            }
            fed[c] = y * self.input;
        }

        let mut y = self.read_lines();
        for (i, v) in y.iter().enumerate() {
            for c in 0..2 {
                out[c] += v * sign(i, OUT_SIGNS[c]) * FRAC_1_SQRT_2;
            }
        }
        mix(&mut y);
        for (i, line) in self.lines.iter_mut().enumerate() {
            line.ring
                .write(flush(y[i] + fed[i % 2] * sign(i, IN_SIGNS)));
        }
        out
    }

    /// The end of every line, decayed.
    fn read_lines(&mut self) -> [f32; LINES] {
        if self.due == 0 {
            self.wobble_lines();
            self.due = WOBBLE_STEP;
        }
        self.due -= 1;

        let mut newer = [0.0; LINES];
        let mut older = [0.0; LINES];
        let mut eta = [0.0; LINES];
        for (i, line) in self.lines.iter().enumerate() {
            newer[i] = line.ring.read(line.whole);
            older[i] = line.ring.read(line.whole + 1);
            eta[i] = line.eta;
        }

        let (low_step, high_step) = (self.low_step, self.high_step);
        let d = &mut self.decay;
        let mut out = [0.0; LINES];
        for i in 0..LINES {
            let v = eta[i] * (newer[i] - d.last[i]) + older[i];
            d.last[i] = flush(v);

            // Two one-pole shelves: the lows, then the highs.
            d.low_state[i] = flush(d.low_state[i] + low_step * (v - d.low_state[i]));
            let v = v + (d.low[i] - 1.0) * d.low_state[i];
            d.high_state[i] = flush(d.high_state[i] + high_step * (v - d.high_state[i]));
            out[i] = (d.high[i] * v + (1.0 - d.high[i]) * d.high_state[i]) * d.gain[i];
        }
        out
    }
}

/// The fast Walsh-Hadamard transform: every line feeds every line, no energy made or lost.
fn mix(y: &mut [f32; LINES]) {
    let mut half = 1;
    while half < LINES {
        for i in (0..LINES).filter(|i| i & half == 0) {
            let (a, b) = (y[i], y[i + half]);
            y[i] = a + b;
            y[i + half] = a - b;
        }
        half *= 2;
    }
    y.iter_mut().for_each(|v| *v *= HADAMARD_SCALE);
}
