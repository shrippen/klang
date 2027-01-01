//! Made-up courses of songs, for the example `route` and the planner's tests.

use super::Course;

const PER_SECOND: usize = 10;
const BAR: f64 = 2.1;

/// A course whose level at each second is `level(t)`, a little restless.
fn course(seconds: usize, energy: f32, bars: bool, level: impl Fn(f32) -> f32) -> Course {
    let loud = (0..seconds * PER_SECOND)
        .map(|i| {
            let t = i as f32 / PER_SECOND as f32;
            let restless = 1.0 + 0.08 * (t * 7.3).sin() * (t * 1.9).sin();
            (level(t) * restless).clamp(0.0, 1.0)
        })
        .collect();
    let count = if bars {
        (seconds as f64 / BAR) as usize
    } else {
        0
    };
    Course {
        loud,
        bars: (0..count).map(|i| i as f64 * BAR).collect(),
        energy,
    }
}

/// From `a` to `b` between the seconds `from` and `to`.
fn ramp(t: f32, from: f32, to: f32) -> f32 {
    ((t - from) / (to - from)).clamp(0.0, 1.0)
}

pub fn all() -> Vec<(&'static str, Course)> {
    vec![
        ("calm", calm()),
        ("ballad", ballad()),
        ("flat", flat()),
        ("techno", techno()),
        ("classic", classic()),
        ("short", short()),
        ("silent", course(180, 0.5, false, |_| 0.0)),
        ("long", long()),
    ]
}

/// Soft all along, gently breathing.
fn calm() -> Course {
    course(260, 0.15, true, |t| 0.3 + 0.08 * (t / 17.0).sin())
}

/// Quiet verses, a silence, an outburst, and back.
fn ballad() -> Course {
    course(300, 0.4, true, |t| match t {
        t if t < 120.0 => 0.15 + 0.1 * ramp(t, 40.0, 120.0) + 0.05 * (t / 9.0).sin(),
        t if t < 160.0 => 0.6 + 0.3 * ramp(t, 120.0, 150.0),
        t if t < 172.0 => 0.02,
        t if t < 240.0 => 0.95,
        t => 0.9 - 0.85 * ramp(t, 240.0, 300.0),
    })
}

/// The same loudness from the first second to the last.
fn flat() -> Course {
    course(420, 0.6, true, |_| 0.8)
}

/// Blocks of 100 s with breakdowns and drops.
fn techno() -> Course {
    course(420, 1.0, true, |t| match t % 100.0 {
        p if p < 60.0 => 0.8 + 0.15 * ramp(p, 20.0, 60.0),
        p if p < 74.0 => 0.08,
        p if p < 82.0 => 0.15 + 0.5 * ramp(p, 74.0, 82.0),
        _ => 0.97,
    })
}

/// Long swells and true silences, no bars.
fn classic() -> Course {
    course(600, 0.7, false, |t| match t {
        t if (150.0..165.0).contains(&t) || (380.0..392.0).contains(&t) => 0.0,
        t => 0.05 + 0.9 * (t / 47.0).sin().powi(2) * ramp(t, 0.0, 200.0),
    })
}

fn short() -> Course {
    course(20, 0.8, true, |t| 0.3 + 0.6 * ramp(t, 5.0, 12.0))
}

fn long() -> Course {
    course(1200, 0.55, true, |t| 0.5 + 0.4 * (t / 61.0).sin())
}
