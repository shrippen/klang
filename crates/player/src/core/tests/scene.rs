//! A mode's own scene: parts that play once, sound from a place, through a strip.

use klang_dsp::{Place, Position, Strip};

use super::*;

/// `id` at full level, once, at `place`, through `strip`.
fn part(id: &str, place: Place, strip: Strip) -> Part {
    Part {
        ending: Ending::Once,
        place,
        strip,
        ..voice(id, 1.0)
    }
}

const RIGHT: Place = Place::At(Position {
    x: 2.0,
    y: 0.0,
    z: 0.0,
});

#[test]
fn a_parts_place_and_strip_reach_the_engine() {
    let mut run = Run::new();
    let strip = Strip {
        lowpass_hz: Some(400.0),
        ..Strip::default()
    };
    run.step(Input::Scene {
        parts: vec![part("a", RIGHT, strip)],
        fade_s: 0.5,
    });
    run.local("a");

    let scene = run.scene.as_ref().expect("a scene was set");
    let source = &scene.sources[0];
    assert_eq!(source.place, RIGHT);
    assert_eq!(source.strip, strip);
    assert_eq!(source.ending, Ending::Once);
}

#[test]
fn a_part_moved_keeps_its_source() {
    let mut run = Run::new();
    run.step(Input::Scene {
        parts: vec![part("a", Place::Flat, Strip::default())],
        fade_s: 0.5,
    });
    run.local("a");
    let a = run.id_of("a");
    run.engine(EngineEvent::Started { id: a.clone() });

    run.step(Input::Scene {
        parts: vec![part("a", RIGHT, Strip::default())],
        fade_s: 0.5,
    });
    assert_eq!(run.ids(), [a]);
    assert_eq!(run.scene.as_ref().unwrap().sources[0].place, RIGHT);
}

#[test]
fn a_part_played_once_does_not_come_back() {
    let mut run = Run::new();
    run.step(Input::Scene {
        parts: vec![part("a", Place::Flat, Strip::default()), voice("b", 0.5)],
        fade_s: 0.5,
    });
    run.local("a");
    let a = run.id_of("a");
    run.engine(EngineEvent::Started { id: a.clone() });
    run.engine(EngineEvent::Ended { id: a });

    // Another part arrives: the scene is set anew, without the one that ended.
    run.local("b");
    assert_eq!(run.ids(), ["b"]);
}

#[test]
fn a_scene_played_to_its_end_is_idle() {
    let mut run = Run::new();
    run.step(Input::Scene {
        parts: vec![part("a", RIGHT, Strip::default())],
        fade_s: 0.5,
    });
    run.local("a");
    let a = run.id_of("a");
    run.engine(EngineEvent::Started { id: a.clone() });
    run.engine(EngineEvent::Ended { id: a });

    let effects = run.engine(EngineEvent::Idle);
    assert_eq!(emitted(&effects), [&Event::Idle]);
}

#[test]
fn a_song_started_over_parts_fades_them_out() {
    let mut run = Run::new();
    run.step(Input::Scene {
        parts: vec![part("a", RIGHT, Strip::default())],
        fade_s: 0.5,
    });
    run.local("a");
    let a = run.id_of("a");
    run.engine(EngineEvent::Started { id: a });

    run.step(Input::Start {
        song: song("x"),
        how: Start::Fade(3.0),
    });
    run.local("x");
    let scene = run.scene.as_ref().expect("a scene was set");
    assert_eq!(run.ids().len(), 1, "the part is not left out to glide");
    assert_eq!(scene.glide_s, 3.0);
}

#[test]
fn a_part_played_once_stays_over_when_the_scene_is_sent_again() {
    let mut run = Run::new();
    let scene = || Input::Scene {
        parts: vec![part("a", Place::Flat, Strip::default()), voice("b", 0.5)],
        fade_s: 0.5,
    };
    run.step(scene());
    run.local("a");
    run.local("b");
    let a = run.id_of("a");
    run.engine(EngineEvent::Started { id: a.clone() });
    run.engine(EngineEvent::Ended { id: a });

    // A mode moving its parts sends the same list again and again.
    run.step(scene());
    assert_eq!(run.ids(), ["b"], "the part played once began again");

    // Left out once, it plays anew when the mode lists it again.
    run.step(Input::Scene {
        parts: vec![voice("b", 0.5)],
        fade_s: 0.5,
    });
    run.step(scene());
    assert_eq!(run.ids().len(), 2, "listed anew, it did not play");
}

#[test]
fn a_song_twice_in_a_scene_sounds_once() {
    let mut run = Run::new();
    run.step(Input::Scene {
        parts: vec![part("a", RIGHT, Strip::default()), voice("a", 0.5)],
        fade_s: 0.5,
    });
    run.local("a");
    let scene = run.scene.as_ref().expect("a scene was set");
    assert_eq!(run.ids(), ["a"]);
    assert_eq!(scene.sources[0].place, RIGHT, "the first part counts");
}
