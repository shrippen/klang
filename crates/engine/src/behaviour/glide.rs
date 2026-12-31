//! A source's way back to its own tempo: beside its ramps, on its own clock.

use klang_dsp::{Plan, WayBack};

use super::*;

const FAST: f64 = 1.05;
/// The engine's position may differ by a block or so.
const EVEN_S: f64 = 0.02;

/// At `FAST` for 8 s, then back over 4.
const BACK: WayBack = WayBack {
    from: FAST as f32,
    begin_s: 8.0,
    length_s: 4.0,
    ease_s: 1.0,
};

/// "b" comes in over 1 s from "a" on its way back.
fn mixed_in(dir: &std::path::Path) -> (Engine, Vec<Source>) {
    let a = tone_at(dir, "a", 4, A_HZ);
    let b = tone_at(dir, "b", 30, B_HZ);
    let engine = engine();
    let mut plan = Plan::crossfade(1.0, 1.0);
    plan.start = 1.0;

    let mut lineup = solo(&engine, track(&a, "a"));
    follow(&engine, &mut lineup, track(&b, "b"), Join::Plan(plan));
    lineup.last_mut().expect("b").way_back = Some(BACK);
    sing(&engine, lineup.clone(), 0.0);
    (engine, lineup)
}

/// And is 3 s in.
fn gliding(dir: &std::path::Path) -> Engine {
    let (engine, _) = mixed_in(dir);
    render(&engine, 4.0);
    engine
}

/// Seconds of "b" played in 2 s.
fn ran(engine: &Engine) -> f64 {
    let from = engine.status().position_s;
    render(engine, 2.0);
    engine.status().position_s - from
}

#[test]
fn the_speed_goes_on_after_the_mix_and_the_mix_does_not() {
    let dir = tempfile::tempdir().unwrap();
    let engine = gliding(dir.path());

    assert_eq!(engine.status().mixing, None, "the mix is over");
    let signal = engine.status().signal.expect("a signal");
    assert!(
        signal.stretched && !signal.between,
        "its tempo, not its pitch"
    );
    assert!((ran(&engine) - 2.0 * FAST).abs() < EVEN_S);
}

#[test]
fn the_glide_waits_out_a_pause_and_an_output_at_another_rate() {
    let dir = tempfile::tempdir().unwrap();
    let engine = gliding(dir.path());

    engine.pause();
    render(&engine, 3.0);
    engine.resume();
    render(&engine, 0.5);
    assert!((ran(&engine) - 2.0 * FAST).abs() < EVEN_S);

    engine.move_to(48_000);
    let from = engine.status().position_s;
    engine.render(96_000).expect("offline");
    let ran = engine.status().position_s - from;
    assert!((ran - 2.0 * FAST).abs() < EVEN_S, "{ran}");
}

/// The music jumps anyway: from there on it is at its own tempo.
#[test]
fn a_seek_ends_the_glide() {
    let dir = tempfile::tempdir().unwrap();
    let engine = gliding(dir.path());

    engine.seek(10.0);
    render(&engine, 0.5);

    assert!((ran(&engine) - 2.0).abs() < EVEN_S);
}

/// Mixed out of at its own tempo, "b" goes on its way: a plan's curves do not carry it.
#[test]
fn a_next_mix_leaves_the_way_back_alone() {
    let dir = tempfile::tempdir().unwrap();
    let c = tone_at(dir.path(), "c", 20, A_HZ);
    let (engine, mut lineup) = mixed_in(dir.path());
    let mut next = Plan::crossfade(4.0, 4.0);
    next.start = 4.0;

    render(&engine, 3.0);
    follow(&engine, &mut lineup, track(&c, "c"), Join::Plan(next));
    render(&engine, 2.0);

    assert!(engine.status().mixing.is_some(), "\"c\" comes in");
    let out = render(&engine, 0.5);
    assert!(at(&out, B_HZ, 0.1) > THERE);
}

/// It ends by itself: at its own tempo, the stretcher let go, the source as it was.
#[test]
fn the_way_back_ends_at_the_songs_own_tempo() {
    let dir = tempfile::tempdir().unwrap();
    let engine = gliding(dir.path());

    render(&engine, 12.0);

    assert!(!engine.status().signal.expect("a signal").stretched);
    assert!((ran(&engine) - 2.0).abs() < EVEN_S);
}

/// The person's tempo plays the whole mix faster: the way back goes on within it.
#[test]
fn the_tempo_button_runs_over_the_way_back() {
    const BUTTON: f64 = 1.5;
    let dir = tempfile::tempdir().unwrap();
    let engine = gliding(dir.path());

    engine.set_tempo(BUTTON);
    render(&engine, 1.0);

    let ran = ran(&engine);
    assert!((ran - 2.0 * BUTTON * FAST).abs() < 0.1, "{ran}");
}
