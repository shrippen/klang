//! What a skip that does not mix on the beat sounds like, through core and engine offline:
//! "0" is a tone at 300 Hz, "1" one at 405 Hz.

use super::*;

/// Where the person skips, and the bar line of "0" after it: its bars are 1.94 s long.
const SKIP_S: f64 = 10.3;
const BAR_LINE_S: f64 = 11.64;
/// A bar of "1" this long is too far from "0" for a mix.
const APART_S: f64 = 1.6;
/// How far the next song may be heard off the bar line: a window of the measurement.
const LATE_S: f64 = 0.05;
/// Half of the blend.
const HALF_S: f64 = 0.5;
/// A hard cut bends the wave far more than two tones do.
const MOST_BEND: f32 = 0.06;
/// The same up to "3" at 738 Hz, with one song going and one coming.
const MOST_BEND_OF_THREE: f32 = 0.12;
/// Equal power: the level of both together stays near that of one alone.
const POWER: std::ops::Range<f64> = 0.85..1.15;
const WINDOW: usize = 1024;

/// The left channel of what the engine renders for `seconds`, the core told after each
/// block.
fn hear(room: &mut Room, out: &mut Vec<f32>, seconds: f64) {
    hear_with(room, out, seconds, &Transition::Crossfade(CROSSFADE_S));
}

/// The same, what is asked for joining by `next`.
fn hear_with(room: &mut Room, out: &mut Vec<f32>, seconds: f64, next: &Transition) {
    for _ in 0..(seconds / BLOCK_S).ceil() as usize {
        let block = room.engine.render(BLOCK).expect("offline");
        out.extend(block.iter().step_by(2));
        room.held.extend(room.engine.events().try_iter());
        room.tell();
        room.choose(next.clone());
    }
}

/// The level of the tone `hz` in the window from `at`.
fn tone_at(out: &[f32], at: usize, hz: f64) -> f64 {
    let stereo: Vec<f32> = out[at..at + WINDOW].iter().flat_map(|&s| [s, s]).collect();
    level(&stereo, hz)
}

/// The second at which the blend is halfway: "1" as loud as "0".
fn halfway(out: &[f32]) -> f64 {
    let mut windows = (0..out.len() - WINDOW).step_by(WINDOW / 8);
    let at = windows
        .find(|&at| tone_at(out, at, TONES_HZ[1]) > tone_at(out, at, TONES_HZ[0]))
        .expect("the next song takes over");
    (at + WINDOW / 2) as f64 / f64::from(RATE)
}

fn power(window: &[f32]) -> f64 {
    let squares: f64 = window.iter().map(|&s| f64::from(s).powi(2)).sum();
    (squares / window.len() as f64).sqrt()
}

/// Every window of `out` is about as loud as `full`.
fn no_hole(out: &[f32], full: f64) {
    for (at, window) in out.as_chunks::<WINDOW>().0.iter().enumerate() {
        let share = power(window) / full;
        assert!(POWER.contains(&share), "window {at}: {share}");
    }
}

fn no_click(out: &[f32], most: f32) {
    let bend = out
        .windows(3)
        .map(|w| (w[2] - 2.0 * w[1] + w[0]).abs())
        .fold(0.0, f32::max);
    assert!(bend < most, "a click: {bend}");
}

fn no_click_no_hole(out: &[f32]) {
    no_click(out, MOST_BEND);
    // The first window: "0" alone.
    no_hole(out, power(&out[..WINDOW]));
}

/// "0" plays to `SKIP_S`, "1" picked; what of it is heard.
fn playing(room: &mut Room) -> Vec<f32> {
    let mut out = Vec::new();
    // `Room::new` has rendered its first seconds already.
    let at = room.engine.status().position_s;
    hear(room, &mut out, SKIP_S - at);
    out
}

#[test]
fn a_skip_without_a_mix_blends_on_the_bar_line_without_a_click() {
    let dir = tempfile::tempdir().unwrap();
    let mut room = Room::new(dir.path());
    room.step(Input::Beats(Found::Head("1".into(), Some(head(APART_S)))));
    let mut out = playing(&mut room);
    let from_s = room.engine.status().position_s - out.len() as f64 / f64::from(RATE);

    room.step(Input::Skip);
    assert!(room.run.core.skip_waits(), "the skip did not wait");
    hear(&mut room, &mut out, 4.0);

    no_click_no_hole(&out);
    let begun = from_s + halfway(&out) - HALF_S;
    assert!((begun - BAR_LINE_S).abs() < LATE_S, "{begun}");
    let end = out.len() - WINDOW;
    assert!(
        tone_at(&out, end, TONES_HZ[0]) < HEARD,
        "the old song stays"
    );
}

#[test]
fn a_skip_without_bars_blends_at_once_without_a_click() {
    let dir = tempfile::tempdir().unwrap();
    let mut room = Room::new(dir.path());
    let mut out = playing(&mut room);
    let pressed_s = out.len() as f64 / f64::from(RATE);
    room.step(Input::Beats(Found::Grid("0".into(), None)));

    room.step(Input::Skip);
    assert!(!room.run.core.skip_waits());
    hear(&mut room, &mut out, 3.0);

    no_click_no_hole(&out);
    let late = halfway(&out) - HALF_S - pressed_s;
    assert!(late.abs() < LATE_S, "{late}");
    let end = out.len() - WINDOW;
    assert!(
        tone_at(&out, end, TONES_HZ[0]) < HEARD,
        "the old song stays"
    );
}

#[test]
fn skips_in_a_row_leave_two_songs_at_most() {
    let dir = tempfile::tempdir().unwrap();
    let mut room = Room::new(dir.path());
    room.step(Input::Beats(Found::Grid("0".into(), None)));
    let mut out = playing(&mut room);

    let full = power(&out[out.len() - WINDOW..]);
    let before = out.len();

    for _ in 0..3 {
        room.step(Input::Skip);
        hear(&mut room, &mut out, 0.3);
        // What was dropped is gone after a tenth of a second.
        let end = out.len() - WINDOW;
        let heard = TONES_HZ
            .iter()
            .filter(|&&hz| tone_at(&out, end, hz) > HEARD);
        assert!(heard.count() <= 2, "{:?}", room.run.scene);
    }
    hear(&mut room, &mut out, 2.0);

    let end = out.len() - WINDOW;
    let heard = TONES_HZ
        .iter()
        .filter(|&&hz| tone_at(&out, end, hz) > HEARD);
    assert_eq!(heard.count(), 1);
    no_click(&out[before..], MOST_BEND_OF_THREE);
    no_hole(&out[before..], full);
}

/// Seconds into a song from which its end is near.
const NEAR_END_S: f64 = SONG_S as f64 - 3.0;

#[test]
fn gapless_seams_after_a_blend_have_no_dip() {
    let dir = tempfile::tempdir().unwrap();
    let mut room = Room::new(dir.path());
    room.step(Input::Beats(Found::Grid("0".into(), None)));
    let mut out = playing(&mut room);
    let full = power(&out[out.len() - WINDOW..]);
    room.step(Input::Skip);
    hear_with(&mut room, &mut out, 2.0, &Transition::Gapless);

    for _ in 0..2 {
        room.seek(NEAR_END_S);
        hear_with(&mut room, &mut out, 1.0, &Transition::Gapless);
        let mut seam = Vec::new();
        hear_with(&mut room, &mut seam, 4.0, &Transition::Gapless);

        no_hole(&seam, full);
    }
}

/// Bars of "1" from `first_s` on, each `bar_s` long.
fn late_head(bar_s: f64, first_s: f64) -> Found {
    let mut head = head(bar_s);
    head.downbeats = (0..9).map(|k| first_s + k as f64 * bar_s).collect();
    Found::Head("1".into(), Some(head))
}

/// Skipped again just after "1" took over on the bar, well into its file: "0" stays the
/// song going out, and no hole opens.
#[test]
fn a_second_skip_just_after_a_late_entry_leaves_no_hole() {
    for (bar_s, first_s) in [(APART_S, 0.6), (1.96, 2.1)] {
        let dir = tempfile::tempdir().unwrap();
        let mut room = Room::new(dir.path());
        room.step(Input::Beats(late_head(bar_s, first_s)));
        let mut out = playing(&mut room);
        let full = power(&out[out.len() - WINDOW..]);
        room.step(Input::Skip);
        hear(&mut room, &mut out, BAR_LINE_S - SKIP_S + 0.2);

        let mut after = Vec::new();
        room.step(Input::Skip);
        hear(&mut room, &mut after, 1.5);

        let low = after
            .as_chunks::<WINDOW>()
            .0
            .iter()
            .map(|w| power(w) / full);
        let low = low.fold(f64::MAX, f64::min);
        assert!(low > POWER.start, "{first_s}: {low}");
    }
}

/// "0" plays to `left_s` before the end it says it has, "1" lined up gapless.
fn near_the_end(room: &mut Room, left_s: f64) -> Vec<f32> {
    room.step(Input::Beats(Found::Grid("0".into(), None)));
    room.plan_late(Transition::Gapless);
    room.seek(NEAR_END_S);
    let mut out = Vec::new();
    let end_s = f64::from(SONG_S) - left_s;
    while room.engine.status().position_s < end_s {
        hear_with(room, &mut out, BLOCK_S, &Transition::Gapless);
    }
    out.split_off(out.len() - WINDOW)
}

#[test]
fn a_skip_in_the_last_second_blends_for_what_is_left() {
    for left_s in [0.3, 0.6] {
        let dir = tempfile::tempdir().unwrap();
        let mut room = Room::new(dir.path());
        let mut out = near_the_end(&mut room, left_s);
        let full = power(&out);

        room.step(Input::Skip);
        hear_with(&mut room, &mut out, 1.5, &Transition::Gapless);

        no_click(&out, MOST_BEND);
        no_hole(&out, full);
    }
}

/// Seconds the file of "0" is shorter than said, and the fade at its end that keeps its own
/// stop from clicking.
const SHORT_S: f64 = 0.4;
const TAIL_S: f64 = 0.02;

/// The file of "0" ends `SHORT_S` early.
fn cut_short(room: &Room) {
    let path = &room.paths[0];
    let mut wav = std::fs::read(path).unwrap();
    let header = wav.len() - (RATE * SONG_S) as usize * 2;
    let samples = ((f64::from(SONG_S) - SHORT_S) * f64::from(RATE)) as usize;
    wav.truncate(header + samples * 2);

    let tail = (TAIL_S * f64::from(RATE)) as usize;
    for (left, sample) in wav[header..].rchunks_exact_mut(2).take(tail).enumerate() {
        let value = i16::from_le_bytes([sample[0], sample[1]]);
        let faded = f64::from(value) * left as f64 / tail as f64;
        sample.copy_from_slice(&(faded as i16).to_le_bytes());
    }
    let bytes = (samples * 2) as u32;
    wav[header - 4..header].copy_from_slice(&bytes.to_le_bytes());
    wav[4..8].copy_from_slice(&(header as u32 - 8 + bytes).to_le_bytes());
    std::fs::write(path, wav).unwrap();
}

/// No more than "1" alone bends: what is left of the blend is not jumped over.
const MOST_BEND_OF_ONE: f32 = 0.035;

/// "0" ran out during the mix `out` ends in: "1" comes up without a step, and the gapless
/// seam after it has no dip.
fn carried_over(room: &mut Room, mut out: Vec<f32>, full: f64) {
    let mut last = Vec::new();
    while room.engine.status().position_s < 2.0 || last.is_empty() {
        hear_with(room, &mut last, BLOCK_S, &Transition::Gapless);
    }
    out.append(&mut last);

    let gone = (0..out.len() - WINDOW)
        .step_by(BLOCK)
        .find(|&at| tone_at(&out, at, TONES_HZ[0]) < HEARD)
        .expect("0 ran out");
    no_click(&out[gone..], MOST_BEND_OF_ONE);

    room.seek(NEAR_END_S);
    hear_with(room, &mut out, 1.0, &Transition::Gapless);
    let mut seam = Vec::new();
    hear_with(room, &mut seam, 4.0, &Transition::Gapless);
    no_hole(&seam, full);
}

#[test]
fn a_file_ending_early_during_a_blend_is_caught() {
    let dir = tempfile::tempdir().unwrap();
    let mut room = Room::new(dir.path());
    cut_short(&room);
    let mut out = near_the_end(&mut room, 1.0);
    let full = power(&out);

    room.step(Input::Skip);
    let mut blend = Vec::new();
    hear_with(&mut room, &mut blend, 0.3, &Transition::Gapless);
    out.append(&mut blend);

    carried_over(&mut room, out, full);
}

/// The same under a smart mix's own plan, which reaches past where the file ends.
#[test]
fn a_file_ending_early_during_a_mix_is_caught() {
    let dir = tempfile::tempdir().unwrap();
    let mut room = Room::new(dir.path());
    cut_short(&room);
    let mut plan = klang_dsp::Plan::crossfade(3.0, 3.0);
    plan.start = f64::from(SONG_S) - 2.0;
    room.plan_late(Transition::Plan(plan));
    room.seek(f64::from(SONG_S) - 6.0);
    let mut out = Vec::new();
    while room.engine.status().position_s < f64::from(SONG_S) - 3.0 {
        hear_with(&mut room, &mut out, BLOCK_S, &Transition::Gapless);
    }
    let mut out = out.split_off(out.len() - WINDOW);
    let full = power(&out);
    hear_with(&mut room, &mut out, 1.5, &Transition::Gapless);

    carried_over(&mut room, out, full);
}

/// Seconds the mix of its own lasts, and how far into it the person skips.
const MIX_S: f64 = 8.0;
const INTO_S: f64 = 2.0;
/// The old song is gone this long after the skip.
const GONE_S: f64 = 1.5;
/// A low shelf high enough to hold back the tone of "1".
const CUT_HZ: f32 = 1_000.0;
const CUT_DB: f32 = -24.0;

/// Both songs at full level for as long as the mix lasts, "1" with its bass held back:
/// what is dropped is heard at once.
fn own_mix() -> klang_dsp::Plan {
    let mut plan = klang_dsp::Plan::crossfade(MIX_S, MIX_S);
    plan.start = SKIP_S + 1.0;
    plan.bands.bass_hz = CUT_HZ;
    plan.incoming.bass_db.fill(CUT_DB);
    plan
}

#[test]
fn a_skip_in_a_mix_of_its_own_takes_the_old_song_out_without_a_click() {
    let dir = tempfile::tempdir().unwrap();
    let mut room = Room::new(dir.path());
    room.plan_late(Transition::Plan(own_mix()));
    let mut out = playing(&mut room);
    let full = tone_at(&out, out.len() - WINDOW, TONES_HZ[0]);
    hear(&mut room, &mut out, 1.0 + INTO_S);
    let pressed = out.len();

    room.step(Input::Skip);
    hear(&mut room, &mut out, GONE_S);

    let end = out.len() - WINDOW;
    assert!(
        tone_at(&out, end, TONES_HZ[0]) < HEARD,
        "the old song stays"
    );
    let share = tone_at(&out, end, TONES_HZ[1]) / full;
    assert!(POWER.contains(&share), "the new song is not full: {share}");
    let sounding = TONES_HZ
        .iter()
        .filter(|&&hz| tone_at(&out, end, hz) > HEARD);
    assert_eq!(sounding.count(), 1);
    no_click(&out[pressed - WINDOW..], MOST_BEND);
}

/// How soon the person presses again, and how long after that the old song may be heard.
const AGAIN_S: f64 = 0.1;
const STALE_GONE_S: f64 = 0.15;

/// Pressed twice in quick succession, the song the first press took out does not stay for
/// its second: at once and with the next song waiting for a bar.
#[test]
fn a_second_quick_skip_takes_the_hurried_song_out_at_once() {
    for on_the_bar in [false, true] {
        let dir = tempfile::tempdir().unwrap();
        let mut room = Room::new(dir.path());
        room.plan_late(Transition::Plan(own_mix()));
        let mut out = playing(&mut room);
        hear(&mut room, &mut out, 1.0 + INTO_S);

        room.step(Input::Skip);
        hear(&mut room, &mut out, AGAIN_S);
        if !on_the_bar {
            room.step(Input::Beats(Found::Grid("1".into(), None)));
        }
        let pressed = out.len();
        room.step(Input::Skip);
        assert_eq!(room.run.core.skip_waits(), on_the_bar);
        hear(&mut room, &mut out, 0.5);

        let at = pressed + (STALE_GONE_S * f64::from(RATE)) as usize;
        let old = tone_at(&out, at, TONES_HZ[0]);
        assert!(old < HEARD, "{on_the_bar}: {old}");
        no_click(&out[pressed - WINDOW..], MOST_BEND_OF_THREE);
    }
}

/// Seconds after the skip the level of both songs together is watched, and how often.
const WATCH_S: f64 = 1.2;
const LOOK: usize = WINDOW / 8;
/// The power of both songs together, against one alone: no hole, no bump.
const TOGETHER: std::ops::RangeInclusive<f64> = 0.85..=1.1;

/// Wherever in the mix "next" comes, the two songs together stay as loud as one.
#[test]
fn a_hurried_mix_has_no_hole_and_no_bump() {
    for into_s in [0.3, INTO_S, 4.0, 7.0] {
        let dir = tempfile::tempdir().unwrap();
        let mut room = Room::new(dir.path());
        let mut plan = klang_dsp::Plan::crossfade(MIX_S, MIX_S);
        plan.start = SKIP_S + 1.0;
        room.plan_late(Transition::Plan(plan));
        let mut out = playing(&mut room);
        let full = tone_at(&out, out.len() - WINDOW, TONES_HZ[0]);
        hear(&mut room, &mut out, 1.0 + into_s);
        let pressed = out.len();

        room.step(Input::Skip);
        hear(&mut room, &mut out, WATCH_S + 0.2);

        let end = pressed + (WATCH_S * f64::from(RATE)) as usize;
        for at in (pressed - WINDOW..end).step_by(LOOK) {
            let squares = [0, 1].map(|n| (tone_at(&out, at, TONES_HZ[n]) / full).powi(2));
            let power = (squares[0] + squares[1]).sqrt();
            let since_s = (at as f64 - pressed as f64) / f64::from(RATE);
            assert!(
                TOGETHER.contains(&power),
                "{into_s} s into the mix, {since_s:.2} s on: {power:.3}"
            );
        }
    }
}
