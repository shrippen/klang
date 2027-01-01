//! A plan's tempo at the songs' own pitch: beats on time, seams whole, heard offline.
//!
//! ```text
//!  A  ━━━━━━┯━ bent ━━━━┓           (its curve; ends with the plan)
//!  B        └─ bent ━━━━┷━━━ 1 ━━━  (plays on as it is once its curve is 1)
//! ```

use klang_dsp::{DeckCurves, Plan, WayBack};

use std::time::Duration;

use klang_dsp::Layout;

use super::*;
use crate::Command;
use crate::deck::{Decoding, Opener};
use crate::mix::{BLOCK, Mixer};
use crate::testwav::{clicks, tone_at};

/// Seconds between a plan's curve samples, as the planner's.
const STEP_S: f64 = 0.05;
/// How far two songs' beats may lie apart, both bent.
const APART_S: f64 = 0.01;
/// How far one song may be off its beat: the promised 5 ms times the tempo, and a
/// millisecond of reading the click.
const OFF_S: f64 = 0.005 * 1.06 + 0.001;
/// Seconds the chain's lookahead delays all that is heard.
const CHAIN_S: f64 = 0.005;
/// Seconds between two click beats as heard.
const BEAT_S: f64 = 0.5;
/// How far a pitch may be off.
pub(super) const CENTS: f64 = 4.0;

/// Curves of `length` seconds: a level, and a speed over the plan's seconds.
pub(super) fn deck(length: f64, level: f32, speed: impl Fn(f64) -> f64) -> DeckCurves {
    let points = (length / STEP_S).round() as usize + 1;
    DeckCurves {
        volume: vec![level; points],
        speed: (0..points)
            .map(|i| speed(i as f64 * STEP_S) as f32)
            .collect(),
        high_db: vec![0.0; points],
        mid_db: vec![0.0; points],
        bass_db: vec![0.0; points],
        highpass_hz: None,
    }
}

/// Both songs at full level, each at its speed, from A's second `start` into B's `entry`.
pub(super) fn plan(
    (start, entry, length): (f64, f64, f64),
    a: impl Fn(f64) -> f64,
    b: impl Fn(f64) -> f64,
) -> Plan {
    let mut plan = Plan::crossfade(length, length);
    plan.start = start;
    plan.entry = entry;
    plan.step = STEP_S;
    plan.outgoing = deck(length, 1.0, a);
    plan.incoming = deck(length, 1.0, b);
    assert!(plan.is_whole());
    plan
}

/// The song's second heard `t` seconds into a curve.
fn played(speed: &dyn Fn(f64) -> f64, t: f64) -> f64 {
    let step = 0.001;
    let steps = (t / step).round() as usize;
    (0..steps)
        .map(|i| speed((i as f64 + 0.5) * step) * step)
        .sum()
}

/// A, then B along `plan`; B's level and A's as the plan says.
pub(super) fn mixing(engine: &Engine, a: &Path, b: &Path, plan: Plan) -> Vec<Source> {
    let mut lineup = solo(engine, track(a, "a"));
    follow(engine, &mut lineup, track(b, "b"), Join::Plan(plan));
    lineup
}

/// The phase of `hz` in the left channel over `WHOLE` frames from `from`.
fn phase(out: &[f32], hz: f32, from: usize) -> f64 {
    let (mut re, mut im) = (0.0, 0.0);
    for frame in from..from + WHOLE {
        let turn = std::f64::consts::TAU * f64::from(hz) * frame as f64 / f64::from(RATE);
        re += f64::from(out[frame * 2]) * turn.cos();
        im -= f64::from(out[frame * 2]) * turn.sin();
    }
    im.atan2(re)
}

/// How far the tone near `hz` is off it, in cents, between two seconds.
pub(super) fn off_cents(out: &[f32], hz: f32, from_s: f64, to_s: f64) -> f64 {
    const HOP: usize = 240;
    let mut last = phase(out, hz, frames(from_s));
    let mut turned = 0.0;
    let mut hops = 0;
    for from in (frames(from_s) + HOP..frames(to_s)).step_by(HOP) {
        let now = phase(out, hz, from);
        let mut step = now - last;
        step -= std::f64::consts::TAU * (step / std::f64::consts::TAU).round();
        turned += step;
        last = now;
        hops += 1;
    }
    let seconds = (hops * HOP) as f64 / f64::from(RATE);
    let off = turned / std::f64::consts::TAU / seconds;
    1200.0 * (1.0 + off / f64::from(hz)).log2()
}

#[test]
fn both_songs_keep_their_pitch() {
    let dir = tempfile::tempdir().unwrap();
    let a = tone_at(dir.path(), "a", 8, A_HZ);
    let b = tone_at(dir.path(), "b", 8, B_HZ);
    for speed in [0.94, 1.06] {
        let engine = engine();
        mixing(&engine, &a, &b, plan((1.0, 0.5, 4.0), |_| speed, |_| speed));
        let out = render(&engine, 5.0);
        for hz in [A_HZ, B_HZ] {
            let cents = off_cents(&out, hz, 2.0, 4.0);
            assert!(cents.abs() < CENTS, "{speed}, {hz} Hz: {cents} cents off");
            assert!(clean(&out, hz, 3.0) > 0.2, "{speed}, {hz} Hz: gone");
        }
    }
}

/// The centre of the click on `side` near `at` seconds.
fn click_at(out: &[f32], side: usize, rate: u32, at: f64) -> Option<f64> {
    let span = BEAT_S / 3.0;
    let from = ((at - span) * f64::from(rate)) as usize;
    let to = ((at + span) * f64::from(rate)) as usize;
    let energy = |frame: usize| f64::from(out[frame * 2 + side]).powi(2);
    let whole: f64 = (from..to).map(energy).sum();
    let weighed: f64 = (from..to).map(|frame| frame as f64 * energy(frame)).sum();
    (whole > 0.01).then(|| weighed / whole / f64::from(rate))
}

/// Where a mix of two click tracks begins, and where B enters.
const START_S: f64 = 2.0;

/// Both songs' click tracks, their beats on each other along the two speeds.
fn beats(
    dir: &Path,
    entry: f64,
    a: &dyn Fn(f64) -> f64,
    b: &dyn Fn(f64) -> f64,
) -> (std::path::PathBuf, std::path::PathBuf, Vec<f64>) {
    let heard: Vec<f64> = (0..10).map(|k| 0.1 + f64::from(k) * BEAT_S).collect();
    let a_at: Vec<f64> = heard.iter().map(|&t| START_S + played(a, t)).collect();
    let b_at: Vec<f64> = heard.iter().map(|&t| entry + played(b, t)).collect();
    let a = clicks(dir, "a", 12, 0, &a_at);
    let b = clicks(dir, "b", 12, 1, &b_at);
    (a, b, heard)
}

fn beats_meet(entry: f64, a: impl Fn(f64) -> f64, b: impl Fn(f64) -> f64) {
    let dir = tempfile::tempdir().unwrap();
    let (a_path, b_path, heard) = beats(dir.path(), entry, &a, &b);
    let engine = engine();
    mixing(
        &engine,
        &a_path,
        &b_path,
        plan((START_S, entry, 6.0), &a, &b),
    );
    let out = render(&engine, 8.0);
    for t in heard {
        let at = START_S + t;
        let a = click_at(&out, 0, RATE, at).expect("a beat of A");
        let b = click_at(&out, 1, RATE, at).unwrap_or_else(|| panic!("no beat of B at {t}"));
        assert!((a - b).abs() < APART_S, "{t}: A at {a}, B at {b}");
        for (song, heard) in [("A", a), ("B", b)] {
            let off = heard - at - CHAIN_S;
            assert!(off.abs() < OFF_S, "{t}: {song} is {off} s off");
        }
    }
}

#[test]
fn the_beats_of_two_bent_songs_meet() {
    beats_meet(0.0, |_| 1.06, |_| 0.94);
    beats_meet(0.0, |_| 0.94, |_| 1.06);
    beats_meet(1.5, |_| 0.96, |_| 1.04);
}

/// The smart mix's shape: A eases into its tempo before B is heard, B plays at its own.
#[test]
fn the_beats_meet_while_a_song_eases_into_its_tempo() {
    beats_meet(0.0, |t| 1.0 + 0.06 * (t / 2.0).min(1.0), |_| 1.0);
    // Gliding back to its own tempo, to exactly 1.
    beats_meet(0.0, |_| 1.0, |t| 1.05 - 0.05 * (t / 3.0).min(1.0));
}

/// The largest step between two frames from `from` seconds on, and the lowest level a
/// stretch of two periods reads.
pub(super) fn smooth(out: &[f32], from: f64, to: f64) -> (f32, f32) {
    let left: Vec<f32> = out[frames(from) * 2..frames(to) * 2]
        .iter()
        .step_by(2)
        .copied()
        .collect();
    let step = left
        .windows(2)
        .map(|w| (w[1] - w[0]).abs())
        .fold(0.0, f32::max);
    let lowest = left
        .as_chunks::<256>()
        .0
        .iter()
        .map(|c| c.iter().fold(0f32, |m, s| m.max(s.abs())))
        .fold(1.0, f32::min);
    (step, lowest)
}

/// One of the two songs is silent: the other is heard going into the stretcher and out.
fn whole(side: Side, speed: impl Fn(f64) -> f64) {
    let dir = tempfile::tempdir().unwrap();
    let a = tone_at(dir.path(), "a", 10, A_HZ);
    let mut plan = plan((1.0, 0.0, 4.0), &speed, &speed);
    match side {
        Side::Outgoing => plan.incoming.volume.fill(0.0),
        Side::Incoming => plan.outgoing.volume.fill(0.0),
    }
    let engine = engine();
    mixing(&engine, &a, &a, plan);
    let out = render(&engine, 6.0);
    let to = match side {
        // A ends with the plan.
        Side::Outgoing => 4.9,
        Side::Incoming => 5.9,
    };
    let from = match side {
        Side::Outgoing => 0.5,
        Side::Incoming => 1.1,
    };
    let (step, lowest) = smooth(&out, from, to);
    assert!(step < MAX_STEP, "{side:?}: a step of {step}");
    assert!(lowest > 0.15, "{side:?}: a hole, down to {lowest}");
    assert!(off_cents(&out, A_HZ, 2.0, 3.0).abs() < 3.0 * CENTS);
}

#[test]
fn going_into_the_stretcher_and_out_has_no_click() {
    let bends: [fn(f64) -> f64; 4] = [
        |_| 1.05,
        // Back to exactly its own tempo halfway, and on.
        |t| 1.04 - 0.04 * (t / 2.0).min(1.0),
        // Through normal, and away from it again.
        |t| 0.97 + 0.015 * t,
        // Barely off.
        |t| 1.0 + 0.0003 * (t * 3.0).sin(),
    ];
    for speed in bends {
        whole(Side::Outgoing, speed);
        whole(Side::Incoming, speed);
    }
}

/// A plan that bends nothing leaves the music as it is, to the bit.
#[test]
fn a_plan_at_normal_tempo_is_the_music_bit_for_bit() {
    let dir = tempfile::tempdir().unwrap();
    let a = tone_at(dir.path(), "a", 6, A_HZ);
    let untouched = {
        let engine = engine();
        solo(&engine, track(&a, "a"));
        render(&engine, 3.0)
    };

    let mut plan = plan((1.0, 0.0, 4.0), |_| 1.0, |_| 1.0);
    plan.incoming.volume.fill(0.0);
    let engine = engine();
    mixing(&engine, &a, &a, plan);
    let out = render(&engine, 1.5);
    let signal = engine.status().signal.expect("a signal");
    assert!(!signal.stretched);
    let rest = render(&engine, 1.5);

    assert_eq!([out, rest].concat(), untouched);
}

/// Renders block by block, `what` seeing the seconds heard after each.
pub(super) fn block_by_block(
    engine: &Engine,
    seconds: f64,
    mut what: impl FnMut(&Engine, f64),
) -> Vec<f32> {
    let mut out = Vec::new();
    while out.len() / 2 < frames(seconds) {
        out.extend(engine.render(BLOCK).expect("offline"));
        what(engine, (out.len() / 2) as f64 / f64::from(RATE));
    }
    out
}

#[test]
fn the_position_and_the_stretcher_are_told() {
    let dir = tempfile::tempdir().unwrap();
    let a = tone_at(dir.path(), "a", 12, A_HZ);
    let b = tone_at(dir.path(), "b", 12, B_HZ);
    let engine = engine();
    mixing(&engine, &a, &b, plan((1.0, 0.5, 4.0), |_| 1.06, |_| 0.94));

    block_by_block(&engine, 4.5, |engine, t| {
        if t < 1.1 {
            return;
        }
        let status = engine.status();
        let due = 0.5 + (t - 1.0) * 0.94;
        let off = status.position_s - due;
        assert!(off.abs() < 0.02, "at {t}: {off} off");
        assert!(status.signal.expect("a signal").stretched, "at {t}");
    });
    block_by_block(&engine, 2.0, |_, _| ());
    assert!(!engine.status().signal.expect("a signal").stretched);
}

/// A's file ends while its curve runs: the song after it begins there, and the end is
/// told when it is heard.
#[test]
fn a_bent_song_ends_when_it_has_been_heard() {
    let dir = tempfile::tempdir().unwrap();
    let a = tone_at(dir.path(), "a", 3, A_HZ);
    let b = tone_at(dir.path(), "b", 8, B_HZ);
    let silent = tone_at(dir.path(), "s", 8, 880.0);
    for speed in [0.94, 1.06] {
        let mut plan = plan((1.0, 0.0, 4.0), |_| speed, |_| 1.0);
        plan.incoming.volume.fill(0.0);
        let engine = engine();
        let mut lineup = mixing(&engine, &a, &silent, plan);
        lineup.push(Source {
            begin: Begin::AfterEnd("a".into()),
            ..Source::new("next", track(&b, "next"))
        });
        sing(&engine, lineup, 0.0);

        let end = 1.0 + 2.0 / speed;
        let mut told = None;
        let out = block_by_block(&engine, 4.0, |engine, t| {
            if events(engine).contains(&Event::Ended { id: "a".into() }) {
                told = Some(t);
            }
        });
        let told = told.expect("an end");
        assert!(
            (told - end).abs() < 0.04,
            "{speed}: told at {told}, not {end}"
        );
        let next = onset(&out, B_HZ, 0).expect("the next") as f64 / f64::from(RATE);
        assert!(
            (next - end).abs() < 0.06,
            "{speed}: next at {next}, not {end}"
        );
        assert!(clean(&out, A_HZ, end - 0.1) > 0.2, "{speed}: A cut short");
    }
}

/// A file that ends while its song is stretched ends without a click, and the next one
/// follows without a gap.
#[test]
fn a_bent_songs_end_is_smooth_and_its_follower_on_time() {
    /// The steepest step of these tones, with room.
    const SEAM_STEP: f32 = 0.025;
    let dir = tempfile::tempdir().unwrap();
    for (hz, speed) in [(A_HZ, 1.06), (550.0, 1.06), (230.0, 0.94)] {
        let a = tone_at(dir.path(), "a", 3, hz);
        let b = tone_at(dir.path(), "b", 3, hz);
        // Its curve counts from its own start: the file ends long before it.
        let ramp = Ramp {
            plan: plan((0.0, 0.0, 6.0), |_| speed, |_| 1.0),
            side: Side::Outgoing,
            clock: "a".into(),
        };
        let first = Source {
            ramps: vec![ramp],
            ..Source::new("a", track(&a, "a"))
        };
        let then = Source {
            begin: Begin::AfterEnd("a".into()),
            ..Source::new("b", track(&b, "b"))
        };
        let engine = engine();
        sing(&engine, vec![first, then], 0.0);
        let end = 3.0 / speed;
        let out = render(&engine, end + 0.5);

        let (step, lowest) = smooth(&out, end - 0.1, end + 0.1);
        assert!(step < SEAM_STEP, "{hz} Hz at {speed}: a step of {step}");
        assert!(lowest > 0.1, "{hz} Hz at {speed}: a gap, down to {lowest}");
    }
}

#[test]
fn a_seek_in_a_transition_leaves_the_stretcher() {
    let dir = tempfile::tempdir().unwrap();
    let a = tone_at(dir.path(), "a", 12, A_HZ);
    let b = tone_at(dir.path(), "b", 12, A_HZ);
    let engine = engine();
    mixing(&engine, &a, &b, plan((1.0, 0.0, 4.0), |_| 1.06, |_| 0.94));
    render(&engine, 2.0);

    engine.seek(5.0);
    let out = render(&engine, 1.0);
    let status = engine.status();
    let rendered = (out.len() / 2) as f64 / f64::from(RATE);
    let off = status.rendered_s - (5.0 + rendered);
    assert!(off.abs() < 0.001, "off by {off}");
    assert!(!status.signal.expect("a signal").stretched);
    assert!(off_cents(&out, A_HZ, 0.2, 0.8).abs() < CENTS);
}

/// The output's rate changes in the middle of a mix: the beats stay together.
#[test]
fn another_rate_in_a_transition_keeps_the_beats_together() {
    const OTHER: u32 = 44_100;
    let dir = tempfile::tempdir().unwrap();
    let speed = |_| 1.05;
    let (a, b, heard) = beats(dir.path(), 0.0, &speed, &|_| 1.0);
    let engine = engine();
    mixing(&engine, &a, &b, plan((START_S, 0.0, 6.0), speed, |_| 1.0));
    let before = render(&engine, 4.0);
    let moved = (before.len() / 2) as f64 / f64::from(RATE);
    engine.move_to(OTHER);
    let after = engine.render(4 * OTHER as usize).expect("offline");
    for t in heard.into_iter().filter(|t| START_S + t > moved + 0.3) {
        let at = START_S + t - moved;
        let a = click_at(&after, 0, OTHER, at).expect("a beat of A");
        let b = click_at(&after, 1, OTHER, at).expect("a beat of B");
        assert!((a - b).abs() < APART_S, "{t}: A at {a}, B at {b}");
    }
}

/// A download behind its curve: the song stands while it is dry and plays on at its pitch.
#[test]
fn a_bent_song_waits_for_its_bytes_and_plays_on() {
    let dir = tempfile::tempdir().unwrap();
    let download = Download::new(dir.path());
    download.write_to(download.whole.len() / 2);
    // Its curve counts from its own start: nothing else plays.
    let ramp = Ramp {
        plan: plan((0.0, 0.0, 14.0), |_| 1.05, |_| 1.0),
        side: Side::Outgoing,
        clock: "g".into(),
    };
    let source = Source {
        ramps: vec![ramp],
        ..Source::new("g", download.track())
    };

    let engine = engine();
    sing(&engine, vec![source], 0.0);
    render(&engine, 8.0);
    let stood = engine.status().position_s;
    assert!(stood > 2.0, "never played: {stood}");
    let dry = render(&engine, 1.0);
    assert!((engine.status().position_s - stood).abs() < 0.001, "ran on");
    assert!(clean(&dry, A_HZ, 0.5) < THERE, "sound out of nothing");

    download.finish();
    let out = render(&engine, 2.0);
    assert!(off_cents(&out, A_HZ, 1.0, 1.8).abs() < CENTS);
    let moved = engine.status().position_s - stood;
    assert!((1.9..2.2).contains(&moved), "moved on by {moved}");
}

/// The same from decks the pool fills, at the speed of time: after the rate changed the
/// song is heard at once and on its beat.
#[test]
fn another_rate_in_a_live_transition_keeps_the_beats_together() {
    const FIRST: u32 = 44_100;
    /// Blocks rendered at once after the change, as the render thread fills its ring.
    const AT_ONCE: usize = 11;
    let dir = tempfile::tempdir().unwrap();
    let speed = |_| 1.05;
    let (a, b, heard) = beats(dir.path(), 0.0, &speed, &|_| 1.0);
    let (events, _told) = crossbeam_channel::unbounded::<Event>();
    let opener = Opener {
        rate: FIRST,
        decoding: Decoding::Pool,
    };
    let config = Config {
        volume: 1.0,
        ..Config::default()
    };
    let mut mixer = Mixer::new(opener, Layout::Stereo, &config, events);
    let plan = plan((START_S, 0.0, 6.0), speed, |_| 1.0);
    let ramp = |side| Ramp {
        plan: plan.clone(),
        side,
        clock: "b".into(),
    };
    let first = Source {
        ramps: vec![ramp(Side::Outgoing)],
        ..Source::new("a", track(&a, "a"))
    };
    let second = Source {
        begin: Begin::At {
            source: "a".into(),
            at_s: START_S,
        },
        ramps: vec![ramp(Side::Incoming)],
        ..Source::new("b", track(&b, "b"))
    };
    let _ = mixer.handle(Command::Set(Scene {
        sources: vec![first, second],
        glide_s: 0.0,
        hurry: None,
    }));

    let wait = |rate: u32| Duration::from_secs_f64(BLOCK as f64 / f64::from(rate));
    // The decks have decoded ahead before the first block.
    std::thread::sleep(Duration::from_millis(300));
    let change = (4.0 * f64::from(FIRST)) as usize / BLOCK;
    for _ in 0..change {
        let _ = mixer.render(|_| ());
        std::thread::sleep(wait(FIRST));
    }
    let moved = (change * BLOCK) as f64 / f64::from(FIRST);
    mixer.move_to(RATE, Layout::Stereo);
    let mut after = Vec::new();
    for block in 0..(4 * RATE as usize) / BLOCK {
        after.extend_from_slice(mixer.render(|_| ()));
        if block >= AT_ONCE {
            std::thread::sleep(wait(RATE));
        }
    }

    for t in heard.into_iter().filter(|t| START_S + t > moved + 0.3) {
        let at = START_S + t - moved;
        let a = click_at(&after, 0, RATE, at).expect("a beat of A");
        let b = click_at(&after, 1, RATE, at).expect("a beat of B");
        assert!((a - b).abs() < OFF_S, "{t}: A at {a}, B at {b}");
    }
}

/// Going back to its own tempo, the position goes on without a jump: the join's shift is
/// not told at once.
#[test]
fn leaving_the_stretcher_moves_the_position_evenly() {
    const MOST: f64 = 0.01;
    let dir = tempfile::tempdir().unwrap();
    let block_s = BLOCK as f64 / f64::from(RATE);
    let mut worst: f64 = 0.0;
    for hz in [230.0, 330.0, A_HZ, 550.0, B_HZ] {
        let a = tone_at(dir.path(), "a", 8, hz);
        let mut plan = plan(
            (1.0, 0.0, 4.0),
            |_| 1.0,
            |t| if t < 2.0 { 1.05 } else { 1.0 },
        );
        plan.outgoing.volume.fill(0.0);
        let ramp = Ramp {
            plan,
            side: Side::Incoming,
            clock: "a".into(),
        };
        let source = Source {
            ramps: vec![ramp],
            ..Source::new("a", track(&a, "a"))
        };
        let engine = engine();
        sing(&engine, vec![source], 0.0);
        let (mut last, mut ran) = (0.0, None);
        block_by_block(&engine, 3.5, |engine, t| {
            let position = engine.status().position_s;
            let speed = (position - last) / block_s;
            // The plan's own step, 1.05 to 1, is one of its curve samples.
            if let Some(before) = ran.filter(|_| !(1.9..2.1).contains(&t) && t > 0.05) {
                worst = worst.max(f64::abs(speed - before));
            }
            (last, ran) = (position, Some(speed));
        });
        assert!(worst < MOST, "{hz} Hz: the tempo jumps by {worst}");
    }
}

/// Numbers that look random and are the same on every run.
struct Dice(u64);

impl Dice {
    fn below(&mut self, most: usize) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1);
        (self.0 >> 33) as usize % most
    }
}

/// Seeks, pauses, other rates and tempi in any order through a mix: both songs still
/// begin once. A seek in the mix drops the outgoing one without a word.
#[test]
fn any_commands_in_a_transition_tell_each_event_once() {
    let dir = tempfile::tempdir().unwrap();
    let a = tone_at(dir.path(), "a", 2, A_HZ);
    let b = tone_at(dir.path(), "b", 2, B_HZ);
    let mut dice = Dice(11);
    for run in 0..40 {
        let speed = [0.94, 0.99, 1.0, 1.06][dice.below(4)];
        let engine = engine();
        mixing(&engine, &a, &b, plan((0.4, 0.0, 1.0), |_| speed, |_| speed));
        let mut told = Vec::new();
        let mut done = Vec::new();
        for _ in 0..dice.below(10) + 1 {
            engine.render(dice.below(20) * BLOCK).expect("offline");
            told.extend(events(&engine));
            let command = dice.below(10);
            done.push(command);
            match command {
                0 => engine.seek(dice.below(100) as f64 / 100.0),
                1 => engine.pause(),
                2 => engine.resume(),
                3 => engine.move_to([44_100, RATE][dice.below(2)]),
                _ => engine.set_tempo([0.75, 1.0, 1.25][dice.below(3)]),
            }
        }
        engine.resume();
        for _ in 0..700 {
            if told.last() == Some(&Event::Idle) {
                break;
            }
            engine.render(BLOCK).expect("offline");
            told.extend(events(&engine));
        }
        let count = |event| told.iter().filter(|&one| *one == event).count();
        assert_eq!(count(Event::Idle), 1, "{run}: {done:?} {told:?}");
        assert_eq!(told.last(), Some(&Event::Idle), "{run}: {done:?} {told:?}");
        let ends = count(Event::Ended { id: "a".into() });
        let sought = done.contains(&0);
        assert!(ends == 1 || sought && ends == 0, "{run}: {done:?} {told:?}");
        // A seek before the mix may leave B waiting for A's second: it still begins.
        assert_eq!(
            count(Event::Started { id: "b".into() }),
            1,
            "{run}: {done:?} {told:?}"
        );
    }
}

/// The way back after a mix is longer than the mix: the song coming in holds its pitch over
/// all of it, and at its end.
#[test]
fn a_song_keeps_its_pitch_all_the_way_back() {
    let dir = tempfile::tempdir().unwrap();
    let a = tone_at(dir.path(), "a", 8, A_HZ);
    let b = tone_at(dir.path(), "b", 20, B_HZ);
    let back = WayBack {
        from: 1.06,
        begin_s: 1.0,
        length_s: 8.0,
        ease_s: 1.0,
    };
    let mixed = plan((1.0, 0.0, 1.0), |_| 1.0, |_| 1.0);

    let engine = engine();
    let mut lineup = mixing(&engine, &a, &b, mixed);
    lineup.last_mut().expect("b").way_back = Some(back);
    sing(&engine, lineup, 0.0);
    let out = render(&engine, 12.0);

    // A is gone at 2 s, B is back at its own tempo at 10 s.
    for from in (2..11).map(f64::from) {
        let cents = off_cents(&out, B_HZ, from + 0.1, from + 1.1);
        assert!(cents.abs() < CENTS, "at {from} s: {cents} cents off");
    }
    assert!(!engine.status().signal.expect("a signal").stretched);
}
