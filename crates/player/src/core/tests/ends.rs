//! What counts as heard of a song at its end: the last place told lags behind what was
//! rendered, all of which is heard.

use std::path::Path;

use klang_engine::{Config, Ending, Engine, Event as EngineEvent};
use klang_navidrome::Scrobble;

use super::{Run, song, voice};
use crate::core::{Effect, Input, Part};
use crate::mixer::Transition;

const RATE: u32 = 48_000;
/// Frames between two looks of the runner at the engine.
const TICK_FRAMES: usize = RATE as usize / 10;

fn listened(effects: &[Effect]) -> Vec<(String, f64)> {
    let heard = |effect: &Effect| match effect {
        Effect::Listen(song, seconds) => Some((song.id.clone(), *seconds)),
        _ => None,
    };
    effects.iter().filter_map(heard).collect()
}

/// A song shorter than the way to the ear ends before its place moved at all.
#[test]
fn a_song_that_ends_by_itself_was_heard_to_its_end() {
    let mut run = Run::new();
    run.playing("a");
    let id = run.id_of("a");
    run.step(Input::Position {
        id: id.clone(),
        seconds: 0.0,
    });
    // All of it is rendered.
    run.step(Input::Ahead(f64::from(song("a").duration_s)));
    run.step(Input::Position {
        id: id.clone(),
        seconds: 0.0,
    });

    let effects = run.engine(EngineEvent::Ended { id });

    let length = f64::from(song("a").duration_s);
    assert_eq!(listened(&effects), [("a".to_string(), length)]);
}

#[test]
fn a_song_mixed_out_was_heard_to_where_the_mix_began() {
    const AT_S: f64 = 99.6;
    const MIX_S: f64 = 100.0;
    let mut run = Run::new();
    run.playing("a");
    run.picked("b", Transition::Crossfade(8.0));
    let (a, b) = (run.id_of("a"), run.id_of("b"));
    run.step(Input::Position {
        id: a.clone(),
        seconds: AT_S,
    });

    run.engine(EngineEvent::Mixing {
        from: a.clone(),
        to: b.clone(),
        from_s: MIX_S,
    });
    run.engine(EngineEvent::Started { id: b });
    let effects = run.engine(EngineEvent::Ended { id: a });

    assert_eq!(listened(&effects), [("a".to_string(), MIX_S)]);
}

fn scrobbled(effects: &[Effect]) -> usize {
    let played = |effect: &&Effect| matches!(effect, Effect::Scrobble(_, Scrobble::Played));
    effects.iter().filter(played).count()
}

/// A 16-bit mono WAV whose header promises `told_s` and which holds `held_s`.
fn cut_short(path: &Path, told_s: u32, held_s: u32) {
    let data = told_s * RATE * 2;
    let mut bytes = b"RIFF".to_vec();
    bytes.extend((36 + data).to_le_bytes());
    bytes.extend(b"WAVEfmt ");
    for field in [16, 0x0001_0001, RATE, RATE * 2, 0x0010_0002] {
        bytes.extend(u32::to_le_bytes(field));
    }
    bytes.extend(b"data");
    bytes.extend(data.to_le_bytes());
    bytes.resize(bytes.len() + (held_s * RATE * 2) as usize, 0);
    std::fs::write(path, bytes).unwrap();
}

/// The engine says `Ended`, not `Failed`, of a file that breaks off.
#[test]
fn a_file_cut_short_counts_what_was_rendered() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("a.wav");
    cut_short(&file, 200, 10);
    let mut run = Run::new();
    run.playing("a");
    let mut scene = run.scene.clone().expect("a scene");
    scene.sources[0].track.path = file;
    let engine = Engine::offline(Config::default(), RATE);
    engine.set(scene);

    let mut effects = Vec::new();
    for _ in 0..200 {
        engine.render(TICK_FRAMES).expect("offline");
        for event in engine.events().try_iter() {
            effects.extend(run.engine(event));
        }
        let status = engine.status();
        let Some(id) = status.playing else {
            continue;
        };
        run.step(Input::Ahead(status.rendered_s - status.position_s));
        run.step(Input::Position {
            id,
            seconds: status.position_s,
        });
    }

    let [(_, seconds)] = &listened(&effects)[..] else {
        panic!("{:?}", listened(&effects));
    };
    assert!((seconds - 10.0).abs() < 0.3, "{seconds} s of 10");
    assert_eq!(scrobbled(&effects), 0);
}

/// Voices played once beside the one the engine follows: never told a place, as before.
#[test]
fn a_voice_that_never_led_counts_nothing() {
    let once = |id: &str, start_s| Part {
        ending: Ending::Once,
        start_s,
        ..voice(id, 1.0)
    };
    let mut run = Run::new();
    run.step(Input::Scene {
        parts: vec![once("v", 0.0), once("w", 190.0)],
        fade_s: 0.0,
    });
    run.local("v");
    run.local("w");
    let w = run.id_of("w");
    run.engine(EngineEvent::Started { id: w.clone() });

    let effects = run.engine(EngineEvent::Ended { id: w });

    assert_eq!(listened(&effects), []);
    assert_eq!(scrobbled(&effects), 0);
}

/// Skipped as its mix began, both still unread: the song counted once already.
#[test]
fn a_late_mixing_and_end_do_not_count_again() {
    let mut run = Run::new();
    run.playing("a");
    run.picked("b", Transition::Crossfade(8.0));
    let (a, b) = (run.id_of("a"), run.id_of("b"));
    run.step(Input::Position {
        id: a.clone(),
        seconds: 190.0,
    });
    let mut effects = run.step(Input::Skip);
    effects.extend(run.local("b"));

    effects.extend(run.engine(EngineEvent::Mixing {
        from: a.clone(),
        to: b.clone(),
        from_s: 192.0,
    }));
    effects.extend(run.engine(EngineEvent::Started { id: b }));
    effects.extend(run.engine(EngineEvent::Ended { id: a }));

    assert_eq!(listened(&effects), [("a".to_string(), 190.0)]);
    assert_eq!(scrobbled(&effects), 1);
}

#[test]
fn a_part_begun_in_the_middle_was_heard_from_there() {
    let mut run = Run::new();
    run.step(Input::Scene {
        parts: vec![Part {
            ending: Ending::Once,
            start_s: 190.0,
            ..voice("v", 1.0)
        }],
        fade_s: 0.0,
    });
    run.local("v");
    let id = run.id_of("v");
    run.engine(EngineEvent::Started { id: id.clone() });
    run.step(Input::Ahead(10.0));
    run.step(Input::Position {
        id: id.clone(),
        seconds: 190.0,
    });

    let effects = run.engine(EngineEvent::Ended { id });

    assert_eq!(listened(&effects), [("v".to_string(), 10.0)]);
}

/// A scene takes over the song playing, naming a start past where it is.
#[test]
fn a_song_taken_over_keeps_what_was_heard_of_it() {
    let mut run = Run::new();
    run.playing("a");
    run.picked("b", Transition::Gapless);
    let b = run.id_of("b");
    run.engine(EngineEvent::Started { id: b.clone() });
    let hear = |run: &mut Run, seconds| {
        let id = b.clone();
        run.step(Input::Position { id, seconds });
    };
    hear(&mut run, 60.0);

    run.step(Input::Scene {
        parts: vec![Part {
            ending: Ending::Once,
            start_s: 150.0,
            ..voice("b", 1.0)
        }],
        fade_s: 0.0,
    });
    assert_eq!(run.id_of("b"), b, "the same source plays on");
    hear(&mut run, 70.0);
    let effects = run.engine(EngineEvent::Ended { id: b.clone() });

    let [(_, seconds)] = &listened(&effects)[..] else {
        panic!("{:?}", listened(&effects));
    };
    assert!((seconds - 70.1).abs() < 0.01, "{seconds} s");
}

/// Skipped as it ended: a place of it still unread.
#[test]
fn a_late_place_of_a_skipped_song_does_not_count_it_again() {
    let mut run = Run::new();
    run.playing("a");
    run.picked("b", Transition::Gapless);
    let a = run.id_of("a");
    let at = |seconds| Input::Position {
        id: a.clone(),
        seconds,
    };
    run.step(at(199.0));
    let mut effects = run.step(Input::Skip);
    effects.extend(run.local("b"));

    effects.extend(run.step(at(199.01)));
    effects.extend(run.engine(EngineEvent::Ended { id: a.clone() }));

    assert_eq!(scrobbled(&effects), 1);
}
