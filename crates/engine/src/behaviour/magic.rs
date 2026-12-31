//! Klangzauber in the engine: off it changes nothing, its tail rings out after a pause, a
//! stop or a song's end, and then the engine rests.

use klang_dsp::magic::Variant;
use klang_dsp::{DspSettings, Hearing, MagicSettings};

use super::head::{on, turned};
use super::*;
use crate::mix::BLOCK;
use crate::testwav::tone_rated;

/// What counts as heard of a tail (-60 dB) and as silence (-80 dB).
const TAIL: f32 = 1e-3;

fn magic(variant: Option<Variant>, amount: f32) -> DspSettings {
    DspSettings {
        magic: MagicSettings {
            variant,
            room: amount,
            hall: amount,
            old_record: amount,
            dream: amount,
        },
        ..DspSettings::default()
    }
}

fn with(variant: Variant) -> Engine {
    let engine = engine();
    engine.set_dsp(&magic(Some(variant), 1.0));
    engine
}

fn take(engine: &Engine, seconds: f64) -> Vec<f32> {
    render(engine, seconds)
}

fn loudest(samples: &[f32]) -> f32 {
    samples.iter().fold(0.0, |peak, s| peak.max(s.abs()))
}

/// The samples from `seconds` on.
fn from(samples: &[f32], seconds: f64) -> &[f32] {
    &samples[frames(seconds) * 2..]
}

/// The largest step between two frames of a side.
fn step(samples: &[f32]) -> f32 {
    samples
        .chunks(2)
        .collect::<Vec<_>>()
        .windows(2)
        .fold(0.0, |max, w| max.max((w[1][0] - w[0][0]).abs()))
}

#[test]
fn off_or_at_zero_not_a_bit_changes() {
    let dir = tempfile::tempdir().unwrap();
    let a = tone_at(dir.path(), "a", 2, A_HZ);
    let played = |settings: Option<DspSettings>| {
        let engine = engine();
        if let Some(settings) = settings {
            engine.set_dsp(&settings);
        }
        solo(&engine, track(&a, "a"));
        let mut out = take(&engine, 0.5);
        engine.pause();
        out.extend(take(&engine, 0.3));
        engine.resume();
        out.extend(take(&engine, 0.3));
        out
    };

    let plain = played(None);

    assert!(played(Some(magic(None, 1.0))) == plain, "off");
    assert!(
        played(Some(magic(Some(Variant::Dream), 0.0))) == plain,
        "at zero"
    );
}

#[test]
fn the_tail_rings_out_after_a_pause_and_then_rests() {
    let dir = tempfile::tempdir().unwrap();
    let a = tone_at(dir.path(), "a", 6, A_HZ);
    let engine = with(Variant::Hall);

    solo(&engine, track(&a, "a"));
    let _ = take(&engine, 1.0);
    engine.pause();
    let paused = take(&engine, 5.0);

    assert!(
        loudest(&from(&paused, 0.2)[..frames(0.3) * 2]) > TAIL,
        "no tail"
    );
    assert!(from(&paused, 4.0).iter().all(|s| *s == 0.0), "never rests");
    assert!(engine.status().paused);
    // The song waits where the music stopped, not where the tail ended.
    let at = engine.status().position_s;
    assert!((at - 1.0).abs() < 0.05, "at {at}");

    engine.resume();
    let after = take(&engine, 0.5);
    assert!(at_hz(&after, 0.2) > THERE, "nothing after resume");
}

fn at_hz(out: &[f32], seconds: f64) -> f32 {
    at(out, A_HZ, seconds)
}

#[test]
fn a_resume_into_the_tail_does_not_click() {
    let dir = tempfile::tempdir().unwrap();
    let a = tone_at(dir.path(), "a", 6, A_HZ);
    let engine = with(Variant::Dream);

    solo(&engine, track(&a, "a"));
    let playing = take(&engine, 2.0);
    engine.pause();
    let mut around = take(&engine, 0.3);
    engine.resume();
    around.extend(take(&engine, 0.5));
    engine.pause();
    around.extend(take(&engine, 0.01));
    engine.resume();
    around.extend(take(&engine, 0.3));

    let own = step(from(&playing, 1.0));
    let worst = step(&around);
    assert!(worst < own * 1.5, "{worst} against {own}");
}

/// The room of a followed head lies before the hall in the chain: both at once still ring
/// out, then rest.
#[test]
fn the_tail_rings_out_with_a_followed_head_too() {
    let dir = tempfile::tempdir().unwrap();
    let a = tone_at(dir.path(), "a", 6, A_HZ);
    let engine = on(Hearing::Headphones);
    engine.set_dsp(&DspSettings {
        hearing: Hearing::Headphones,
        ..magic(Some(Variant::Hall), 1.0)
    });
    engine.listener().turn(turned(30.0));

    solo(&engine, track(&a, "a"));
    let playing = take(&engine, 2.0);
    assert!(engine.status().signal.expect("a signal").room);
    engine.pause();
    let mut around = take(&engine, 0.3);
    engine.resume();
    around.extend(take(&engine, 0.5));
    engine.pause();
    let paused = take(&engine, 5.0);

    assert!(
        loudest(&from(&paused, 0.2)[..frames(0.3) * 2]) > TAIL,
        "no tail"
    );
    assert!(from(&paused, 4.0).iter().all(|s| *s == 0.0), "never rests");
    // The camera's time counts from here, however long the tail is.
    assert!(engine.status().paused);

    around.extend(paused);
    let own = step(from(&playing, 1.0));
    let worst = step(&around);
    assert!(worst < own * 1.5, "{worst} against {own}");
}

#[test]
fn the_tail_rings_after_a_stop_and_after_a_song_ends() {
    let dir = tempfile::tempdir().unwrap();
    let a = tone_at(dir.path(), "a", 1, A_HZ);

    let engine = with(Variant::Hall);
    solo(&engine, track(&a, "a"));
    let out = take(&engine, 6.0);
    assert!(
        loudest(&from(&out, 1.2)[..frames(0.2) * 2]) > TAIL,
        "no tail after the end"
    );
    assert!(loudest(from(&out, 5.0)) < TAIL / 10.0);

    solo(&engine, track(&a, "a"));
    let _ = take(&engine, 0.5);
    engine.stop();
    let stopped = take(&engine, 5.0);
    assert!(
        loudest(&from(&stopped, 0.2)[..frames(0.2) * 2]) > TAIL,
        "no tail after stop"
    );
    assert!(loudest(from(&stopped, 4.0)) < TAIL / 10.0);
}

#[test]
fn switching_it_in_play_and_seeking_do_not_click() {
    let dir = tempfile::tempdir().unwrap();
    let a = tone_at(dir.path(), "a", 8, A_HZ);
    let engine = engine();

    solo(&engine, track(&a, "a"));
    let mut all = take(&engine, 0.5);
    let wishes = [
        magic(Some(Variant::Hall), 1.0),
        magic(Some(Variant::OldRecord), 1.0),
        magic(Some(Variant::Dream), 0.5),
        magic(None, 0.5),
        magic(Some(Variant::Room), 1.0),
    ];
    for wish in &wishes {
        engine.set_dsp(wish);
        all.extend(take(&engine, 0.5));
    }

    // The tone at its loudest on the way moves this far in a frame; a click jumps further.
    let own = loudest(&all) * std::f32::consts::TAU * A_HZ / RATE as f32;
    assert!(step(&all) < own * 2.0, "{} against {own}", step(&all));

    let before = step(&all);
    engine.seek(4.0);
    let sought = take(&engine, 0.5);
    assert!(step(&sought) <= before.max(own * 2.0), "{}", step(&sought));
}

/// The most a tail may hold a card back: its fade, and a block on either side.
const FADE_S: f64 = 0.3;

/// What leads from a song at the card's rate to one at another.
#[derive(Debug, Clone, Copy)]
enum Way {
    End,
    Skip,
    Stop,
}

/// When the card switched, in seconds from the start of `way`, and what was heard from there.
fn switched(settings: &DspSettings, way: Way) -> (f64, Vec<f32>) {
    let dir = tempfile::tempdir().unwrap();
    let a = tone_rated(dir.path(), "a", RATE, RATE, A_HZ);
    let b = tone_rated(dir.path(), "b", 44_100, 44_100, A_HZ);
    let engine = engine();
    engine.card(&[44_100, RATE], |_| true);
    engine.set_dsp(settings);
    let mut lineup = solo(&engine, track(&a, "a"));
    if let Way::End = way {
        follow(&engine, &mut lineup, track(&b, "b"), Join::Gapless);
    } else {
        let _ = take(&engine, 1.0);
        assert!(engine.switched().is_empty());
    }
    match way {
        Way::End => {}
        Way::Skip => {
            solo(&engine, track(&b, "b"));
        }
        Way::Stop => {
            engine.stop();
            let _ = take(&engine, 0.05);
            solo(&engine, track(&b, "b"));
        }
    }
    let out = take(&engine, 8.0);
    let at = engine.switched()[0].0;
    (at as f64 / f64::from(RATE), out)
}

#[test]
fn a_tail_holds_a_card_back_by_a_short_fade_at_most() {
    for way in [Way::End, Way::Skip, Way::Stop] {
        for variant in Variant::ALL {
            let (plain, _) = switched(&DspSettings::default(), way);
            let (ringing, out) = switched(&magic(Some(variant), 1.0), way);

            let held = ringing - plain;
            let slack = 2.0 * BLOCK as f64 / f64::from(RATE);
            assert!(
                held <= FADE_S + slack,
                "{way:?} {variant:?}: held back {held} s"
            );
            // Down to nothing before the card changes: no click.
            let last = &out[..frames(ringing) * 2];
            let last = loudest(&last[last.len() - frames(0.002) * 2..]);
            assert!(last < TAIL / 10.0, "{way:?} {variant:?}: cut at {last}");
        }
    }
}
