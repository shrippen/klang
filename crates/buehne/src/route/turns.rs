//! The heading over time, as one piece after the other. A piece goes from one heading to
//! another with a curvature that eases in, holds and eases out:
//!
//! ```text
//!  curvature      ╭──────╮          heading      ___/‾‾‾
//!              ___╯      ╰___                ___/
//!                 └ramp┘
//! ```
//!
//! A piece turns only as far as the speed allows in its time, and never past `SWING`.

use super::curve::{Rng, mix, smooth_step};
use super::pace::Pace;
use super::script::{Script, Section, Style};
use super::{End, STEP, SWING};

/// Sideways acceleration, m/s², of a calm and a wild song.
pub const SIDE_CALM: f64 = 1.0;
pub const SIDE_WILD: f64 = 10.0;
/// The tightest curve, metres.
pub const RADIUS: f64 = 40.0;
/// The fastest the view swings, radians a second, of a calm and a wild song.
const YAW_CALM: f64 = 0.15;
const YAW_WILD: f64 = 0.6;
/// The ramp's share of a piece: an S and a great turn.
const ROUND: f64 = 0.5;
const STEADY: f64 = 0.15;
/// The shortest piece that turns, and the shortest ramp, in seconds.
const PIECE_LEAST: f64 = 3.0;
const RAMP_LEAST: f64 = 1.2;
/// Seconds the way is held straight before a leap and after its landing.
const BEFORE_LEAP: f64 = 1.5;
const AFTER_LEAP: f64 = 2.5;

#[derive(Clone, Copy, Debug)]
struct Piece {
    from: f64,
    to: f64,
    /// Headings at both ends, from the axis.
    start: f64,
    end: f64,
    ramp: f64,
}

pub struct Turns {
    pieces: Vec<Piece>,
}

/// The way covered of a piece at `u` (0..1), and how fast it is covered there.
fn eased(u: f64, ramp: f64) -> (f64, f64) {
    let area = 1.0 - ramp;
    // The integral of `smooth_step`.
    let rising = |x: f64| x * x * x - x * x * x * x / 2.0;
    let speed = smooth_step(u / ramp) * smooth_step((1.0 - u) / ramp) / area;
    let done = if u < ramp {
        ramp * rising(u / ramp) / area
    } else if u > 1.0 - ramp {
        1.0 - ramp * rising((1.0 - u) / ramp) / area
    } else {
        (u - ramp / 2.0) / area
    };
    (done, speed)
}

impl Turns {
    /// Heading from the axis and its change a second at `t`.
    pub fn at(&self, t: f64) -> (f64, f64) {
        let i = self.pieces.partition_point(|p| p.to < t);
        let Some(p) = self.pieces.get(i).or(self.pieces.last()) else {
            return (0.0, 0.0);
        };
        let lasts = p.to - p.from;
        let u = ((t - p.from) / lasts).clamp(0.0, 1.0);
        let (done, speed) = eased(u, p.ramp);
        let turn = p.end - p.start;
        (p.start + turn * done, turn * speed / lasts)
    }
}

struct Builder<'a> {
    pace: &'a Pace,
    energy: f64,
    pieces: Vec<Piece>,
    time: f64,
    heading: f64,
}

impl Builder<'_> {
    /// The most the heading may change between now and `to`: at no sample of the piece
    /// more than the speed there allows.
    fn reach(&self, to: f64, ramp: f64) -> f64 {
        let side = mix(SIDE_CALM, SIDE_WILD, self.energy);
        let yaw = mix(YAW_CALM, YAW_WILD, self.energy);
        let lasts = to - self.time;
        let first = (self.time / STEP).ceil() as usize;
        let samples = self.pace.speed.iter().enumerate().skip(first);

        samples
            .take_while(|(i, _)| *i as f64 * STEP <= to)
            .filter_map(|(i, &v)| {
                let (_, curve) = eased((i as f64 * STEP - self.time) / lasts, ramp);
                let most = (side / v.max(0.1)).min(v / RADIUS).min(yaw);
                (curve > 1e-6).then_some(most * lasts / curve)
            })
            .fold(2.0 * SWING, f64::min)
    }

    /// Turns toward `target` until `to`, as far as it gets.
    fn go(&mut self, to: f64, target: f64, ramp: f64) {
        if to - self.time < STEP {
            return;
        }
        let lasts = to - self.time;
        let ramp = ramp.max(RAMP_LEAST / lasts).min(ROUND);
        let reach = if lasts < PIECE_LEAST {
            0.0
        } else {
            self.reach(to, ramp)
        };
        let end = target
            .clamp(-SWING, SWING)
            .clamp(self.heading - reach, self.heading + reach);
        self.pieces.push(Piece {
            from: self.time,
            to,
            start: self.heading,
            end,
            ramp,
        });
        (self.time, self.heading) = (to, end);
    }

    fn hold(&mut self, to: f64) {
        self.go(to, self.heading, ROUND);
    }

    /// Swings of about `half` seconds around `middle`.
    fn weave(&mut self, to: f64, half: f64, middle: f64, wide: f64, rng: &mut Rng) {
        let count = (((to - self.time) / half).round() as usize).max(1);
        let lasts = (to - self.time) / count as f64;
        let mut side = if self.heading > middle { -1.0 } else { 1.0 };
        for i in 0..count {
            let end = if i + 1 == count {
                to
            } else {
                self.time + lasts
            };
            let reach = self.reach(end, ROUND);
            let size = (reach * rng.between(0.6, 1.0)).min(wide);
            let target = middle + side * size / 2.0;
            self.go(end, target, ROUND);
            side = -side;
        }
    }

    fn section(&mut self, s: &Section, bar: f64, rng: &mut Rng) {
        let energy = self.energy;
        let bars = |n: f64, least: f64| (bar * n).clamp(least, 3.0 * least);
        match s.style {
            Style::Curves => {
                let half = bars(if s.full > 0.75 { 2.0 } else { 4.0 }, 4.5);
                let middle = rng.between(-0.45, 0.45) * SWING;
                self.weave(s.to, half, middle, 1.5 * SWING, rng);
            }
            Style::Valley => {
                let middle = rng.between(-0.5, 0.5) * SWING;
                self.weave(s.to, bars(4.0, 7.5), middle, SWING, rng);
            }
            Style::Sweep => {
                // To the other side of where it heads now.
                let side = if self.heading > 0.0 { -1.0 } else { 1.0 };
                self.go(s.to, side * rng.between(0.35, 0.95) * SWING, 0.3);
            }
            Style::Gorge => self.go(s.to, SWING, 0.3),
            Style::Turn => self.go(s.to, -SWING, STEADY),
            // A long silence bends gently, to and fro.
            Style::Straight if s.quiet => {
                let middle = rng.between(-0.3, 0.3) * SWING;
                self.weave(s.to, bars(4.0, 9.0), middle, 0.6 * SWING, rng);
            }
            Style::Straight => {
                let bend = rng.between(-0.25, 0.25) * SWING * mix(0.4, 1.0, energy);
                self.go(s.to, self.heading + bend, ROUND);
            }
        }
    }
}

pub fn turns(script: &Script, pace: &Pace, energy: f64, from: &End, rng: &mut Rng) -> Turns {
    let mut builder = Builder {
        pace,
        energy,
        pieces: Vec::new(),
        time: 0.0,
        heading: (from.heading - from.axis).clamp(-SWING, SWING),
    };
    let straight = script
        .leap
        .map(|(up, down)| (up - BEFORE_LEAP, down + AFTER_LEAP));
    for s in &script.sections {
        let mut s = *s;
        s.from = s.from.max(builder.time);
        if let Some((a, b)) = straight.filter(|(a, b)| *a < s.to && *b > s.from) {
            if a > s.from {
                builder.section(&Section { to: a, ..s }, script.bar, rng);
            }
            builder.hold(b.min(s.to));
            s.from = builder.time;
        }
        if s.to - s.from >= STEP {
            builder.section(&s, script.bar, rng);
        }
    }
    Turns {
        pieces: builder.pieces,
    }
}
