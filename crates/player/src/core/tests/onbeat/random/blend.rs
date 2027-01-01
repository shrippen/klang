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
