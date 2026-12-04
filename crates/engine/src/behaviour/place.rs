//! Where a source sounds and its own effects, heard offline.

use klang_dsp::{Place, Position, Strip};

use super::*;
use crate::scene::{Scene, Source};
use crate::testwav::heard;

/// `path` alone in a scene, from `place`, through `strip`.
fn one(path: &Path, place: Place, strip: Strip) -> Scene {
    Scene {
        sources: vec![Source {
            place,
            strip,
            ..Source::new("a", track(path, "a"))
        }],
        glide_s: 0.0,
    }
}

fn at(x: f32, y: f32) -> Place {
    Place::At(Position { x, y, z: 0.0 })
}

/// The tone's level in the left and the right channel, from `seconds` on.
fn sides(out: &[f32], hz: f32, seconds: f64) -> [f32; 2] {
    let from = frames(seconds);
    [
        heard(out, 2, hz, from, WHOLE),
        heard(&out[1..], 2, hz, from, WHOLE),
    ]
}

#[test]
fn a_source_to_the_right_is_heard_right() {
    let dir = crate::testwav::dir("right");
    let a = tone_at(&dir, "a", 2, A_HZ);
    let engine = engine();
    engine.set(one(&a, at(1.0, 0.0), Strip::default()));
    let out = render(&engine, 0.5);
    let _ = std::fs::remove_dir_all(dir);

    let [left, right] = sides(&out, A_HZ, 0.3);
    assert!(right > THERE, "not heard: {right}");
    assert!(left < right / 50.0, "left {left}, right {right}");
}

#[test]
fn four_metres_away_is_a_quarter_as_loud() {
    let dir = crate::testwav::dir("far");
    let a = tone_at(&dir, "a", 2, A_HZ);
    let near = engine();
    near.set(one(&a, at(0.0, 1.0), Strip::default()));
    let far = engine();
    far.set(one(&a, at(0.0, 4.0), Strip::default()));
    let (near, far) = (render(&near, 0.5), render(&far, 0.5));
    let _ = std::fs::remove_dir_all(dir);

    let ratio = sides(&far, A_HZ, 0.3)[0] / sides(&near, A_HZ, 0.3)[0];
    assert!((ratio - 0.25).abs() < 0.02, "{ratio}");
}

#[test]
fn a_source_moved_across_glides_without_a_click() {
    let dir = crate::testwav::dir("move");
    let a = tone_at(&dir, "a", 2, A_HZ);
    let engine = engine();
    engine.set(one(&a, at(-1.0, 0.0), Strip::default()));
    let before = render(&engine, 0.2);
    engine.set(one(&a, at(1.0, 0.0), Strip::default()));
    let after = render(&engine, 0.1);
    let _ = std::fs::remove_dir_all(dir);

    // A sine moves at most 2π·f/rate of its amplitude per frame; a jump moves far more.
    let left: Vec<f32> = before.iter().chain(&after).step_by(2).copied().collect();
    let amplitude = left[..before.len() / 2]
        .iter()
        .fold(0.0f32, |peak, x| peak.max(x.abs()));
    let step = std::f32::consts::TAU * A_HZ / crate::testwav::RATE as f32 * amplitude;
    let jump = left
        .windows(2)
        .map(|pair| (pair[1] - pair[0]).abs())
        .fold(0.0f32, f32::max);
    assert!(jump < step * 1.5, "a jump of {jump} (a sine moves {step})");
    assert!(sides(&after, A_HZ, 0.05)[0] < THERE, "still on the left");
}

#[test]
fn a_low_pass_on_a_source_takes_its_highs() {
    let dir = crate::testwav::dir("strip");
    let high = tone_at(&dir, "a", 2, 4000.0);
    let plain = engine();
    plain.set(one(&high, Place::Flat, Strip::default()));
    let muffled = engine();
    let strip = Strip {
        lowpass_hz: Some(300.0),
        ..Strip::default()
    };
    muffled.set(one(&high, Place::Flat, strip));
    let (plain, muffled) = (render(&plain, 0.5), render(&muffled, 0.5));
    let _ = std::fs::remove_dir_all(dir);

    let ratio = sides(&muffled, 4000.0, 0.3)[0] / sides(&plain, 4000.0, 0.3)[0];
    assert!(ratio < 0.02, "{ratio}");
}
