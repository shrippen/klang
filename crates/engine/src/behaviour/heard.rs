//! The position told is the one heard, with a ring and a device between: a click in the file
//! is found in the output, and `latency` frames after it was rendered the position says
//! the click's second.

use super::*;
use crate::testwav::clicks;

/// How far the position told may lie from the sample heard.
const NEAR_S: f64 = 0.01;
/// Frames the engine renders at once.
const BLOCK: usize = 512;
/// The latency of the tests: more than the ring holds ahead and a Bluetooth headset.
const LATENCY: usize = 14_400;
/// A sample this loud belongs to a click.
const CLICK: f32 = 0.1;

/// The second of the output, from frame `from` on, its loudest click frame lies at.
fn click_at(out: &[f32], from: usize) -> usize {
    let frames: Vec<f32> = out
        .as_chunks::<2>()
        .0
        .iter()
        .map(|[left, right]| left.abs().max(right.abs()))
        .collect();
    let first = from
        + frames[from..]
            .iter()
            .position(|level| *level > CLICK)
            .expect("a click");
    let last = (first + super::frames(0.01)).min(frames.len());
    (first..last)
        .max_by(|a, b| frames[*a].total_cmp(&frames[*b]))
        .expect("a peak")
}

/// Renders `frames` frames, block by block.
fn run(engine: &Engine, frames: usize) -> Vec<f32> {
    engine.render(frames).expect("offline")
}

/// Renders on until the frame `heard` of the output reaches the ear `latency` frames after
/// it: the position then, and how many seconds past `heard` that is.
fn position_at(engine: &Engine, rendered: usize, heard: usize, latency: usize) -> (f64, f64) {
    let total = (heard + latency).div_ceil(BLOCK) * BLOCK;
    run(engine, total - rendered);
    let past = (total - latency - heard) as f64 / f64::from(RATE);
    (engine.status().position_s, past)
}

/// What an engine set up by `start` tells when the first click after `from` frames of its
/// output is heard: off the click's second `at_s` by this much.
fn off_at_click(start: impl Fn() -> (Engine, usize), from: usize, at_s: f64, tempo: f64) -> f64 {
    let (engine, rendered) = start();
    let mut out = vec![0.0; rendered * 2];
    out.extend(run(&engine, frames(3.0)));
    let click = click_at(&out, from);

    let (engine, rendered) = start();
    engine.set_latency(LATENCY);
    let (position, past) = position_at(&engine, rendered, click, LATENCY);
    position - (at_s + past * tempo)
}

fn assert_near(off: f64) {
    assert!(off.abs() < NEAR_S, "off by {off} s");
}

#[test]
fn the_position_is_the_one_heard_at_every_tempo() {
    let dir = tempfile::tempdir().unwrap();
    let a = clicks(dir.path(), "a", 4, 0, &[1.0]);
    for tempo in [1.0, 0.8, 1.25] {
        let start = || {
            let engine = engine();
            engine.set_tempo(tempo);
            solo(&engine, track(&a, "a"));
            (engine, 0)
        };
        assert_near(off_at_click(start, 0, 1.0, tempo));
    }
}

#[test]
fn after_a_seek_it_stands_at_the_target_until_that_is_heard() {
    const TARGET_S: f64 = 2.0;
    let dir = tempfile::tempdir().unwrap();
    let a = clicks(dir.path(), "a", 4, 0, &[2.5]);
    let sought = || {
        let engine = engine();
        solo(&engine, track(&a, "a"));
        run(&engine, 40 * BLOCK);
        engine.seek(TARGET_S);
        (engine, 40 * BLOCK)
    };
    assert_near(off_at_click(sought, 40 * BLOCK, 2.5, 1.0));

    let (engine, _) = sought();
    engine.set_latency(LATENCY);
    for _ in 0..LATENCY / BLOCK {
        run(&engine, BLOCK);
        assert_eq!(engine.status().position_s, TARGET_S);
    }
}

#[test]
fn a_pause_lets_what_is_under_way_be_heard_out() {
    let dir = tempfile::tempdir().unwrap();
    let a = tone_at(dir.path(), "a", 3, A_HZ);
    let engine = engine();
    solo(&engine, track(&a, "a"));
    engine.set_latency(LATENCY);
    run(&engine, frames(1.0));
    let playing = engine.status().position_s;

    engine.pause();
    run(&engine, frames(1.0));
    let paused = engine.status().position_s;

    // All that was rendered has been heard: the fade ends about where rendering stopped.
    let rendered = 1.0 + 0.02;
    assert!((paused - rendered).abs() < 0.02, "at {paused}");
    assert!(playing < paused, "{playing} then {paused}");
}

#[test]
fn a_gapless_song_is_at_its_start_until_it_is_heard() {
    let dir = tempfile::tempdir().unwrap();
    let a = tone_at(dir.path(), "a", 1, A_HZ);
    let b = clicks(dir.path(), "b", 3, 0, &[0.5]);
    let start = || {
        let engine = engine();
        let mut lineup = solo(&engine, track(&a, "a"));
        follow(&engine, &mut lineup, track(&b, "b"), Join::Gapless);
        (engine, 0)
    };
    // Past the tone of the first song.
    assert_near(off_at_click(start, frames(1.2), 0.5, 1.0));

    let (engine, _) = start();
    engine.set_latency(LATENCY);
    run(&engine, frames(1.1));
    let status = engine.status();
    assert_eq!(status.playing.as_deref(), Some("b"));
    assert_eq!(status.position_s, 0.0);
}

#[test]
fn in_a_mix_it_is_the_one_heard() {
    let dir = tempfile::tempdir().unwrap();
    let a = tone_at(dir.path(), "a", 2, A_HZ);
    let b = clicks(dir.path(), "b", 4, 1, &[1.5]);
    let start = || {
        let engine = engine();
        let mut lineup = solo(&engine, track(&a, "a"));
        follow(&engine, &mut lineup, track(&b, "b"), Join::Crossfade(1.0));
        (engine, 0)
    };
    // B begins at 1 s: its click is 2.5 s into the output, past A.
    assert_near(off_at_click(start, frames(2.2), 1.5, 1.0));
}

#[test]
fn the_position_never_goes_back() {
    let dir = tempfile::tempdir().unwrap();
    let a = tone_at(dir.path(), "a", 4, A_HZ);
    let engine = engine();
    solo(&engine, track(&a, "a"));
    engine.set_latency(BLOCK);

    let mut last = 0.0;
    for block in 0..300 {
        match block {
            // A slower device, another tempo, a pause and back.
            40 => engine.set_latency(LATENCY),
            80 => engine.set_tempo(1.25),
            120 => engine.set_tempo(0.8),
            160 => engine.pause(),
            220 => engine.resume(),
            _ => {}
        }
        run(&engine, BLOCK);
        let now = engine.status().position_s;
        assert!(now >= last, "block {block}: {last} to {now}");
        last = now;
    }
}

/// What is under way was rendered at the tempo of then, not at the one set since.
#[test]
fn another_tempo_does_not_throw_the_position() {
    /// What a block may move it beyond the faster tempo's share: the stretcher's settling.
    const PLAY_S: f64 = 0.03;
    let dir = tempfile::tempdir().unwrap();
    let a = tone_at(dir.path(), "a", 8, A_HZ);
    let block_s = BLOCK as f64 / f64::from(RATE);
    for (from, to) in [(1.25, 0.8), (2.0, 0.5), (0.5, 2.0)] {
        let engine = engine();
        engine.set_tempo(from);
        solo(&engine, track(&a, "a"));
        engine.set_latency(LATENCY);
        run(&engine, frames(1.0));

        engine.set_tempo(to);
        let start = engine.status().position_s;
        let mut last = start;
        for _ in 0..LATENCY / BLOCK {
            run(&engine, BLOCK);
            let now = engine.status().position_s;
            let most = block_s * f64::max(from, to) + PLAY_S;
            assert!(now - last <= most, "{from} to {to}: {last} to {now}");
            last = now;
        }
        // Still on its way: what was rendered at the old tempo.
        let way_s = (LATENCY / BLOCK * BLOCK) as f64 / f64::from(RATE);
        let gone = last - start - way_s * from;
        assert!(gone.abs() < 0.1, "{from} to {to}: off by {gone}");
    }
}
