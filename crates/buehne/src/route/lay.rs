//! Lays speed, slope and heading out over the map: positions, posts and events.

use glam::{DVec3, dvec3};

use super::curve::{blur, mix, sample};
use super::pace::{GRADE_CALM, GRADE_WILD, Pace};
use super::script::{Scene, Script};
use super::turns::Turns;
use super::{End, Event, Form, Kind, Leg, POST_APART, Post, RATE, SEAM, STEP, fade};

const G: f64 = 9.81;
/// The bank is this share of what would press one straight into the seat.
const LEAN: f64 = 1.1;
/// The most bank, radians, of a calm and a wild song.
pub const BANK_CALM: f64 = 0.08;
pub const BANK_WILD: f64 = 1.0;
/// Seconds a flight takes to begin and to end, and to pull out after it.
const LIFT: f64 = 0.25;
const PULL_OUT: f64 = 2.6;
/// The pull toward the wished height: slope for each metre off, and at most.
const PULL: f64 = 0.003;
const PULL_MOST: f64 = 0.09;
/// Metres above the ride's ground level the train climbs to before a leap and before a
/// great turn.
const LEAP_HEIGHT: f64 = 260.0;
const TURN_HEIGHT: f64 = 35.0;

/// The height the ride is drawn to at `t`.
fn wished(script: &Script, energy: f64, t: f64) -> f64 {
    let mut want = 0.0;
    // All the song up to the leap is one long climb.
    if let Some((up, _)) = script.leap {
        let climbed = fade(0.0, up - 8.0, t) * (1.0 - fade(up, up + 60.0, t));
        want += LEAP_HEIGHT * mix(0.5, 1.0, energy) * climbed;
    }
    for (scene, from, to) in &script.scenes {
        if matches!(scene, Scene::Turn(_)) {
            let up = fade(from - 20.0, from - 2.0, t) * (1.0 - fade(from - 1.0, to + 10.0, t));
            want += TURN_HEIGHT * energy * up;
        }
    }
    want
}

/// The slope through the leap and the pull out of it.
struct Flight {
    from: f64,
    to: f64,
    /// Vertical speed in the air, and the slope left of it at the landing.
    up: f64,
    fall: f64,
}

impl Flight {
    /// The slope at `t`, where the ground would have it at `ground`.
    fn slope(&mut self, t: f64, v: f64, ground: f64) -> f64 {
        if t < self.from {
            self.up = ground * v;
            return ground;
        }
        if t < self.to {
            let weight =
                fade(self.from, self.from + LIFT, t) * (1.0 - fade(self.to - LIFT, self.to, t));
            self.up -= G * weight * STEP;
            self.fall = self.up / v;
            return self.fall;
        }
        if t < self.to + PULL_OUT {
            return mix(self.fall, ground, fade(self.to, self.to + PULL_OUT, t));
        }
        ground
    }
}

/// Height and slope over time, the leap in it.
fn height(script: &Script, pace: &Pace, energy: f64, y: f64) -> (Vec<f64>, Vec<f64>) {
    let most = mix(GRADE_CALM, GRADE_WILD, energy);
    let pull_most = PULL_MOST.min(most / 2.0);
    let seconds = (pace.speed.len() - 1) as f64 * STEP;
    let (mut heights, mut slopes) = (Vec::new(), Vec::new());
    let mut y = y;
    let mut flight = script.leap.map(|(from, to)| Flight {
        from,
        to,
        up: 0.0,
        fall: 0.0,
    });
    for (i, (v, grade)) in pace.speed.iter().zip(&pace.grade).enumerate() {
        let t = i as f64 * STEP;
        let pull = pull_most * (PULL * (wished(script, energy, t) - y) / pull_most).tanh();
        let edge = fade(0.0, 6.0, t) * (1.0 - fade(seconds - 6.0, seconds, t));
        // The two together stay within the song's steepest.
        let ground = most * ((grade + pull * edge) / most).tanh();
        let slope = flight.as_mut().map_or(ground, |f| f.slope(t, *v, ground));
        y += slope * v * STEP;
        heights.push(y);
        slopes.push(slope);
    }
    (heights, slopes)
}

/// The land's shape over time, going over from section to section.
fn forms(script: &Script, count: usize, from: &End) -> Vec<[f32; 5]> {
    let mut parts: [Vec<f64>; 5] = Default::default();
    let mut i = 0;
    for n in 0..count {
        let t = n as f64 * STEP;
        while i + 1 < script.sections.len() && script.sections[i].to <= t {
            i += 1;
        }
        let form = script.sections.get(i).map_or(from.form, |s| s.form);
        for (part, value) in parts.iter_mut().zip(form.list()) {
            part.push(f64::from(value));
        }
    }
    let parts = parts.map(|p| blur(&p, 0.45, STEP));
    (0..count)
        .map(|n| {
            let form = Form::of(std::array::from_fn(|k| parts[k][n] as f32));
            let share = fade(0.0, SEAM, n as f64 * STEP) as f32;
            from.form.toward(form, share).list()
        })
        .collect()
}

/// A post every `POST_APART` metres of the whole ride.
fn posts(at: &[DVec3], heading: &[f64], odo: &[f64], forms: &[[f32; 5]]) -> Vec<Post> {
    let mut out = Vec::new();
    let mut next = (odo[0] / POST_APART).ceil();
    for (i, pair) in odo.windows(2).enumerate() {
        while next * POST_APART < pair[1] {
            let u = (next * POST_APART - pair[0]) / (pair[1] - pair[0]);
            let x = i as f64 + u;
            let form =
                std::array::from_fn(|k| forms[i][k] + (forms[i + 1][k] - forms[i][k]) * u as f32);
            out.push(Post {
                at: sample(at, x),
                heading: sample(heading, x) as f32,
                t: (x * STEP) as f32,
                form: Form::of(form),
            });
            next += 1.0;
        }
    }
    out
}

/// The script's scenes with their places.
fn events(script: &Script, at: &[DVec3], heading: &[f64]) -> Vec<Event> {
    let turn = |from: f64, to: f64, nth: u32| {
        let (a, b) = (from * RATE, to * RATE);
        let middle = (a + b) / 2.0;
        let along: f64 = (a as usize..b as usize)
            .map(|i| at[i].distance(at[i + 1]))
            .sum();
        let swung = (sample(heading, b) - sample(heading, a)).abs().max(0.3);
        let radius = along / swung;
        let head = sample(heading, middle);
        let left = dvec3(head.sin(), 0.0, -head.cos());
        Kind::Turn {
            centre: sample(at, middle) + left * radius,
            radius: radius as f32,
            nth,
        }
    };
    script
        .scenes
        .iter()
        .map(|&(scene, from, to)| {
            let kind = match scene {
                Scene::Gorge => Kind::Gorge,
                Scene::Turn(nth) => turn(from, to, nth),
                Scene::Plateau => Kind::Plateau,
                Scene::Leap => Kind::Leap,
                Scene::Lookout => Kind::Lookout,
                Scene::Tunnel => Kind::Tunnel,
                Scene::Bridge => Kind::Bridge,
            };
            Event { kind, from, to }
        })
        .collect()
}

pub fn lay(script: &Script, pace: &Pace, turns: &Turns, energy: f64, from: &End) -> Leg {
    let count = pace.speed.len();
    let bank_most = mix(BANK_CALM, BANK_WILD, energy);
    let (heights, slopes) = height(script, pace, energy, from.at.y);

    let mut at = Vec::with_capacity(count);
    let (mut heading, mut bank, mut odo) = (Vec::new(), Vec::new(), Vec::new());
    let (mut place, mut gone) = (from.at, from.odo);
    let mut before = None;
    for i in 0..count {
        let t = i as f64 * STEP;
        let (off, rate) = turns.at(t);
        let (head, v) = (from.axis + off, pace.speed[i]);
        // Simpson over the step: the speed is near enough straight in it.
        if let Some(old) = before {
            let middle = from.axis + turns.at(t - STEP / 2.0).0;
            let dir = |h: f64| dvec3(h.cos(), 0.0, h.sin());
            let flat = (dir(old) * pace.speed[i - 1]
                + dir(middle) * 2.0 * (pace.speed[i - 1] + v)
                + dir(head) * v)
                * (STEP / 6.0);
            place += flat;
            gone += (pace.speed[i - 1] + v) / 2.0 * STEP;
        }
        before = Some(head);
        place.y = heights[i];
        at.push(place);
        heading.push(head);
        odo.push(gone);
        let lean = (LEAN * v * rate / G).atan();
        bank.push(bank_most * (lean / bank_most).tanh());
    }

    let forms = forms(script, count, from);
    let posts = posts(&at, &heading, &odo, &forms);
    let events = events(script, &at, &heading);
    let end = End {
        at: at[count - 1],
        axis: from.axis,
        heading: heading[count - 1],
        speed: pace.speed[count - 1],
        odo: gone,
        form: Form::of(forms[count - 1]),
    };
    Leg {
        at,
        heading,
        pitch: slopes.iter().map(|s| s.atan()).collect(),
        bank,
        speed: pace.speed.clone(),
        seconds: (count - 1) as f64 * STEP,
        posts,
        events,
        end,
    }
}
