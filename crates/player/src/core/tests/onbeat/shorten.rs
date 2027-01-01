//! "Next" while a transition runs that began by itself: the old song goes, the new one stays.

use super::*;

/// A transition of the player's own runs from "a" into "b", "c" is picked.
fn mixing(tuning: Tuning) -> Run {
    let mut run = listed();
    run.step(Input::Settings(tuning));
    let b = source(&run, "b").id;
    run.engine(EngineEvent::Started { id: b });
    run.picked("c", Transition::Crossfade(CROSSFADE_S));
    run
}

/// "b" alone at its level, "c" at most waiting; "a" gone over `BLEND_S`.
fn shortened(run: &Run) -> bool {
    let scene = run.scene.as_ref().expect("a scene was set");
    let b = source(run, "b");
    let gone = scene.sources.iter().all(|source| source.track.id != "a");
    let full = b.ramps.iter().all(|ramp| ramp.side != Side::Incoming);
    let times =
        |hurry: klang_engine::Hurry| f64::from(hurry.out_s) == BLEND_S && hurry.in_s.is_some();
    gone && full && scene.hurry.is_some_and(times)
}

#[test]
fn a_skip_during_a_transition_of_its_own_only_hurries_the_old_song() {
    for (what, tuning) in [
        ("smart mix", smart(false)),
        ("crossfade", tuned(Loudness::Off, CROSSFADE_S)),
    ] {
        let mut run = mixing(tuning);

        let effects = run.step(Input::Skip);

        assert!(shortened(&run), "{what}: {:?}", run.scene);
        assert_eq!(run.core.playing(None), Some(song("b")), "{what}");
        let logged = |e: &Effect| matches!(e, Effect::Listen(song, _) if song.id == "a");
        assert_eq!(effects.iter().filter(|e| logged(e)).count(), 1, "{what}");

        run.step(Input::Skip);

        assert_eq!(run.core.playing(None), Some(song("c")), "{what}");
    }
}

#[test]
fn a_skip_after_the_transition_goes_on() {
    let mut run = mixing(smart(false));
    let b = source(&run, "b").id;
    run.step(Input::Position {
        id: b,
        seconds: CROSSFADE_S + 0.5,
    });

    run.step(Input::Skip);

    assert_eq!(run.core.playing(None), Some(song("c")));
}

/// Beats known, which of them is a bar's first not: the short blend waits for a beat.
#[test]
fn with_sure_beats_only_a_skip_blends_on_the_next_beat() {
    let mut run = listed();
    run.step(Input::Beats(Found::Grid("a".into(), None)));
    run.step(Input::Beats(Found::Pulse("a".into(), grid(BAR_S, 100))));

    run.step(Input::Skip);

    // 10.3 s, half a second ahead: the beat at 11 s, not the bar line at 12 s.
    assert!(blends_on_bar(&run, 11.0, 0.0), "{:?}", run.scene);
}

/// A jump whose song is still loading, then "next": the song after the one jumped to.
#[test]
fn a_skip_after_a_jump_in_a_transition_goes_past_the_song_jumped_to() {
    let mut run = Run::new();
    run.step(Input::Settings(smart(false)));
    run.step(Input::List {
        songs: ["a", "b", "c", "d", "e"].map(song).to_vec(),
        at: 0,
        how: crate::Start::Cut,
        pause: crate::core::Pause::Keep,
    });
    run.local("a");
    let a = run.id_of("a");
    run.engine(EngineEvent::Started { id: a });
    run.picked("b", Transition::Crossfade(CROSSFADE_S));
    let b = source(&run, "b").id;
    run.engine(EngineEvent::Started { id: b });
    let d = run.core.queue().entries()[3].key;
    run.step(Input::Jump(d));

    run.step(Input::Skip);

    run.local("d");
    run.local("e");
    assert_eq!(run.core.named(None), Some(song("e")), "{:?}", run.scene);
}

/// A song mixing into itself is no next song: "next" goes on as ever.
#[test]
fn a_skip_while_a_repeated_song_mixes_into_itself_goes_to_the_next() {
    for tuning in [smart(false), tuned(Loudness::Off, CROSSFADE_S)] {
        let mut run = listed();
        run.step(Input::Settings(tuning));
        run.step(Input::Edit(Edit::Repeat(Repeat::One)));
        run.picked("a", Transition::Crossfade(CROSSFADE_S));
        let again = run.scene.as_ref().unwrap().sources[1].id.clone();
        run.engine(EngineEvent::Started { id: again });
        run.picked("a", Transition::Crossfade(CROSSFADE_S));

        run.step(Input::Skip);
        run.local("b");

        assert_eq!(run.core.playing(None), Some(song("b")), "{:?}", run.scene);
    }
}
