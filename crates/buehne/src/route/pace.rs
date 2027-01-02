//! Speed and slope over time. Both follow the song: the slope its change (louder is
//! downhill, quieter uphill), the speed how full it is. The song's energy sets how far
//! either may go.

use super::curve::{blur, mix, slew, smooth_step};
use super::hear::Heard;
use super::script::Script;
use super::{End, STEP, fade};

/// Metres a second: when nothing plays loud, and at the fullest of a calm and a wild song.
const SLOW_CALM: f64 = 7.0;
const SLOW_WILD: f64 = 10.0;
const FAST_CALM: f64 = 14.0;
const FAST_WILD: f64 = 35.0;
/// A silence takes this share off the speed.
const PLATEAU_SLOWER: f64 = 0.25;
/// Metres a second the leap adds.
const LEAP_PUSH: f64 = 8.0;
/// Metres a second, every second, of a calm and a wild song.
const PUSH_CALM: f64 = 0.8;
const PUSH_WILD: f64 = 3.0;
/// The steepest slope (rise over run) of a calm and a wild song.
pub const GRADE_CALM: f64 = 0.05;
pub const GRADE_WILD: f64 = 0.28;
/// Vertical acceleration, m/s², of a calm and a wild song.
pub const HEAVE_CALM: f64 = 1.0;
pub const HEAVE_WILD: f64 = 5.0;
/// Seconds of the song around a moment that are compared: near against far.
const NOW: f64 = 1.5;
const AROUND: f64 = 9.0;
/// How steep a change of the whole range makes it, at full wildness.
const TILT: f64 = 0.75;
/// The slope of the waves over two bars.
const WAVE: f64 = 0.055;
/// Bars of a phrase: within one, the waves are alike.
const PHRASE: usize = 8;
/// How a phrase waves: (half waves a bar, share of `WAVE`). All end where they began, so
/// one goes over into the next without a step.
const SWELLS: [(f64, f64); 5] = [(1.0, 1.0), (0.5, 1.4), (1.0, 0.35), (0.25, 1.5), (0.5, 0.8)];
/// A hill of a flat song: its share of the steepest slope, and of the speed it takes.
const HILL: f64 = 0.4;
const HILL_SLOWER: f64 = 0.15;
/// Uphill into and along a silence.
const CLIMB: f64 = 0.07;

pub struct Pace {
    /// One a `STEP`.
    pub speed: Vec<f64>,
    /// Slope wished for; `lay` adds the pull to the wished height.
    pub grade: Vec<f64>,
}

/// 0..1 through `from..to`, eased over `edge` seconds at both ends.
fn window(from: f64, to: f64, edge: f64, t: f64) -> f64 {
    fade(from - edge, from + edge, t) * (1.0 - fade(to - edge, to + edge, t))
}

/// 1 in a silence.
fn hush(script: &Script, t: f64) -> f64 {
    let quiet = script.sections.iter().filter(|s| s.quiet);
    let sum: f64 = quiet.map(|s| window(s.from, s.to, 1.5, t)).sum();
    sum.min(1.0)
}

/// The hill under the section at `t`, eased from one to the next.
fn hills(script: &Script, t: f64) -> f64 {
    let sum = script.sections.iter().map(|s| {
        let share = window(s.from, s.to, 3.0, t);
        s.hill * share
    });
    sum.sum()
}

/// The waves along the bars at `t`: long and short, high and low, phrase by phrase.
fn wave(bars: &[f64], bar: f64, t: f64) -> f64 {
    let i = bars.partition_point(|b| *b <= t).saturating_sub(1);
    let from = bars.get(i).copied().unwrap_or(0.0);
    let to = bars.get(i + 1).copied().unwrap_or(from + bar);
    let at = i as f64 + ((t - from) / (to - from).max(0.1)).clamp(0.0, 1.0);
    // Phrases take the swells in an order that repeats only after many: 0 1 2 3 4 1 3 0 ...
    let phrase = i / PHRASE;
    let (rate, share) = SWELLS[(phrase + phrase / SWELLS.len() * 2) % SWELLS.len()];
    share * (std::f64::consts::PI * rate * (at - (phrase * PHRASE) as f64)).sin()
}

fn speed(heard: &Heard, script: &Script, energy: f64, from: &End) -> Vec<f64> {
    let slow = mix(SLOW_CALM, SLOW_WILD, energy);
    let fast = mix(FAST_CALM, FAST_WILD, energy);
    let full = blur(&heard.full, 1.2, STEP);
    let mut speed: Vec<f64> = full
        .iter()
        .enumerate()
        .map(|(i, f)| {
            let t = i as f64 * STEP;
            let mut v = mix(slow, fast, f.powf(1.4));
            v *= 1.0 - HILL_SLOWER * hills(script, t);
            // Before a leap the train gathers speed, silence or not.
            let gathering = script.leap.map_or(0.0, |(up, _)| {
                fade(up - 5.0, up - 1.0, t) * (1.0 - fade(up + 3.0, up + 12.0, t))
            });
            v *= 1.0 - PLATEAU_SLOWER * hush(script, t) * (1.0 - gathering);
            v += (LEAP_PUSH + (fast - v).max(0.0)) * gathering;
            v
        })
        .collect();

    let push = mix(PUSH_CALM, PUSH_WILD, energy);
    slew(&mut speed, push);
    let mut speed = blur(&speed, 0.8, STEP);
    // Goes on from the speed before.
    let off = (from.speed - speed[0]).abs();
    let over = (1.6 * off / push).max(5.0);
    for (i, v) in speed.iter_mut().enumerate() {
        *v = mix(from.speed, *v, fade(0.0, over, i as f64 * STEP));
    }
    speed
}

fn grade(heard: &Heard, script: &Script, energy: f64, speed: &[f64]) -> Vec<f64> {
    let near = blur(&heard.full, NOW, STEP);
    let far = blur(&heard.full, AROUND, STEP);
    let steepest = mix(GRADE_CALM, GRADE_WILD, energy);
    let tilt = TILT * mix(0.25, 1.0, energy);
    let mut grade: Vec<f64> = (0..near.len())
        .map(|i| {
            let t = i as f64 * STEP;
            let mut g = -tilt * (near[i] - far[i]);
            // A flat song goes up and down all the same.
            let waves = WAVE * mix(0.25, 1.0, energy) * near[i];
            g -= waves * wave(&script.bars, script.bar, t);
            g += CLIMB * mix(0.4, 1.0, energy) * hush(script, t);
            steepest * (g / steepest + HILL * hills(script, t)).tanh()
        })
        .collect();

    let fastest = speed.iter().copied().fold(1.0, f64::max);
    slew(&mut grade, mix(HEAVE_CALM, HEAVE_WILD, energy) / fastest);
    let mut grade = blur(&grade, 0.4, STEP);
    // Level where the legs meet.
    let seconds = heard.seconds;
    for (i, g) in grade.iter_mut().enumerate() {
        let t = i as f64 * STEP;
        let edge = (seconds / 2.0).min(5.0);
        *g *= smooth_step(t / edge) * smooth_step((seconds - t) / edge);
    }
    grade
}

pub fn pace(heard: &Heard, script: &Script, energy: f64, from: &End) -> Pace {
    let speed = speed(heard, script, energy, from);
    let grade = grade(heard, script, energy, &speed);
    Pace { speed, grade }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_waves_differ_from_phrase_to_phrase_without_a_step() {
        let bars: Vec<f64> = (0..200).map(f64::from).collect();
        let at = |t: f64| wave(&bars, 1.0, t);
        let phrase = |n: usize| -> Vec<f64> {
            (0..PHRASE * 10)
                .map(|i| at((n * PHRASE) as f64 + i as f64 / 10.0))
                .collect()
        };
        for n in 0..SWELLS.len() - 1 {
            assert_ne!(phrase(n), phrase(n + 1), "phrase {n}");
        }
        for i in 1..1900 {
            let (a, b) = (at((i - 1) as f64 / 10.0), at(i as f64 / 10.0));
            assert!((a - b).abs() < 0.5, "a step at {i}: {a} to {b}");
        }
    }
}
