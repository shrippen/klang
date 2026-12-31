//! A plan's speed curve longer than its mix: the tempo glides on over the incoming source.

use klang_dsp::Plan;

use super::*;

const FAST: f64 = 1.05;
/// The engine's position may differ by a block or so.
const EVEN_S: f64 = 0.02;

/// "b" came in over 1 s from "a" and is 3 s in; its speed stays at `FAST` until 9 s.
fn gliding(dir: &std::path::Path) -> Engine {
    let a = tone_at(dir, "a", 4, A_HZ);
    let b = tone_at(dir, "b", 20, B_HZ);
    let engine = engine();
    let mut plan = Plan::crossfade(1.0, 1.0);
    plan.start = 1.0;
    plan.incoming.speed = vec![FAST as f32; 181];

    let mut lineup = solo(&engine, track(&a, "a"));
    follow(&engine, &mut lineup, track(&b, "b"), Join::Plan(plan));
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

/// Mixed out of at its own tempo, "b" keeps the glide: its tone stays where it was.
#[test]
fn a_next_mix_leaves_the_glide_alone() {
    let dir = tempfile::tempdir().unwrap();
    let a = tone_at(dir.path(), "a", 4, A_HZ);
    let b = tone_at(dir.path(), "b", 20, B_HZ);
    let c = tone_at(dir.path(), "c", 20, A_HZ);
    let engine = engine();
    let mut plan = Plan::crossfade(1.0, 1.0);
    plan.start = 1.0;
    plan.incoming.speed = vec![FAST as f32; 181];
    let mut next = Plan::crossfade(4.0, 4.0);
    next.start = 4.0;

    let mut lineup = solo(&engine, track(&a, "a"));
    follow(&engine, &mut lineup, track(&b, "b"), Join::Plan(plan));
    render(&engine, 3.0);
    follow(&engine, &mut lineup, track(&c, "c"), Join::Plan(next));
    render(&engine, 2.0);

    assert!(engine.status().mixing.is_some(), "\"c\" comes in");
    let out = render(&engine, 0.5);
    assert!(at(&out, B_HZ, 0.1) > THERE);
}
