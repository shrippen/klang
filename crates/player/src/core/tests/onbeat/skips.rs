//! A skip that does not mix on the beat: it blends over, on the bar or at once.

use super::*;

/// The bar is known, a mix on it is not to be had: one second on the bar line.
#[test]
fn where_no_mix_fits_a_skip_blends_on_the_bar() {
    let cases: [(Case, f64); 3] = [
        (
            ("no head", |run| {
                let found = Found::Grid("a".into(), Some(grid(BAR_S, 100)));
                run.step(Input::Beats(found));
            }),
            0.0,
        ),
        (
            ("tempos apart", |run| {
                analysed(run, grid(BAR_S, 100), head(1.6))
            }),
            B_FIRST_S,
        ),
        (
            ("too few bars to mix over", |run| {
                analysed(run, grid(BAR_S, 7), head(BAR_S))
            }),
            B_FIRST_S,
        ),
    ];
    for ((case, set), entry) in cases {
        let mut run = listed();
        set(&mut run);

        run.step(Input::Skip);

        assert!(
            blends_on_bar(&run, BAR_AHEAD_S, entry),
            "{case}: {:?}",
            run.scene
        );
    }
}

/// No bar of the song playing to wait for: at once.
#[test]
fn without_bars_of_the_song_playing_a_skip_blends_at_once() {
    let cases: [Case; 3] = [
        ("no grid", |run| {
            run.step(Input::Beats(Found::Head("b".into(), Some(head(BAR_S)))));
        }),
        ("the outro has no bars", |run| {
            analysed(run, grid(BAR_S, 5), head(BAR_S))
        }),
        ("the song ends before the bar", |run| {
            analysed(run, grid(BAR_S, 100), head(1.6));
            let id = run.id_of("a");
            run.step(Input::Measured { id, length_s: 12.5 });
        }),
    ];
    for (case, set) in cases {
        let mut run = listed();
        set(&mut run);

        run.step(Input::Skip);

        assert!(blends(&run, "a", "b"), "{case}: {:?}", run.scene);
    }
}

#[test]
fn without_smart_mix_a_skip_cuts_as_ever() {
    let mut run = known();
    run.step(Input::Settings(tuned(Loudness::Off, CROSSFADE_S)));

    run.step(Input::Skip);

    assert!(cut_to_b(&run), "{:?}", run.scene);
}

/// Pressed three times before anything more was heard: one song out, one in, and the ones
/// between are gone.
#[test]
fn skips_in_a_row_never_pile_songs_up() {
    let mut run = listed();
    run.step(Input::Skip);
    run.picked("c", Transition::Gapless);

    run.step(Input::Skip);

    assert!(blends(&run, "a", "c"), "{:?}", run.scene);

    // Once "c" is the louder one, it is what goes out.
    let c = source(&run, "c").id;
    run.engine(EngineEvent::Started { id: c.clone() });
    run.step(Input::Position {
        id: c,
        seconds: 0.7,
    });
    run.picked("a", Transition::Gapless);
    run.step(Input::Skip);

    assert!(blends(&run, "c", "a"), "{:?}", run.scene);
}

/// "b" is the queue's next but not picked yet: it blends in once it is there, if "a" still
/// plays.
#[test]
fn a_next_song_still_loading_blends_in_while_the_old_one_plays() {
    for (ran_out, what) in [(false, "a plays"), (true, "a ran out")] {
        let mut run = Run::new();
        run.step(Input::Settings(smart(false)));
        run.step(Input::List {
            songs: vec![song("a"), song("b")],
            at: 0,
            how: crate::Start::Cut,
            pause: crate::core::Pause::Keep,
        });
        run.local("a");
        let id = run.id_of("a");
        run.engine(EngineEvent::Started { id: id.clone() });
        seen(&mut run, AT_S);
        run.step(Input::Skip);
        if ran_out {
            run.engine(EngineEvent::Ended { id });
        }

        run.local("b");

        match ran_out {
            true => assert!(cut_to_b(&run), "{what}: {:?}", run.scene),
            false => assert!(blends(&run, "a", "b"), "{what}: {:?}", run.scene),
        }
    }
}

/// The radio has yet to choose: the same, as soon as its pick is there.
#[test]
fn a_pick_that_comes_after_the_skip_blends_in() {
    let mut run = Run::new();
    run.step(Input::Settings(smart(false)));
    run.playing("a");
    run.step(Input::Skip);
    assert!(!run.core.skip_waits());

    run.picked("b", Transition::Crossfade(CROSSFADE_S));

    assert!(blends(&run, "a", "b"), "{:?}", run.scene);
}

#[test]
fn a_pause_while_the_skips_song_loads_cuts() {
    let mut run = Run::new();
    run.step(Input::Settings(smart(false)));
    run.playing("a");
    run.step(Input::Skip);
    run.step(Input::Paused);

    run.picked("b", Transition::Crossfade(CROSSFADE_S));

    assert!(cut_to_b(&run), "{:?}", run.scene);
}
