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

/// The largest step between two left samples, against the most a sine of `hz` at the
/// amplitude of `amplitude_from` moves per frame: above 1.5 is a click.
fn clicks(out: &[f32], hz: f32, amplitude_from: &[f32]) -> f32 {
    let left: Vec<f32> = out.iter().step_by(2).copied().collect();
    let amplitude = amplitude_from
        .iter()
        .step_by(2)
        .fold(0.0f32, |peak, x| peak.max(x.abs()));
    let step = std::f32::consts::TAU * hz / crate::testwav::RATE as f32 * amplitude;
    let jump = left
        .windows(2)
        .map(|pair| (pair[1] - pair[0]).abs())
        .fold(0.0f32, f32::max);
    jump / step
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

    let whole = [before.as_slice(), &after].concat();
    let click = clicks(&whole, A_HZ, &before);
    assert!(click < 1.5, "a jump {click} times what a sine moves");
    assert!(sides(&after, A_HZ, 0.05)[0] < THERE, "still on the left");
}

#[test]
fn a_move_cut_short_by_a_trigger_still_glides() {
    let dir = crate::testwav::dir("move-cut");
    let a = tone_at(&dir, "a", 2, A_HZ);
    let b = tone_at(&dir, "b", 2, B_HZ);
    let engine = engine();
    engine.set(one(&a, at(-1.0, 0.0), Strip::default()));
    let before = render(&engine, 0.2);

    // b begins four frames into the next block: the move's first segment is four frames.
    let at_s = (before.len() / 2 + 4) as f64 / f64::from(crate::testwav::RATE);
    let mut moved = one(&a, at(1.0, 0.0), Strip::default());
    moved.sources.push(Source {
        gain: 0.01,
        begin: crate::scene::Begin::At {
            source: "a".into(),
            at_s,
        },
        ..Source::new("b", track(&b, "b"))
    });
    engine.set(moved);
    let after = render(&engine, 0.1);
    let _ = std::fs::remove_dir_all(dir);

    let whole = [before.as_slice(), &after].concat();
    let click = clicks(&whole, A_HZ, &before);
    assert!(click < 1.5, "a jump {click} times what a sine moves");
}

#[test]
fn a_flat_source_put_at_a_point_glides_there() {
    let dir = crate::testwav::dir("flat-to-point");
    let a = tone_at(&dir, "a", 2, A_HZ);
    let engine = engine();
    engine.set(one(&a, Place::Flat, Strip::default()));
    let before = render(&engine, 0.2);
    engine.set(one(&a, at(1.0, 0.0), Strip::default()));
    let after = render(&engine, 0.1);
    let _ = std::fs::remove_dir_all(dir);

    let whole = [before.as_slice(), &after].concat();
    let click = clicks(&whole, A_HZ, &before);
    assert!(click < 1.5, "a jump {click} times what a sine moves");
    assert!(sides(&after, A_HZ, 0.05)[0] < THERE, "still on the left");
}

#[test]
fn a_strip_holds_from_the_first_frame() {
    let dir = crate::testwav::dir("strip-first");
    let high = tone_at(&dir, "a", 2, 4000.0);
    let plain = engine();
    plain.set(one(&high, Place::Flat, Strip::default()));
    let muffled = engine();
    let strip = Strip {
        lowpass_hz: Some(300.0),
        ..Strip::default()
    };
    muffled.set(one(&high, Place::Flat, strip));
    let (plain, muffled) = (render(&plain, 0.1), render(&muffled, 0.1));
    let _ = std::fs::remove_dir_all(dir);

    // The first 10 ms: forty periods of 4 kHz.
    let first = |out: &[f32]| heard(out, 2, 4000.0, 0, 480);
    let ratio = first(&muffled) / first(&plain);
    assert!(ratio < 0.05, "the first 10 ms let through {ratio}");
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

#[test]
fn a_strip_put_on_a_sounding_source_glides_in() {
    let dir = crate::testwav::dir("strip-later");
    let a = tone_at(&dir, "a", 2, A_HZ);
    let engine = engine();
    engine.set(one(&a, Place::Flat, Strip::default()));
    let before = render(&engine, 0.2);
    let strip = Strip {
        lowpass_hz: Some(300.0),
        ..Strip::default()
    };
    engine.set(one(&a, Place::Flat, strip));
    let after = render(&engine, 0.1);
    let _ = std::fs::remove_dir_all(dir);

    let whole = [before.as_slice(), &after].concat();
    let click = clicks(&whole, A_HZ, &before);
    assert!(click < 1.5, "a jump {click} times what a sine moves");
}

/// An offline engine that hears points on headphones.
fn on_headphones() -> Engine {
    let mut config = Config {
        volume: 1.0,
        ..Config::default()
    };
    config.dsp.hearing = klang_dsp::Hearing::Headphones;
    Engine::offline(config, crate::testwav::RATE)
}

#[test]
fn on_headphones_a_point_to_the_right_is_heard_with_both_ears() {
    let dir = crate::testwav::dir("ears-right");
    let a = tone_at(&dir, "a", 2, A_HZ);
    let engine = on_headphones();
    engine.set(one(&a, at(1.0, 0.0), Strip::default()));
    let out = render(&engine, 0.5);
    let _ = std::fs::remove_dir_all(dir);

    let [left, right] = sides(&out, A_HZ, 0.3);
    assert!(right > THERE, "not heard: {right}");
    // At 440 Hz the head shadows little: a few dB.
    assert!(left < right * 0.8, "left {left}, right {right}");
    // Binaural, not a hard pan: the far ear hears it too, later and darker.
    assert!(left > right / 50.0, "left {left}, right {right}");
}

#[test]
fn on_headphones_a_point_ahead_is_even() {
    let dir = crate::testwav::dir("ears-ahead");
    let a = tone_at(&dir, "a", 2, A_HZ);
    let engine = on_headphones();
    engine.set(one(&a, at(0.0, 2.0), Strip::default()));
    let out = render(&engine, 0.5);
    let _ = std::fs::remove_dir_all(dir);

    let [left, right] = sides(&out, A_HZ, 0.3);
    assert!(left > THERE / 2.0, "not heard: {left}");
    assert!(
        (left - right).abs() < left * 0.1,
        "left {left}, right {right}"
    );
}

#[test]
fn on_headphones_a_move_glides_without_a_click() {
    let dir = crate::testwav::dir("ears-move");
    let a = tone_at(&dir, "a", 2, A_HZ);
    let engine = on_headphones();
    engine.set(one(&a, at(-1.0, 0.0), Strip::default()));
    let before = render(&engine, 0.2);
    engine.set(one(&a, at(1.0, 0.0), Strip::default()));
    let after = render(&engine, 0.1);
    let _ = std::fs::remove_dir_all(dir);

    let whole = [before.as_slice(), &after].concat();
    let click = clicks(&whole, A_HZ, &before);
    assert!(click < 1.5, "a jump {click} times what a sine moves");
}

#[test]
fn on_headphones_a_flat_source_is_as_on_speakers() {
    let dir = crate::testwav::dir("ears-flat");
    let a = tone_at(&dir, "a", 2, A_HZ);
    let speakers = engine();
    speakers.set(one(&a, Place::Flat, Strip::default()));
    let headphones = on_headphones();
    headphones.set(one(&a, Place::Flat, Strip::default()));
    let (speakers, headphones) = (render(&speakers, 0.3), render(&headphones, 0.3));
    let _ = std::fs::remove_dir_all(dir);

    assert_eq!(speakers, headphones);
}

#[test]
fn the_status_says_whether_points_can_be_heard_binaurally() {
    // Whatever is chosen: it is the device's rate that decides. Known from the start,
    // before anything is rendered.
    let binaural = |rate| Engine::offline(Config::default(), rate).status().binaural;
    assert!(binaural(48_000));
    // Steam Audio has no HRTF at 96 kHz: headphones would be heard on speakers.
    assert!(!binaural(96_000));
}

#[test]
fn on_headphones_width_zero_leaves_a_point_where_it_is() {
    let dir = crate::testwav::dir("ears-width");
    let a = tone_at(&dir, "a", 2, A_HZ);
    let mut config = Config {
        volume: 1.0,
        ..Config::default()
    };
    config.dsp.hearing = klang_dsp::Hearing::Headphones;
    config.dsp.width = 0.0;
    let engine = Engine::offline(config, crate::testwav::RATE);
    engine.set(one(&a, at(1.0, 0.0), Strip::default()));
    let out = render(&engine, 0.5);
    let _ = std::fs::remove_dir_all(dir);

    // Width 0 makes the flat mix mono; the ears join after it and keep their difference.
    let [left, right] = sides(&out, A_HZ, 0.3);
    assert!(left < right * 0.8, "left {left}, right {right}");
}

#[test]
fn a_waiting_source_moved_and_filtered_begins_as_set() {
    let dir = crate::testwav::dir("waiting-moved");
    let a = tone_at(&dir, "a", 2, A_HZ);
    let b = tone_at(&dir, "b", 2, B_HZ);
    let engine = engine();
    let scene = |place, strip| Scene {
        sources: vec![
            Source::new("a", track(&a, "a")),
            Source {
                begin: crate::scene::Begin::At {
                    source: "a".into(),
                    at_s: 0.3,
                },
                place,
                strip,
                ..Source::new("b", track(&b, "b"))
            },
        ],
        glide_s: 0.0,
    };

    // b waits on the left, unfiltered; before it begins, it is moved right behind a wall.
    engine.set(scene(at(-1.0, 0.0), Strip::default()));
    let mut out = render(&engine, 0.1);
    let wall = Strip {
        lowpass_hz: Some(100.0),
        ..Strip::default()
    };
    engine.set(scene(at(1.0, 0.0), wall));
    out.extend(render(&engine, 0.4));

    // The same b set there from the start.
    let set = super::engine();
    set.set(scene(at(1.0, 0.0), wall));
    let wanted = render(&set, 0.5);
    let _ = std::fs::remove_dir_all(dir);

    // Its first 10 ms, left and right, as if it had always been there.
    for side in 0..2 {
        let first = |out: &[f32]| heard(&out[side..], 2, B_HZ, frames(0.3), frames(0.01));
        let (got, want) = (first(&out), first(&wanted));
        assert!(
            (got - want).abs() < 1e-3,
            "side {side}: {got}, set from the start {want}"
        );
    }
}

#[test]
fn a_place_or_strip_that_is_no_number_is_heard_flat_and_unfiltered() {
    let dir = crate::testwav::dir("not-a-number");
    let a = tone_at(&dir, "a", 2, A_HZ);
    let engine = engine();
    let broken = Strip {
        lowpass_hz: Some(f32::NAN),
        bass_db: f32::INFINITY,
        ..Strip::default()
    };
    engine.set(one(&a, at(f32::NAN, 0.0), broken));
    let out = render(&engine, 0.5);
    let flat = super::engine();
    flat.set(one(&a, Place::Flat, Strip::default()));
    let wanted = render(&flat, 0.5);
    let _ = std::fs::remove_dir_all(dir);

    assert!(out.iter().all(|x| x.is_finite()), "the mix is no number");
    assert_eq!(sides(&out, A_HZ, 0.3), sides(&wanted, A_HZ, 0.3));
}

/// A looping voice at gain 1 from `place`, through `strip`.
fn loud(path: &Path, id: &str, place: Place, strip: Strip) -> Source {
    Source {
        place,
        strip,
        ..voice(path, id, 1.0)
    }
}

/// What the voices report as heard, by id, after rendering `seconds` in blocks of `block`.
fn reported(engine: &Engine, seconds: f64, block: usize) -> Vec<(String, f32)> {
    for _ in 0..frames(seconds) / block {
        engine.render(block).expect("an offline engine renders");
    }
    let voices = engine.status().voices;
    voices
        .into_iter()
        .map(|(id, _, heard)| (id, heard))
        .collect()
}

#[test]
fn voices_report_how_loud_they_sound() {
    let dir = crate::testwav::dir("heardvoices");
    let a = tone_at(&dir, "a", 3, A_HZ);
    let b = tone_at(&dir, "b", 3, B_HZ);
    let c = tone_at(&dir, "c", 3, A_HZ);
    let walled = Strip {
        lowpass_hz: Some(60.0),
        ..Strip::default()
    };
    let engine = engine();

    sing(
        &engine,
        vec![
            loud(&a, "near", Place::Flat, Strip::default()),
            loud(&b, "far", at(0.0, 16.0), Strip::default()),
            loud(&c, "walled", Place::Flat, walled),
        ],
        0.0,
    );
    let heard = reported(&engine, 1.0, 128);
    let _ = std::fs::remove_dir_all(dir);

    let of = |id: &str| heard.iter().find(|(name, _)| name == id).unwrap().1;
    assert!(of("near") > 0.2, "{heard:?}");
    assert!(of("far") < of("near") / 8.0, "{heard:?}");
    assert!(of("walled") < of("near") / 8.0, "{heard:?}");
}
