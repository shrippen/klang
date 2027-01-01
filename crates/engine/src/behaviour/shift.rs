//! A song moved by a semitone for a mix, apart from its tempo, and back to its own pitch
//! after it, heard offline.
//!
//! ```text
//!  B's pitch  2^(1/12) ━━━━━━━╲__
//!                                 ╲__
//!  1                                 ╲━━━━  (past the stretcher again)
//!                     mix     back
//! ```

use klang_dsp::WayBack;

use super::pitch::{CENTS, mixing, off_cents, plan, smooth};
use super::*;

/// The mix: A's second it starts at, B's entry, and how long it is.
const MIX: (f64, f64, f64) = (1.0, 0.0, 2.0);
/// Seconds into B the way back begins and takes.
const BEGIN_S: f64 = 2.0;
const LENGTH_S: f64 = 4.0;

fn semitones(by: f64) -> f64 {
    2f64.powf(by / 12.0)
}

/// The way back of a pitch moved `by` semitones.
fn moved(by: f64) -> WayBack {
    WayBack {
        from: semitones(by) as f32,
        begin_s: BEGIN_S,
        length_s: LENGTH_S,
        ease_s: 1.0,
    }
}

/// A into B, B moved `by`, its tempo `tempo` in the plan and A silent; the tempo control at
/// `all`.
fn shifted(dir: &Path, by: f64, tempo: f64, all: f64) -> Engine {
    let a = tone_at(dir, "a", 8, B_HZ);
    let b = tone_at(dir, "b", 30, A_HZ);
    let mut mix = plan(MIX, |_| 1.0, |_| tempo);
    mix.outgoing.volume.fill(0.0);
    mix.incoming.volume.fill(1.0);
    let engine = engine();
    let mut lineup = mixing(&engine, &a, &b, mix);
    lineup.last_mut().expect("b").pitch_back = Some(moved(by));
    engine.set_tempo(all);
    sing(&engine, lineup, 0.0);
    engine
}

/// How far, in cents, `out` is off B's tone moved `by` around the second `at`.
fn off(out: &[f32], by: f64, at: f64) -> f64 {
    let hz = (f64::from(A_HZ) * semitones(by)) as f32;
    off_cents(out, hz, at - 0.2, at + 0.2)
}

/// The second of the output at which B has been heard for `b` of its own seconds: it
/// begins at the mix's start, and the tempo control stretches all of it.
fn heard_at(b: f64, all: f64) -> f64 {
    (MIX.0 + b) / all
}

#[test]
fn a_moved_song_is_heard_moved_then_at_its_own_pitch() {
    let dir = tempfile::tempdir().unwrap();
    // Up and down; with its own tempo bent by the plan and everything by the control.
    for (by, tempo, all) in [
        (1.0, 1.0, 1.0),
        (-1.0, 1.0, 1.0),
        (1.0, 1.06, 1.0),
        (-1.0, 0.94, 1.25),
    ] {
        let engine = shifted(dir.path(), by, tempo, all);

        let mut out = render(&engine, heard_at(1.0, all));
        let signal = engine.status().signal.expect("a signal");
        // Its tempo is another only where the plan bends it or the control does.
        let retimed = tempo != 1.0 || all != 1.0;
        let told = (signal.pitched, signal.stretched);
        assert_eq!(told, (true, retimed), "{by}, {tempo}, {all}, in the mix");
        out.extend(render(&engine, heard_at(10.0, all) - heard_at(1.0, all)));
        assert!(!engine.status().signal.expect("a signal").pitched);

        let back = moved(by);
        for (b, what) in [
            (1.0, "in the mix"),
            (BEGIN_S + LENGTH_S / 2.0, "on the way"),
        ] {
            let by = 12.0 * back.speed(b).log2();
            let cents = off(&out, by, heard_at(b, all));
            assert!(
                cents.abs() < 2.0 * CENTS,
                "{by}, {tempo}, {all}, {what}: {cents} cents off {by}"
            );
        }
        let cents = off(&out, 0.0, heard_at(8.5, all));
        assert!(
            cents.abs() < CENTS,
            "{by}, {tempo}, {all}, after: {cents} cents off"
        );
        // Only the tempo control still holds a stretcher.
        if all == 1.0 {
            assert!(
                !engine.status().signal.expect("a signal").stretched,
                "{by}, {tempo}"
            );
        }
    }
}

#[test]
fn a_moved_song_goes_back_without_a_click() {
    let dir = tempfile::tempdir().unwrap();
    for by in [1.0, -1.0] {
        let engine = shifted(dir.path(), by, 1.0, 1.0);

        let out = render(&engine, 9.0);

        let (step, lowest) = smooth(&out, MIX.0 + 0.1, 8.9);
        assert!(step < MAX_STEP, "{by}: a step of {step}");
        assert!(lowest > 0.15, "{by}: a hole, down to {lowest}");
    }
}

/// Pause, another rate and the tempo control on the way: the pitch goes on where it was.
/// A seek jumps to the song at its own.
#[test]
fn commands_on_the_way_leave_the_pitch_on_its_way() {
    const OTHER: u32 = 44_100;
    let dir = tempfile::tempdir().unwrap();
    let engine = shifted(dir.path(), 1.0, 1.0, 1.0);
    render(&engine, 1.5);
    engine.pause();
    render(&engine, 1.0);
    engine.resume();
    engine.move_to(OTHER);
    engine.move_to(RATE);
    let held = render(&engine, 1.0);
    assert!(
        off(&held, 1.0, 0.6).abs() < 2.0 * CENTS,
        "{} cents",
        off(&held, 1.0, 0.6)
    );

    engine.seek(10.0);
    let sought = render(&engine, 1.0);

    assert!(
        off(&sought, 0.0, 0.6).abs() < CENTS,
        "{} cents",
        off(&sought, 0.0, 0.6)
    );
    assert!(!engine.status().signal.expect("a signal").stretched);
}

/// A song after a moved one without a gap is not touched: its file, bit for bit.
#[test]
fn a_gapless_follower_of_a_moved_song_is_the_file_bit_for_bit() {
    let dir = tempfile::tempdir().unwrap();
    let a = tone_at(dir.path(), "a", 3, B_HZ);
    let b = tone_at(dir.path(), "b", 3, A_HZ);
    let alone = {
        let engine = engine();
        solo(&engine, track(&b, "b"));
        render(&engine, 2.0)
    };
    let first = Source {
        pitch_back: Some(moved(1.0)),
        ..Source::new("a", track(&a, "a"))
    };
    let then = Source {
        begin: Begin::AfterEnd("a".into()),
        ..Source::new("b", track(&b, "b"))
    };
    let engine = engine();
    sing(&engine, vec![first, then], 0.0);

    let out = render(&engine, 5.5);

    // Past the chain's lookahead, the seam of which holds the end of the first.
    let seam = frames(3.0) * 2;
    let from = frames(0.1) * 2;
    assert_eq!(out[seam + from..seam + alone.len()], alone[from..]);
}

/// Above 8 kHz it moves by as many Hz as there, not by a whole semitone: cymbals and hisses
/// stay closer to what they were.
#[test]
fn the_heights_of_a_moved_song_move_less() {
    const HIGH_HZ: f32 = 12_000.0;
    let dir = tempfile::tempdir().unwrap();
    for by in [1.0, -1.0] {
        let b = tone_at(dir.path(), "b", 10, HIGH_HZ);
        let mut mix = plan(MIX, |_| 1.0, |_| 1.0);
        mix.outgoing.volume.fill(0.0);
        mix.incoming.volume.fill(1.0);
        let engine = engine();
        let mut lineup = mixing(&engine, &b, &b, mix);
        lineup.last_mut().expect("b").pitch_back = Some(moved(by));
        sing(&engine, lineup, 0.0);
        let out = render(&engine, 3.0);

        let whole = f64::from(HIGH_HZ) * semitones(by);
        // The limit lies between what goes in and what comes out.
        let moved = (semitones(by) - 1.0) * 8_000.0 / semitones(by).sqrt();
        let less = f64::from(HIGH_HZ) + moved;
        let there = [less, whole].map(|hz| clean(&out, hz as f32, 2.3));
        assert!(
            there[0] > 10.0 * there[1],
            "{by}: {there:?} at {less} and {whole} Hz"
        );
    }
}
