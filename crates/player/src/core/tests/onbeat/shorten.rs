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
    gone && full && f64::from(scene.glide_s) == BLEND_S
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
