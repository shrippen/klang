//! A head that turns while the music stays where it is, heard offline.

use klang_dsp::{DspSettings, Head, Hearing};

use super::*;
use crate::testwav::music;

pub(super) fn on(hearing: Hearing) -> Engine {
    let config = Config {
        volume: 1.0,
        dsp: DspSettings {
            hearing,
            ..DspSettings::default()
        },
        ..Config::default()
    };
    Engine::offline(config, RATE)
}

pub(super) fn turned(degrees: f32) -> Option<Head> {
    Some(Head {
        yaw: degrees.to_radians(),
        ..Head::default()
    })
}

/// How loud `path` is in the left and the right ear once the head has come to rest.
fn ears(path: &Path, hearing: Hearing, head: Option<Head>) -> [f32; 2] {
    let engine = on(hearing);
    engine.listener().turn(head);
    solo(&engine, track(path, "a"));
    render(&engine, 0.5);
    let out = render(&engine, 2.0);
    [0, 1].map(|ear| {
        let power: f32 = out
            .iter()
            .skip(ear)
            .step_by(2)
            .map(|sample| sample * sample)
            .sum();
        (power / (out.len() / 2) as f32).sqrt()
    })
}

#[test]
fn the_signal_names_the_room_only_where_it_is_heard() {
    let dir = tempfile::tempdir().unwrap();
    let music = music(dir.path(), "a", 4);
    let roomed = |hearing, head| {
        let engine = on(hearing);
        engine.listener().turn(head);
        solo(&engine, track(&music, "a"));
        render(&engine, 0.2);
        engine.status().signal.expect("a signal").room
    };

    assert!(roomed(Hearing::Headphones, turned(0.0)));
    assert!(!roomed(Hearing::Headphones, None));
    assert!(!roomed(Hearing::Speakers, turned(0.0)));
}

#[test]
fn a_head_turned_right_has_the_music_at_its_left() {
    let dir = tempfile::tempdir().unwrap();
    let music = music(dir.path(), "a", 4);
    let [left, right] = ears(&music, Hearing::Headphones, turned(60.0));
    assert!(left > 1.2 * right, "left {left}, right {right}");
    let [left, right] = ears(&music, Hearing::Headphones, turned(-60.0));
    assert!(right > 1.2 * left, "left {left}, right {right}");
}

/// Within 1 dB in sum, and even: switching it on is no jump in level.
#[test]
fn the_room_is_as_loud_as_the_flat_mix() {
    let dir = tempfile::tempdir().unwrap();
    let music = music(dir.path(), "a", 4);
    let flat = ears(&music, Hearing::Headphones, None);
    let room = ears(&music, Hearing::Headphones, turned(0.0));

    let power = |ears: [f32; 2]| ears[0] * ears[0] + ears[1] * ears[1];
    let db = 10.0 * (power(room) / power(flat)).log10();
    assert!(db.abs() < 1.0, "the room is {db} dB from the flat mix");
    let lean = 20.0 * (room[0] / room[1]).log10();
    assert!(lean.abs() < 1.0, "the left ear is {lean} dB louder");
}

#[test]
fn on_speakers_a_head_turns_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let music = music(dir.path(), "a", 4);
    let turned = ears(&music, Hearing::Speakers, turned(60.0));
    assert_eq!(turned, ears(&music, Hearing::Speakers, None));
}

#[test]
fn music_is_flat_to_the_bit_once_the_head_is_let_go() {
    let dir = tempfile::tempdir().unwrap();
    let tone = tone_at(dir.path(), "a", 3, A_HZ);
    let run = |follow: bool| {
        let engine = on(Hearing::Headphones);
        solo(&engine, track(&tone, "a"));
        if follow {
            engine.listener().turn(turned(20.0));
        }
        render(&engine, 0.5);
        engine.listener().turn(None);
        render(&engine, 0.5);
        render(&engine, 0.5)
    };
    assert_eq!(run(true), run(false));
}

#[test]
fn turning_the_head_does_not_click() {
    let dir = tempfile::tempdir().unwrap();
    let tone = tone_at(dir.path(), "a", 4, A_HZ);
    let engine = on(Hearing::Headphones);
    solo(&engine, track(&tone, "a"));
    let mut out = render(&engine, 0.2);
    // Into the room, 90° to one side and back, 30 times a second, and out of it.
    for step in 0..60 {
        let yaw = 90.0 * (step as f32 / 60.0 * std::f32::consts::PI).sin();
        engine.listener().turn(turned(yaw));
        out.extend(render(&engine, 1.0 / 30.0));
    }
    engine.listener().turn(None);
    out.extend(render(&engine, 0.3));

    let peak = out.iter().fold(0.0f32, |peak, x| peak.max(x.abs()));
    let most = peak * std::f32::consts::TAU * A_HZ / RATE as f32;
    let jump = out
        .as_chunks::<4>()
        .0
        .iter()
        .map(|pair| (pair[2] - pair[0]).abs())
        .fold(0.0f32, f32::max);
    assert!(jump < 1.5 * most, "a jump of {jump}, a sine moves {most}");
}
