//! Paths where a song fails, a pick cannot be fetched or the person chooses anew while
//! a mix runs: the core's scene must stay what the engine plays.

use super::*;

/// a, then b by a crossfade that is over: b leads.
fn mixed_into_b(run: &mut Run) -> String {
    run.playing("a");
    let a = run.id_of("a");
    run.picked("b", Transition::Crossfade(4.0));
    let b = run.id_of("b");
    run.engine(EngineEvent::Started { id: b.clone() });
    run.engine(EngineEvent::Ended { id: a });
    b
}

#[test]
fn a_song_that_came_by_a_mix_fades_out_under_a_fade_start() {
    let mut run = Run::new();
    let b = mixed_into_b(&mut run);
    run.step(Input::Start {
        song: song("x"),
        how: Start::Fade(3.0),
    });
    run.local("x");
    assert!(run.ids().contains(&b), "b was cut: {:?}", run.ids());
}

#[test]
fn a_song_that_came_by_a_mix_is_logged_when_cut() {
    let mut run = Run::new();
    let id = mixed_into_b(&mut run);
    run.step(Input::Position { id, seconds: 1.0 });
    run.step(Input::Start {
        song: song("x"),
        how: Start::Cut,
    });
    let effects = run.local("x");
    assert!(
        effects
            .iter()
            .any(|e| matches!(e, Effect::Listen(song, ..) if song.id == "b"))
    );
}

#[test]
fn a_song_that_came_by_a_mix_sings_on_as_a_voice() {
    let mut run = Run::new();
    let b = mixed_into_b(&mut run);
    run.step(Input::Scene {
        parts: vec![voice("b", 1.0)],
        fade_s: 1.0,
    });
    assert_eq!(run.ids(), [b]);
}

#[test]
fn picks_are_asked_again_after_the_person_chose_anew() {
    let mut run = Run::new();
    run.playing("a");
    let a = run.id_of("a");
    run.engine(EngineEvent::Ended { id: a });
    // The server is gone: every pick fails until the player gives up.
    for _ in 0..=crate::core::PICK_TRIES {
        let ask = *run.asks.last().unwrap();
        run.step(Input::PickFailed {
            ask,
            song: song("b"),
            why: "gone".into(),
        });
    }

    // Back again: the person starts c; c ends, one pick fails.
    run.playing("c");
    let c = run.id_of("c");
    run.engine(EngineEvent::Ended { id: c });
    let asked = run.asks.len();
    let ask = *run.asks.last().unwrap();
    run.step(Input::PickFailed {
        ask,
        song: song("d"),
        why: "gone".into(),
    });
    assert_eq!(run.asks.len(), asked + 1, "not asked again");
}

#[test]
fn the_incoming_song_keeps_its_curve_when_the_outgoing_one_fails() {
    let mut run = Run::new();
    run.playing("a");
    let a = run.id_of("a");
    run.picked("b", Transition::Crossfade(4.0));
    let b = run.id_of("b");
    run.engine(EngineEvent::Started { id: b.clone() });
    run.engine(EngineEvent::Failed {
        id: a,
        why: "cut short".into(),
    });

    let scene = run.scene.clone().unwrap();
    let b = scene.sources.iter().find(|source| source.id == b).unwrap();
    let sides: Vec<Side> = b.ramps.iter().map(|ramp| ramp.side).collect();
    assert_eq!(sides, [Side::Incoming]);
}

#[test]
fn a_started_song_that_cannot_be_fetched_leaves_the_old_one_playing() {
    let mut run = Run::new();
    run.playing("a");
    run.step(Input::Start {
        song: song("b"),
        how: Start::Cut,
    });
    let effects = run.step(Input::FetchFailed {
        piece: Piece::Song(song("b")),
        why: "gone".into(),
    });
    assert!(matches!(emitted(&effects)[0], Event::Failed { .. }));
    assert_eq!(
        run.core.playing(None),
        Some(song("a")),
        "a is no longer the song playing"
    );

    // What follows a is asked with a as the current song, and nothing ends in Idle.
    let current = effects.iter().find_map(|effect| match effect {
        Effect::Ask { current, .. } => Some(current.clone()),
        _ => None,
    });
    assert_eq!(current.flatten().map(|song| song.id), Some("a".into()));
    let ask = *run.asks.last().unwrap();
    let effects = run.step(Input::NothingMore { ask });
    assert!(emitted(&effects).is_empty(), "{effects:?}");
}

#[test]
fn voices_on_their_way_are_not_idle_and_not_replaced() {
    let mut run = Run::new();
    run.playing("a");
    let a = run.id_of("a");
    run.step(Input::Scene {
        parts: vec![voice("v", 1.0)],
        fade_s: 1.0,
    });
    let effects = run.engine(EngineEvent::Ended { id: a });
    assert!(
        !effects.iter().any(|e| matches!(e, Effect::Ask { .. })),
        "{effects:?}"
    );
    let effects = run.engine(EngineEvent::Idle);
    assert!(emitted(&effects).is_empty(), "{effects:?}");

    run.local("v");
    assert_eq!(run.ids(), ["v"]);
}

#[test]
fn a_stopped_song_is_logged() {
    let mut run = Run::new();
    run.playing("a");
    run.step(Input::Position {
        id: run.id_of("a"),
        seconds: 150.0,
    });
    let effects = run.step(Input::Stop);
    assert!(
        effects
            .iter()
            .any(|e| matches!(e, Effect::Listen(song, ..) if song.id == "a"))
    );
}

#[test]
fn a_next_song_failing_before_it_began_does_not_leave_silence() {
    let mut run = Run::new();
    run.playing("a");
    let a = run.id_of("a");
    run.picked("b", Transition::Gapless);
    let b = run.id_of("b");
    run.engine(EngineEvent::Ended { id: a });

    let effects = run.engine(EngineEvent::Failed {
        id: b,
        why: "bad".into(),
    });
    assert!(
        matches!(emitted(&effects).first(), Some(Event::Failed { .. })),
        "{effects:?}"
    );
    assert!(
        effects.iter().any(|e| matches!(e, Effect::Ask { .. })),
        "nothing asked: {effects:?}"
    );
}

/// Cut off before a second of it was heard, as when klang closes the moment it comes in: it
/// was not listened to, and its album must not enter the history with 0 hours.
#[test]
fn a_song_cut_before_it_was_heard_is_not_logged() {
    let mut run = Run::new();
    run.playing("a");
    let effects = run.step(Input::Stop);
    let logged = |effect: &Effect| matches!(effect, Effect::Listen(..));
    assert!(!effects.iter().any(logged), "logged without being heard");
}
