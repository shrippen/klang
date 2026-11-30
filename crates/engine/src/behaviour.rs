//! What the engine does, heard offline: each track a tone of its own pitch, the rendered
//! output measured per pitch. No device, no timing: the same result on every run.

use std::path::Path;

use klang_dsp::Plan;

use crate::testwav::{RATE, heard, tone_at};
use crate::{Config, Engine, Event, Track, Transition, Voice};

const A_HZ: f32 = 440.0;
const B_HZ: f32 = 660.0;
/// Frames one level reading spans: about 21 ms.
const WINDOW: usize = 1024;
/// A pitch counts as there above this amplitude (a full tone reads about 0.25).
const THERE: f32 = 0.05;
/// Frames the onset search moves by.
const STEP: usize = 32;

fn engine() -> Engine {
    let config = Config {
        volume: 1.0,
        ..Config::default()
    };
    Engine::offline(config, RATE)
}

fn track(path: &Path, id: &str) -> Track {
    Track {
        id: id.into(),
        path: path.into(),
        gain_db: 0.0,
        length_s: None,
    }
}

fn frames(seconds: f64) -> usize {
    (seconds * f64::from(RATE)) as usize
}

/// The amplitude of `hz` in a window starting at `seconds`.
fn at(out: &[f32], hz: f32, seconds: f64) -> f32 {
    heard(out, 2, hz, frames(seconds), WINDOW)
}

/// The first window start from which `hz` is there, searched from `from`. The window
/// shifts every onset alike, so differences between onsets are exact to `STEP`.
fn onset(out: &[f32], hz: f32, from: usize) -> Option<usize> {
    let last = (out.len() / 2).saturating_sub(WINDOW);
    (from..last)
        .step_by(STEP)
        .find(|&frame| heard(out, 2, hz, frame, WINDOW) > THERE)
}

/// The loudest sample of the left channel in `frames` frames from `from`.
fn peak(out: &[f32], from: usize, frames: usize) -> f32 {
    out[from * 2..(from + frames) * 2]
        .iter()
        .step_by(2)
        .fold(0.0, |peak: f32, sample| peak.max(sample.abs()))
}

fn events(engine: &Engine) -> Vec<Event> {
    engine.events().try_iter().collect()
}

#[test]
fn a_played_track_is_heard_and_reported() {
    let dir = crate::testwav::dir("heard");
    let a = tone_at(&dir, "a", 2, A_HZ);
    let engine = engine();

    engine.play(track(&a, "a"));
    let out = engine.render(frames(0.5));
    let _ = std::fs::remove_dir_all(dir);

    assert!(at(&out, A_HZ, 0.2) > THERE, "silence");
    // A neighbouring pitch leaks a little into the reading; far below a real tone.
    assert!(
        at(&out, B_HZ, 0.2) < THERE / 2.0,
        "a pitch that is not there"
    );
    assert_eq!(events(&engine), vec![Event::Started { id: "a".into() }]);
}

#[test]
fn a_gapless_track_follows_the_last_frame() {
    let dir = crate::testwav::dir("gapless");
    let a = tone_at(&dir, "a", 1, A_HZ);
    let b = tone_at(&dir, "b", 2, B_HZ);
    let engine = engine();

    engine.play(track(&a, "a"));
    engine.queue(track(&b, "b"), Transition::Gapless);
    let out = engine.render(frames(1.5));
    let _ = std::fs::remove_dir_all(dir);

    // No stretch of `STEP` frames without sound from the first one to well after A's end.
    let first = out
        .chunks(2)
        .position(|frame| frame[0] != 0.0)
        .expect("silence");
    let gap = (first..frames(1.4))
        .step_by(STEP)
        .find(|&frame| peak(&out, frame, STEP) < THERE * 2.0);
    assert_eq!(gap, None, "a gap at frame {gap:?}");
    assert!(at(&out, A_HZ, 1.2) < THERE, "A plays on");
    assert!(at(&out, B_HZ, 1.2) > THERE, "B never came");
}

#[test]
fn a_crossfade_takes_one_down_while_the_other_comes_up() {
    let dir = crate::testwav::dir("crossfade");
    let a = tone_at(&dir, "a", 3, A_HZ);
    let b = tone_at(&dir, "b", 3, B_HZ);
    let engine = engine();

    engine.play(track(&a, "a"));
    engine.queue(track(&b, "b"), Transition::Crossfade(1.0));
    let out = engine.render(frames(3.5));
    let _ = std::fs::remove_dir_all(dir);

    let full = at(&out, A_HZ, 1.0);
    assert!(at(&out, B_HZ, 1.0) < THERE, "B before the fade");
    // Halfway, equal power: both near 0.7 of full.
    let (half_a, half_b) = (at(&out, A_HZ, 2.5), at(&out, B_HZ, 2.5));
    assert!(
        (half_a / full - 0.7).abs() < 0.15,
        "A halfway at {}",
        half_a / full
    );
    assert!(
        (half_b / full - 0.7).abs() < 0.15,
        "B halfway at {}",
        half_b / full
    );
    assert!(at(&out, A_HZ, 3.2) < THERE, "A after the fade");
    assert!(at(&out, B_HZ, 3.2) / full > 0.9, "B after the fade");
}

#[test]
fn a_plan_starts_where_it_names() {
    let dir = crate::testwav::dir("plan");
    let a = tone_at(&dir, "a", 3, A_HZ);
    let b = tone_at(&dir, "b", 3, B_HZ);
    let engine = engine();

    let mut plan = Plan::crossfade(3.0, 0.5);
    plan.start = 1.25;
    engine.play(track(&a, "a"));
    engine.queue(track(&b, "b"), Transition::Plan(plan));
    let out = engine.render(frames(2.5));
    let _ = std::fs::remove_dir_all(dir);

    let start = out
        .chunks(2)
        .position(|frame| frame[0] != 0.0)
        .expect("silence");
    let enters = onset(&out, B_HZ, start).expect("B never entered");
    // The reading window runs ahead of the fade; both shift B's onset a little.
    let off = enters.abs_diff(start + frames(1.25));
    // The fade rises from silence: B is there a little after the plan's start.
    assert!(off <= frames(0.05), "B entered {off} frames off the plan");
    let kinds: Vec<_> = events(&engine)
        .into_iter()
        .filter(|event| matches!(event, Event::Mixing { .. }))
        .collect();
    assert_eq!(
        kinds,
        vec![Event::Mixing {
            from: "a".into(),
            to: "b".into()
        }]
    );
}

#[test]
fn voices_glide_to_their_levels() {
    let dir = crate::testwav::dir("voices");
    let a = tone_at(&dir, "a", 3, A_HZ);
    let b = tone_at(&dir, "b", 3, B_HZ);
    let engine = engine();

    let voice = |path: &Path, id: &str, gain: f32| Voice {
        track: track(path, id),
        gain,
        start_s: 0.0,
    };
    engine.voices(vec![voice(&a, "a", 1.0), voice(&b, "b", 0.5)], 0.1);
    let out = engine.render(frames(1.0));
    let _ = std::fs::remove_dir_all(dir);

    let ratio = at(&out, B_HZ, 0.8) / at(&out, A_HZ, 0.8);
    assert!((ratio - 0.5).abs() < 0.05, "B to A at {ratio}");
    let levels = engine.status().voices;
    assert_eq!(levels.len(), 2, "{levels:?}");
}

#[test]
fn a_pause_fades_out_and_a_resume_fades_back() {
    let dir = crate::testwav::dir("pause");
    let a = tone_at(&dir, "a", 3, A_HZ);
    let engine = engine();

    engine.play(track(&a, "a"));
    let before = engine.render(frames(0.5));
    engine.pause();
    let paused = engine.render(frames(0.2));
    engine.resume();
    let after = engine.render(frames(0.3));
    let _ = std::fs::remove_dir_all(dir);

    let full = at(&before, A_HZ, 0.3);
    // The ramp lasts 20 ms; after that only silence.
    let tail = &paused[frames(0.05) * 2..];
    assert!(tail.iter().all(|s| *s == 0.0), "sound while paused");
    assert!(!engine.status().paused);
    assert!(at(&after, A_HZ, 0.1) / full > 0.9, "no sound after resume");
}

#[test]
fn a_seek_moves_where_the_track_plays() {
    let dir = crate::testwav::dir("seek");
    let a = tone_at(&dir, "a", 3, A_HZ);
    let engine = engine();

    engine.play(track(&a, "a"));
    let _ = engine.render(frames(0.2));
    engine.seek(2.0);
    let _ = engine.render(frames(0.1));
    let _ = std::fs::remove_dir_all(dir);

    let position = engine.status().position_s;
    assert!((position - 2.1).abs() < 0.03, "at {position}");
}

#[test]
fn a_track_that_will_not_play_is_reported_and_idle_follows() {
    let dir = crate::testwav::dir("unplayable");
    let broken = dir.join("broken.wav");
    std::fs::write(&broken, b"not audio").unwrap();
    let engine = engine();

    engine.play(track(&broken, "x"));
    let _ = engine.render(frames(0.1));
    let _ = std::fs::remove_dir_all(dir);

    let seen = events(&engine);
    assert!(
        seen.iter()
            .any(|event| matches!(event, Event::Failed { id, .. } if id == "x")),
        "{seen:?}"
    );
    assert_eq!(seen.last(), Some(&Event::Idle));
}
