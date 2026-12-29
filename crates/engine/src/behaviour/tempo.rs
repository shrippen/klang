//! Another tempo at the same pitch: heard offline, like the rest.

use super::*;

/// Seconds the level and pitch are read over.
const READING: f64 = 0.2;

/// Renders `seconds` of output.
fn hear(engine: &Engine, seconds: f64) -> Vec<f32> {
    engine
        .render((seconds * f64::from(RATE)) as usize)
        .expect("offline")
}

fn level(out: &[f32], hz: f32, at_s: f64) -> f32 {
    let frames = (READING * f64::from(RATE)) as usize;
    heard(out, 2, hz, (at_s * f64::from(RATE)) as usize, frames)
}

/// Seconds of output until the tone is gone for good.
fn ends_at(out: &[f32]) -> f64 {
    let last = out.iter().rposition(|s| s.abs() > THERE).expect("a tone");
    (last / 2) as f64 / f64::from(RATE)
}

/// An engine playing `seconds` of A at `tempo`.
fn playing(dir: &Path, seconds: u32, tempo: f64) -> Engine {
    let a = tone_at(dir, "a.wav", seconds, A_HZ);
    let engine = engine();
    engine.set_tempo(tempo);
    single(&engine, track(&a, "a"), 0.0);
    engine
}

#[test]
fn normal_tempo_is_the_music_bit_for_bit() {
    let dir = tempfile::tempdir().unwrap();
    let untouched = {
        let a = tone_at(dir.path(), "a.wav", 2, A_HZ);
        let engine = engine();
        single(&engine, track(&a, "a"), 0.0);
        hear(&engine, 1.0)
    };
    let engine = playing(dir.path(), 2, 1.5);
    engine.set_tempo(crate::NORMAL);
    assert_eq!(hear(&engine, 1.0), untouched);
}

#[test]
fn another_tempo_keeps_the_pitch_and_changes_the_length() {
    let dir = tempfile::tempdir().unwrap();
    for tempo in [0.5, 0.75, 1.25, 1.5, 2.0] {
        let engine = playing(dir.path(), 3, tempo);
        let out = hear(&engine, 3.0 / tempo + 0.5);

        let middle = 1.5 / tempo;
        assert!(level(&out, A_HZ, middle) > 0.2, "{tempo}: the pitch");
        let bent = A_HZ * tempo as f32;
        assert!(level(&out, bent, middle) < THERE, "{tempo}: a turntable");
        let end = ends_at(&out);
        assert!((end - 3.0 / tempo).abs() < 0.08, "{tempo}: ends at {end}");
    }
}

#[test]
fn a_start_is_not_late() {
    let dir = tempfile::tempdir().unwrap();
    let engine = playing(dir.path(), 2, 1.25);
    let out = hear(&engine, 0.5);
    let first = heard(&out, 2, A_HZ, 0, WHOLE);
    assert!(first > 0.15, "the first 50 ms read {first}");
}

#[test]
fn the_position_is_of_what_is_heard() {
    let dir = tempfile::tempdir().unwrap();
    for tempo in [0.5, 1.5, 2.0] {
        let engine = playing(dir.path(), 8, tempo);
        let out = hear(&engine, 2.0);
        let rendered = (out.len() / 2) as f64 / f64::from(RATE);
        // What is rendered has not passed the chain's lookahead: a few milliseconds.
        let off = engine.status().position_s - rendered * tempo;
        assert!(off.abs() < 0.02, "{tempo}: off by {off}");
    }
}

#[test]
fn a_seek_is_told_and_heard_from_there() {
    let dir = tempfile::tempdir().unwrap();
    let a = tone_then_silence(dir.path(), "a.wav", 4, 4);
    let engine = engine();
    engine.set_tempo(1.5);
    single(&engine, track(&a, "a"), 0.0);
    hear(&engine, 0.5);

    engine.seek(3.7);
    let out = hear(&engine, 0.5);

    // 0.3 s of tone are left: 0.2 s at this tempo.
    let end = ends_at(&out);
    assert!((end - 0.2).abs() < 0.06, "the tone ends at {end}");
    let rendered = (out.len() / 2) as f64 / f64::from(RATE);
    let off = engine.status().position_s - (3.7 + rendered * 1.5);
    assert!(off.abs() < 0.02, "off by {off}");
}

#[test]
fn a_gapless_seam_stays_whole() {
    let dir = tempfile::tempdir().unwrap();
    let a = tone_at(dir.path(), "a.wav", 2, A_HZ);
    // The same tone going on: two seconds of it end on a whole period.
    let b = tone_from(dir.path(), "b.wav", 2, A_HZ, 2 * RATE);
    for tempo in [0.75, 1.25] {
        let engine = engine();
        engine.set_tempo(tempo);
        let first = Source::new("a", track(&a, "a"));
        let then = Source {
            begin: Begin::AfterEnd("a".into()),
            ..Source::new("b", track(&b, "b"))
        };
        sing(&engine, vec![first, then], 0.0);
        let out = hear(&engine, 3.5 / tempo);

        let seam = (2.0 / tempo * f64::from(RATE)) as usize;
        let around = &out[(seam - WHOLE * 3) * 2..(seam + WHOLE * 3) * 2];
        let left: Vec<f32> = around.iter().step_by(2).copied().collect();
        let steepest = left
            .windows(2)
            .map(|w| (w[1] - w[0]).abs())
            .fold(0.0, f32::max);
        assert!(steepest < MAX_STEP, "{tempo}: a click of {steepest}");
        for from in (0..left.len() - WHOLE).step_by(WHOLE / 4) {
            let read = heard(around, 2, A_HZ, from, WHOLE);
            assert!(read > 0.2, "{tempo}: a dip to {read} at {from}");
        }
    }
}

#[test]
fn a_begin_counts_in_the_tracks_seconds() {
    let dir = tempfile::tempdir().unwrap();
    let a = tone_at(dir.path(), "a.wav", 4, A_HZ);
    let b = tone_at(dir.path(), "b.wav", 4, B_HZ);
    let engine = engine();
    engine.set_tempo(2.0);
    let first = Source::new("a", track(&a, "a"));
    let then = Source {
        begin: Begin::At {
            source: "a".into(),
            at_s: 2.0,
        },
        ..Source::new("b", track(&b, "b"))
    };
    sing(&engine, vec![first, then], 0.0);
    let out = hear(&engine, 1.6);

    assert!(level(&out, B_HZ, 0.7) < THERE, "early");
    assert!(level(&out, B_HZ, 1.1) > 0.2, "not at 1 s");
}

#[test]
fn back_to_normal_plays_on_from_what_was_heard() {
    let dir = tempfile::tempdir().unwrap();
    let a = tone_then_silence(dir.path(), "a.wav", 2, 2);
    let engine = engine();
    engine.set_tempo(1.5);
    single(&engine, track(&a, "a"), 0.0);
    hear(&engine, 1.0);
    let at = engine.status().position_s;

    engine.set_tempo(crate::NORMAL);
    let out = hear(&engine, 1.0);

    // Nothing skipped, nothing heard twice: the tone ends as far on as it was from here.
    let end = ends_at(&out);
    assert!(
        (end - (2.0 - at)).abs() < 0.02,
        "from {at} it ends after {end}"
    );
    let rendered = (out.len() / 2) as f64 / f64::from(RATE);
    let off = engine.status().position_s - (at + rendered);
    assert!(off.abs() < 0.02, "off by {off}");
}

#[test]
fn another_rate_keeps_the_tempo() {
    let dir = tempfile::tempdir().unwrap();
    let engine = playing(dir.path(), 8, 1.5);
    hear(&engine, 0.5);
    let before = engine.status().position_s;
    engine.move_to(44_100);
    engine.render(44_100).expect("offline");
    let on = engine.status().position_s - before;
    // The held 0.2 s of the old rate are lost.
    assert!((1.4..1.8).contains(&on), "moved on by {on}");
}
