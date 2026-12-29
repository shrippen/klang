//! Another tempo at the same pitch: heard offline, like the rest.

use std::time::Duration;

use klang_dsp::{Hearing, Layout, Place, Position};

use super::*;
use crate::Command;
use crate::deck::{Decoding, Opener};
use crate::mix::{BLOCK, Mixer};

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

/// The largest step between two frames of the left channel of `out`, and the lowest
/// level a period reads.
fn smooth(out: &[f32]) -> (f32, f32) {
    let left: Vec<f32> = out.iter().step_by(2).copied().collect();
    let step = left
        .windows(2)
        .map(|w| (w[1] - w[0]).abs())
        .fold(0.0, f32::max);
    // The peak of each stretch of two periods: a fade to silence and back reads low.
    let lowest = left
        .as_chunks::<256>()
        .0
        .iter()
        .map(|c| c.iter().fold(0f32, |m, s| m.max(s.abs())))
        .fold(1.0, f32::min);
    (step, lowest)
}

/// Plays A, changes the tempo as `changes` says (after so many seconds, to what) and
/// checks that the tone has no step and no hole.
fn stays_whole(changes: &[(f64, f64)]) {
    let dir = tempfile::tempdir().unwrap();
    let engine = playing(dir.path(), 30, crate::NORMAL);
    let mut out = hear(&engine, 0.5);
    for &(seconds, tempo) in changes {
        engine.set_tempo(tempo);
        out.extend(hear(&engine, seconds));
    }
    // The start is the track's own.
    let (step, lowest) = smooth(&out[WHOLE * 2..]);
    assert!(step < MAX_STEP, "{changes:?}: a step of {step}");
    assert!(lowest > 0.15, "{changes:?}: a hole, down to {lowest}");
}

/// Tempi the changes from and to normal are tried with.
const CHANGES: [f64; 5] = [0.5, 0.95, 1.05, 1.5, 2.0];

#[test]
fn going_to_another_tempo_has_no_click() {
    for tempo in CHANGES {
        stays_whole(&[(0.5, tempo)]);
    }
}

#[test]
fn going_back_to_normal_has_no_click() {
    for tempo in CHANGES {
        stays_whole(&[(0.5, tempo), (0.5, crate::NORMAL)]);
    }
}

/// A key held or a button tapped quickly: a change every few blocks, and past normal.
#[test]
fn changes_in_quick_succession_have_no_click() {
    let steps = [
        0.9, 0.95, 1.0, 1.05, 1.1, 1.05, 1.0, 0.95, 1.5, 0.5, 2.0, 1.0, 1.05,
    ];
    let quick: Vec<(f64, f64)> = steps.iter().map(|&tempo| (0.03, tempo)).collect();
    stays_whole(&quick);
    let every_block: Vec<(f64, f64)> = steps.iter().map(|&tempo| (0.001, tempo)).collect();
    stays_whole(&every_block);
}

/// A song heard on headphones, width none, and then a voice to the listener's right.
fn voice_after(changes: &[f64]) -> Vec<f32> {
    let dir = tempfile::tempdir().unwrap();
    let a = tone_at(dir.path(), "a.wav", 1, A_HZ);
    let b = tone_at(dir.path(), "b.wav", 8, B_HZ);
    let mut config = Config {
        volume: 1.0,
        ..Config::default()
    };
    config.dsp.hearing = Hearing::Headphones;
    config.dsp.width = 0.0;
    let engine = Engine::offline(config, RATE);
    single(&engine, track(&a, "a"), 0.0);
    for &tempo in changes {
        engine.set_tempo(tempo);
        hear(&engine, 0.2);
    }
    hear(&engine, 2.0);

    let right = Source {
        place: Place::At(Position {
            x: 1.0,
            y: 0.0,
            z: 0.0,
        }),
        ..Source::new("b", track(&b, "b"))
    };
    sing(&engine, vec![right], 0.0);
    hear(&engine, 0.5)
}

/// Width and crossfeed pass the ears by again once the tempo is normal.
#[test]
fn after_normal_again_a_voice_keeps_its_place() {
    let out = voice_after(&[1.25, crate::NORMAL]);
    let left: Vec<f32> = out.iter().step_by(2).copied().collect();
    let right: Vec<f32> = out.iter().skip(1).step_by(2).copied().collect();
    let loud = |side: &[f32]| side[WHOLE * 4..].iter().fold(0f32, |m, s| m.max(s.abs()));
    let (left, right) = (loud(&left), loud(&right));
    assert!(left < right * 0.8, "left {left}, right {right}");
}

#[test]
fn a_voice_is_heard_at_another_tempo() {
    let dir = tempfile::tempdir().unwrap();
    let a = tone_at(dir.path(), "a.wav", 2, A_HZ);
    let mut config = Config {
        volume: 1.0,
        ..Config::default()
    };
    config.dsp.hearing = Hearing::Headphones;
    let engine = Engine::offline(config, RATE);
    engine.set_tempo(1.5);
    let right = Source {
        place: Place::At(Position {
            x: 1.0,
            y: 0.0,
            z: 0.0,
        }),
        ..Source::new("a", track(&a, "a"))
    };
    sing(&engine, vec![right], 0.0);
    let out = hear(&engine, 0.5);
    assert!(level(&out, A_HZ, 0.2) > THERE, "the ears are lost");
}

#[test]
fn a_cut_leaves_nothing_of_the_old_song() {
    for tempo in [0.5, 1.25, 2.0] {
        let dir = tempfile::tempdir().unwrap();
        let engine = playing(dir.path(), 8, tempo);
        hear(&engine, 0.5);
        engine.pause();
        hear(&engine, 0.2);

        let b = tone_at(dir.path(), "b.wav", 4, B_HZ);
        single(&engine, track(&b, "b"), 0.0);
        engine.resume();
        let out = hear(&engine, 0.5);
        for at in [0.0, 0.03, 0.06, 0.1] {
            let old = heard(&out, 2, A_HZ, (at * f64::from(RATE)) as usize, WHOLE);
            assert!(old < THERE, "{tempo}: the old song at {at}: {old}");
        }
    }
}

#[test]
fn a_stop_leaves_nothing_behind() {
    let dir = tempfile::tempdir().unwrap();
    let engine = playing(dir.path(), 8, 1.25);
    hear(&engine, 0.5);
    engine.stop();
    let out = hear(&engine, 0.5);
    let loudest = out[WHOLE * 2..].iter().fold(0f32, |m, s| m.max(s.abs()));
    assert!(loudest < 0.001, "still heard: {loudest}");
}

/// The player pauses on `Ended`: nothing may still be to come then.
#[test]
fn an_end_is_told_when_it_is_heard() {
    for tempo in [0.5, 1.25, 2.0] {
        let dir = tempfile::tempdir().unwrap();
        let engine = playing(dir.path(), 2, tempo);
        let mut out = Vec::new();
        let told = loop {
            out.extend(engine.render(BLOCK).expect("offline"));
            if events(&engine).contains(&Event::Ended { id: "a".into() }) {
                break (out.len() / 2) as f64 / f64::from(RATE);
            }
            assert!(out.len() < 20 * RATE as usize, "{tempo}: no end");
        };
        out.extend(hear(&engine, 0.5));
        let end = ends_at(&out);
        assert!(told > end - 0.02, "{tempo}: told at {told}, ends at {end}");
        assert!(
            told < end + 0.1,
            "{tempo}: told late at {told}, ends at {end}"
        );
    }
}

/// Tries of each timed measure.
const TRIES: usize = 3;

/// Blocks of silence before music is heard, decks decoding in the pool at the speed of
/// time.
fn silence(mixer: &mut Mixer) -> usize {
    let block = Duration::from_secs_f64(BLOCK as f64 / f64::from(RATE));
    let mut silent = 0;
    loop {
        let quiet = mixer.render(|_| ()).iter().all(|s| s.abs() < 0.01);
        std::thread::sleep(block);
        if !quiet {
            return silent;
        }
        silent += 1;
        assert!(silent < 200, "never heard");
    }
}

/// The silence after a start and after a seek at `tempo`, in blocks.
fn gaps(path: &Path, tempo: f64) -> (usize, usize) {
    let (events, _told) = crossbeam_channel::unbounded::<Event>();
    let opener = Opener {
        rate: RATE,
        decoding: Decoding::Pool,
    };
    let config = Config {
        volume: 1.0,
        ..Config::default()
    };
    let mut mixer = Mixer::new(opener, Layout::Stereo, &config, events);
    let _ = mixer.handle(Command::Tempo(tempo));
    let _ = mixer.handle(Command::Set(Scene {
        sources: vec![Source::new("a", track(path, "a"))],
        glide_s: 0.0,
    }));
    let start = silence(&mut mixer);
    for _ in 0..40 {
        let _ = mixer.render(|_| ());
        std::thread::sleep(Duration::from_millis(11));
    }
    let _ = mixer.handle(Command::Seek(10.0));
    // What the filters still hold of before the seek.
    for _ in 0..2 {
        let _ = mixer.render(|_| ());
        std::thread::sleep(Duration::from_millis(11));
    }
    (start, silence(&mut mixer))
}

/// The quickest of a few tries: a busy machine slows any one of them.
fn best_gaps(path: &Path, tempo: f64) -> (usize, usize) {
    (0..TRIES)
        .map(|_| gaps(path, tempo))
        .fold((usize::MAX, usize::MAX), |best, (start, seek)| {
            (best.0.min(start), best.1.min(seek))
        })
}

/// Priming takes 0.2 s of the song at once, more than a deck just opened has.
#[test]
fn from_the_pool_a_start_and_a_seek_are_as_quick_as_at_normal() {
    let dir = tempfile::tempdir().unwrap();
    let a = tone_at(dir.path(), "a.wav", 20, A_HZ);
    let normal = best_gaps(&a, crate::NORMAL);
    // Three blocks: 32 ms.
    let most = 3;
    for tempo in [0.5, 1.25, 2.0] {
        let (start, seek) = best_gaps(&a, tempo);
        assert!(
            start <= normal.0 + most,
            "{tempo}: start {start} {normal:?}"
        );
        assert!(seek <= normal.1 + most, "{tempo}: seek {seek} {normal:?}");
    }
}
