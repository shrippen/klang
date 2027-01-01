//! Made-up movements with the camera's pictures at 30, 15 and 10 a second: what a head does,
//! and what the music must make of it. No recording: tempos, turning points and noise vary.

use super::Follow;
use crate::turn::tests::turned;

/// What the camera gives at a time: the yaw seen, none for a head out of sight, and how sure.
type Seen = fn(f64) -> (Option<f32>, f32);

const RATES: [f64; 3] = [30.0, 15.0, 10.0];
/// Degrees of noise the camera adds to either side.
const NOISES: [f32; 3] = [0.1, 0.7, 1.5];
/// Seconds after a head is found again in which the music may still be behind.
const CATCH_UP_S: f64 = 0.3;

/// One look and what was heard of it.
pub(super) struct Look {
    pub(super) at: f64,
    pub(super) seen: Option<f32>,
    pub(super) heard: f32,
}

/// The same numbers from -1 to 1 at every run.
fn chance(picture: u32) -> f32 {
    let mut x = picture.wrapping_mul(2_654_435_761).wrapping_add(12_345);
    x ^= x >> 13;
    x = x.wrapping_mul(1_274_126_177);
    ((x >> 8) % 2001) as f32 / 1000.0 - 1.0
}

/// A follow with its front straight ahead, after looking there.
fn ahead() -> Follow {
    let mut follow = Follow::default();
    (0..60).for_each(|frame| {
        follow.step(f64::from(frame) / 30.0, Some(turned(0.0, 0.0, 0.0)));
    });
    follow
}

/// `seconds` of `seen` at `rate`, with `noise`, the computing taking 9 to 25 ms.
fn play(
    seen: impl Fn(f64) -> (Option<f32>, f32),
    rate: f64,
    noise: f32,
    seconds: f64,
) -> Vec<Look> {
    let mut follow = ahead();
    let pictures = (seconds * rate) as u32;
    (0..pictures)
        .map(|picture| {
            let at = f64::from(picture) / rate;
            let (yaw, sure) = seen(at);
            let yaw = yaw.map(|yaw| yaw + noise * chance(picture));
            let age = 0.017 + 0.008 * f64::from(chance(picture + 7000));
            let turn = yaw.map(|yaw| turned(yaw, 0.0, 0.0));
            let head = follow.step_aged(2.0 + at + age, age, turn, sure);
            Look {
                at,
                seen: yaw,
                heard: head.yaw.to_degrees(),
            }
        })
        .collect()
}

/// A smooth way from `from` to `to`, from `begin` on, in `over` seconds.
fn way(at: f64, begin: f64, over: f64, from: f32, to: f32) -> f32 {
    let part = ((at - begin) / over).clamp(0.0, 1.0);
    from + (to - from) * (part * part * part * (10.0 - 15.0 * part + 6.0 * part * part)) as f32
}

/// Through the turning points, each reached so many seconds after the one before.
fn through(at: f64, points: &[(f64, f32)]) -> f32 {
    let (mut begin, mut yaw) = (0.5, 0.0);
    for (over, to) in points {
        if at < begin + over {
            return way(at, begin, *over, yaw, *to);
        }
        (begin, yaw) = (begin + over, *to);
    }
    yaw
}

/// The largest lag after a head was found again for a while, and the furthest the music went
/// past what was seen in the last 0.3 s, and its largest step beyond the camera's own (none
/// of catching up, right after the head is found again).
pub(super) fn measure(looks: &[Look]) -> (f32, f32, f32) {
    let (mut lag, mut past, mut step, mut own) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
    let mut found = f64::MIN;
    let mut recent: Vec<(f64, f32)> = vec![(0.0, 0.0)];
    let mut before: Option<&Look> = None;
    for look in looks {
        if let Some(seen) = look.seen {
            if before.is_some_and(|before| before.seen.is_none()) {
                found = look.at;
            }
            if let Some(was) = before.and_then(|before| before.seen) {
                own = own.max((seen - was).abs());
            }
            if look.at - found >= CATCH_UP_S {
                lag = lag.max((seen - look.heard).abs());
            }
            recent.push((look.at, seen));
        }
        let last = recent[recent.len() - 1];
        recent.retain(|(at, _)| look.at - at <= CATCH_UP_S);
        if recent.is_empty() {
            recent.push(last);
        }
        let most = recent.iter().map(|(_, yaw)| *yaw).fold(f32::MIN, f32::max);
        let least = recent.iter().map(|(_, yaw)| *yaw).fold(f32::MAX, f32::min);
        past = past.max(look.heard - most).max(least - look.heard);
        if let Some(before) = before.filter(|_| look.at - found >= CATCH_UP_S) {
            step = step.max((look.heard - before.heard).abs());
        }
        before = Some(look);
    }
    (lag, past, step - own)
}

/// Movements of other tempos and turning points than any recorded.
fn movements() -> [(&'static str, Seen); 5] {
    [
        ("there and back", |at| {
            (
                Some(through(
                    at,
                    &[
                        (0.45, 40.0),
                        (0.55, 0.0),
                        (0.8, 0.0),
                        (0.4, -30.0),
                        (0.5, 0.0),
                    ],
                )),
                1.0,
            )
        }),
        ("to and fro", |at| {
            let points = [
                (0.35, 30.0),
                (0.6, -45.0),
                (0.55, 25.0),
                (0.65, -50.0),
                (0.45, 0.0),
            ];
            (Some(through(at, &points)), 1.0)
        }),
        ("slow and far", |at| {
            (
                Some(through(at, &[(1.6, -70.0), (0.9, -20.0), (0.7, -55.0)])),
                1.0,
            )
        }),
        // Out of sight beyond 42°, found again on the way back, and off to the other side.
        ("out of sight", |at| {
            let yaw = through(at, &[(0.6, 55.0), (0.7, -35.0), (0.5, 20.0)]);
            (Some(yaw).filter(|yaw| *yaw < 42.0), 1.0)
        }),
        ("out of sight left", |at| {
            let yaw = through(at, &[(0.5, -60.0), (0.6, 10.0)]);
            (Some(yaw).filter(|yaw| *yaw > -38.0), 1.0)
        }),
    ]
}

#[test]
fn a_moving_head_is_followed_at_every_rate_and_noise() {
    let mut missed = Vec::new();
    for (name, seen) in movements() {
        for rate in RATES {
            for noise in NOISES {
                let (lag, past, step) = measure(&play(seen, rate, noise, 5.0));
                // The noise comes on top of what is allowed, and twice between two looks.
                if lag > 10.0 + noise || past > 4.0 + noise || step > 2.0 + noise {
                    missed.push(format!(
                        "{name}, {rate} fps, {noise}°: behind {lag:.0}, past {past:.0}, step +{step:.0}"
                    ));
                }
            }
        }
    }
    assert!(
        missed.is_empty(),
        "{} missed: {:#?}",
        missed.len(),
        &missed[..missed.len().min(10)]
    );
}

/// At the edge of its view the camera flips between two angles, loses the head in between and
/// is not sure of itself.
#[test]
fn an_unsure_edge_does_not_step() {
    let seen: Seen = |at| {
        let picture = (at * 30.0).round() as u32;
        let rising = way(at, 0.5, 1.0, 0.0, 40.0);
        if at < 1.8 {
            return (Some(rising), if at < 1.5 { 1.0 } else { 0.7 });
        }
        match picture % 9 {
            0 | 1 | 5 => (None, 0.0),
            2..=4 => (Some(24.0), 0.8),
            _ => (Some(41.0), 0.65),
        }
    };
    let looks = play(seen, 30.0, 0.7, 5.0);
    let edge = looks.windows(2).filter(|pair| pair[0].at > 1.8);
    let step = edge
        .map(|pair| (pair[0].heard - pair[1].heard).abs())
        .fold(0.0, f32::max);
    assert!(step <= 4.0, "{step}° in one picture");
}

/// A hand before the face: the model sees the head far elsewhere for a few pictures, sure of
/// itself. Each jump is doubted at first, but the doubt ends after a few smooth looks: the
/// music follows in part.
#[test]
fn glitches_of_a_hand_move_the_music_in_part() {
    let seen: Seen = |at| {
        let jump: f32 = [(1.0, -20.0), (2.2, -8.0), (2.6, -27.0)]
            .iter()
            .map(|(begin, to)| match at - begin {
                part if (0.0..0.04).contains(&part) => *to,
                part if (0.04..0.2).contains(&part) => to * 0.7,
                _ => 0.0,
            })
            .sum();
        (Some(jump), 1.0)
    };
    let looks = play(seen, 30.0, 0.1, 4.0);
    let moved = looks.iter().map(|look| -look.heard).fold(0.0, f32::max);
    // Followed for a picture or two, not all of its 27°.
    assert!(moved < 22.0, "{moved}°");
}

/// The largest lag of a turn from straight ahead, with a picture each `1 / rate` seconds.
fn behind(turn: impl Fn(f64) -> f32, rate: f64, noise: f32) -> f32 {
    let seen = |at| (Some(turn(at)), 1.0);
    let looks = play(seen, rate, noise, 2.0);
    let lags = looks
        .iter()
        .map(|look| (turn(look.at) - look.heard).abs() - noise);
    lags.fold(0.0, f32::max)
}

/// Short and sharp turns speed up as fast as a head can: no jumps.
#[test]
fn a_sharp_turn_is_no_jump() {
    for rate in [15.0, 20.0, 30.0] {
        let lag = behind(|at| way(at, 0.5, 0.3, 0.0, 45.0), rate, 0.1);
        assert!(lag <= 10.0, "45° in 0.3 s, {rate} fps: {lag}° behind");
    }
    let to_and_fro = |at| through(at, &[(0.25, 20.0), (0.3, -20.0), (0.3, 20.0), (0.3, 0.0)]);
    for rate in [20.0, 30.0] {
        let lag = behind(to_and_fro, rate, 0.1);
        assert!(lag <= 10.0, "to and fro, {rate} fps: {lag}° behind");
    }

    // At full speed from rest, which no head does: taken for a jump, and soon followed again.
    let sine = |at: f64| {
        let time = (at - 0.5).clamp(0.0, 1.0);
        20.0 * (time * std::f64::consts::TAU * 2.0).sin() as f32
    };
    let lag = behind(sine, 30.0, 0.1);
    assert!(lag <= 15.0, "sine from rest: {lag}° behind");
}

/// A camera noisier than the one recorded, by 2° to either side.
#[test]
fn a_turn_seen_with_noise_does_not_hang() {
    for begin in [0.5, 0.51, 0.52, 0.53] {
        let lag = behind(|at| way(at, begin, 0.6, 0.0, 60.0), 30.0, 2.0);
        assert!(lag <= 10.0, "from {begin} s: {lag}° behind");
    }
}

/// The camera gives nothing for a moment, and the head is elsewhere then: there at once, and
/// no further.
#[test]
fn a_short_stall_does_not_overshoot() {
    for stall in [0.2, 0.3, 0.5] {
        let mut follow = ahead();
        let mut head = |at: f64, yaw: f32| {
            let turn = Some(turned(yaw, 0.0, 0.0));
            follow.step(at, turn).yaw.to_degrees()
        };
        (0..90).for_each(|frame| {
            head(2.0 + f64::from(frame) / 30.0, 38.0);
        });
        let least = (0..60)
            .map(|frame| head(5.0 + stall + f64::from(frame) / 30.0, 0.0))
            .fold(f32::MAX, f32::min);
        assert!(least > -4.0, "{stall} s: over to {least}°");
    }
}
