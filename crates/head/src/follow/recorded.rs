//! The recording of a real head through the filter, with all its looks and with every second
//! and third, as a camera of 15 or 10 pictures a second would give them.

use super::Follow;
use super::motion::{Look, measure};
use crate::record::tests::sections;
use crate::turn::tests::turned;

const RECORDING: &str = include_str!("../../fixtures/aufnahme.yaml");

/// The head of the recording turning so many times as far, and taking so many times as long.
#[derive(Clone, Copy)]
struct Scale {
    angles: f32,
    times: f64,
}

const RECORDED: Scale = Scale {
    angles: 1.0,
    times: 1.0,
};

/// The sections of the recording with what was heard of them, looking at every `every`th.
fn played(every: usize) -> Vec<(String, Vec<Look>)> {
    scaled(every, RECORDED)
}

fn scaled(every: usize, scale: Scale) -> Vec<(String, Vec<Look>)> {
    let mut follow = Follow::default();
    let mut count = 0;
    sections(RECORDING)
        .into_iter()
        .map(|(name, looks)| {
            let looks = looks
                .into_iter()
                .filter(|_| {
                    count += 1;
                    count % every == 0
                })
                .map(|look| {
                    let turn = look.camera.map(|angles| {
                        let [y, p, r] = angles.map(|angle| angle * scale.angles);
                        turned(y, p, r)
                    });
                    let age = (look.done - look.taken) * scale.times;
                    let head = follow.step_aged(look.done * scale.times, age, turn, look.sure);
                    let measured = follow.measured().map(|head| head.yaw.to_degrees());
                    Look {
                        at: look.taken * scale.times,
                        seen: measured,
                        heard: head.yaw.to_degrees(),
                    }
                })
                .collect();
            (name, looks)
        })
        .collect()
}

/// What a section has to keep, in degrees of yaw: how far behind the measured angle, past it,
/// and each step beyond the measure's own.
struct Goal {
    every: usize,
    section: &'static str,
    behind: f32,
    past: f32,
    step: f32,
}

const FAST: [&str; 5] = ["rechts", "links", "schnell-rechts", "hin-und-her", "musik"];

/// 10° behind, 4° past, 2° a step. The one exception: `musik` begins with spikes of a few
/// pictures like those of a hand, which are damped on purpose.
fn goals() -> impl Iterator<Item = Goal> {
    (1..=3).flat_map(|every| {
        FAST.map(|section| Goal {
            every,
            section,
            behind: if section == "musik" { 13.0 } else { 10.0 },
            past: 4.0,
            step: 2.0,
        })
    })
}

fn section<'a>(played: &'a [(String, Vec<Look>)], name: &str) -> &'a [Look] {
    let found = played.iter().find(|(section, _)| section == name);
    &found.unwrap_or_else(|| panic!("no section {name}")).1
}

#[test]
fn a_real_head_is_followed() {
    let mut missed = Vec::new();
    for goal in goals() {
        let played = played(goal.every);
        let (behind, past, step) = measure(section(&played, goal.section));
        if behind > goal.behind || past > goal.past || step > goal.step {
            missed.push(format!(
                "{} every {}: behind {behind:.1}, past {past:.1}, step +{step:.1}",
                goal.section, goal.every
            ));
        }
    }
    assert!(missed.is_empty(), "{missed:#?}");
}

#[test]
fn a_real_head_at_rest_is_calm() {
    for every in 1..=3 {
        let played = played(every);
        let (behind, past, step) = measure(section(&played, "geradeaus"));
        assert!(
            behind < 1.0 && past < 1.0 && step < 0.5,
            "{behind} {past} {step}"
        );
    }
}

/// The model sees a head far elsewhere for a few pictures when a hand is before the face. The
/// music may go after it, but not far, and is back with the measure half a second later.
#[test]
fn a_real_hand_is_soon_forgotten() {
    for (every, most) in [(1, 31.0), (2, 31.0), (3, 26.0)] {
        let played = played(every);
        let hand = section(&played, "hand");
        let moved = hand.iter().map(|look| -look.heard).fold(0.0, f32::max);
        assert!(moved <= most, "every {every}: {moved}°");

        // Further than 8° to the left only the hand is seen.
        let mut outlier = f64::MIN;
        for look in hand {
            let Some(seen) = look.seen else {
                continue;
            };
            if seen < -8.0 {
                outlier = look.at;
                continue;
            }
            let off = (seen - look.heard).abs();
            assert!(
                look.at - outlier < 0.5 || off <= 5.0,
                "every {every}: {off}° off at {}",
                look.at
            );
        }
    }
}

/// The longest time without a break the music is more than `most` degrees off the measure.
fn longest_off(looks: &[Look], most: f32) -> f64 {
    let (mut off, mut longest) = (0.0, 0.0f64);
    for pair in looks.windows(2) {
        match pair[1].seen {
            Some(seen) if (seen - pair[1].heard).abs() > most => off += pair[1].at - pair[0].at,
            _ => off = 0.0,
        }
        longest = longest.max(off);
    }
    longest
}

/// No limit may fit this one recording only: a head that turns 15 % less or more far, or in
/// 15 % less or more time, is followed too.
#[test]
fn a_real_head_scaled_is_followed() {
    let mut missed = Vec::new();
    for angles in [0.85, 1.0, 1.15] {
        for times in [0.85, 1.0, 1.15] {
            let played = scaled(1, Scale { angles, times });
            for name in ["schnell-rechts", "hin-und-her", "musik"] {
                let looks = section(&played, name);
                let (behind, ..) = measure(looks);
                let long = longest_off(looks, 10.0);
                if behind > 15.0 || long > 0.3 {
                    missed.push(format!(
                        "{name}, angles {angles}, times {times}: {behind:.0}°, {long:.2} s"
                    ));
                }
            }
        }
    }
    assert!(missed.is_empty(), "{missed:#?}");
}

/// Far right the camera flips between two angles and loses the head in between. A picture of
/// 33 ms moves the music by 6.5° at most, once, as it catches up; with fewer pictures the jumps
/// are fewer to know by.
#[test]
fn a_real_edge_does_not_step() {
    for (every, most) in [(1, 6.5), (2, 13.0), (3, 17.5)] {
        let played = played(every);
        let mut seen = 0.0;
        let mut step = 0.0f32;
        for pair in section(&played, "rechts").windows(2) {
            seen = pair[1].seen.unwrap_or(seen);
            if seen > 20.0 {
                step = step.max((pair[1].heard - pair[0].heard).abs());
            }
        }
        assert!(step <= most, "every {every}: {step}°");
    }
}
