//! A skip that does not mix on the beat: it blends over, on the bar or at once.

use klang_navidrome::ReplayGain;
use klang_navidrome::Song;

use super::*;
use crate::core::Piece;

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
            run.step(Input::Measured {
                id,
                length_s: BAR_AHEAD_S,
            });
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

/// A head whose first bar lies `first_s` into its song.
fn late_head(bar_s: f64, first_s: f64) -> EndBeats {
    EndBeats {
        downbeats: (0..9).map(|k| first_s + k as f64 * bar_s).collect(),
        ..head(bar_s)
    }
}

/// The 0.1 s are for the scene of the blend alone: later ones open their songs at once.
#[test]
fn the_blends_glide_is_not_kept_for_later_scenes() {
    let mut run = listed();
    run.step(Input::Skip);
    assert!(run.scene.as_ref().unwrap().glide_s > 0.0);

    let b = source(&run, "b").id;
    run.engine(EngineEvent::Started { id: b });
    run.picked("c", Transition::Gapless);

    assert_eq!(run.scene.as_ref().unwrap().glide_s, 0.0);
    assert_eq!(run.scene.as_ref().unwrap().hurry, None);
}

/// Taken over on the bar from a second well into it, "b" has still only just begun: skipped
/// again, "a" is the one that goes out.
#[test]
fn a_skip_just_after_a_late_entry_keeps_the_song_going_out() {
    // A short blend (tempos apart) and a mix of two bars.
    for (bar_s, first_s) in [(1.6, 0.6), (BAR_S, 2.1)] {
        let mut run = listed();
        analysed(&mut run, grid(BAR_S, 100), late_head(bar_s, first_s));
        run.step(Input::Skip);
        let b = source(&run, "b").id;
        run.engine(EngineEvent::Started { id: b.clone() });
        run.step(Input::Position {
            id: b,
            seconds: first_s + 0.1,
        });
        run.picked("c", Transition::Gapless);

        run.step(Input::Skip);

        assert!(blends(&run, "a", "c"), "{first_s}: {:?}", run.scene);
    }
}

/// What lies before the second a song comes in at was not heard.
#[test]
fn a_song_mixed_in_is_logged_from_where_it_came_in() {
    let mut run = listed();
    analysed(&mut run, grid(BAR_S, 100), late_head(BAR_S, 2.1));
    run.step(Input::Skip);
    let b = source(&run, "b").id;
    run.engine(EngineEvent::Started { id: b.clone() });
    run.step(Input::Position {
        id: b,
        seconds: 5.1,
    });

    let effects = run.step(Input::Stop);

    let heard = effects.iter().find_map(|effect| match effect {
        Effect::Listen(song, heard) if song.id == "b" => Some(*heard),
        _ => None,
    });
    assert!(
        (heard.expect("b is logged") - 3.0).abs() < 1e-6,
        "{heard:?}"
    );
}

/// "b" skipped while it glides back to its tempo: it goes on gliding as it blends out, "c"
/// comes as it is.
#[test]
fn a_skip_on_the_way_back_blends_and_leaves_the_way_back() {
    let (mut run, b) = gliding();
    run.picked("c", Transition::Gapless);

    run.step(Input::Skip);

    assert!(blends(&run, "b", "c"), "{:?}", run.scene);
    assert!(on_way_back(&source(&run, "b")), "{b}");
    assert!(!on_way_back(&source(&run, "c")));
}

const TRACK_DB: [f32; 2] = [-4.0, -9.0];

fn levelled(id: &str, track_db: f32) -> Song {
    Song {
        gain: Some(ReplayGain {
            track_db: Some(track_db),
            ..ReplayGain::default()
        }),
        ..song(id)
    }
}

/// Both songs of a blend keep their own loudness correction, at once and on the bar.
#[test]
fn a_blend_levels_each_song_by_itself() {
    for on_the_bar in [false, true] {
        let mut run = Run::new();
        run.step(Input::Settings(Tuning {
            skip: Some(Style::default()),
            ..tuned(Loudness::Track, CROSSFADE_S)
        }));
        let songs = [levelled("a", TRACK_DB[0]), levelled("b", TRACK_DB[1])];
        run.step(Input::List {
            songs: songs.to_vec(),
            at: 0,
            how: crate::Start::Cut,
            pause: crate::core::Pause::Keep,
        });
        run.step(Input::Local {
            piece: Piece::Song(songs[0].clone()),
            path: "a.flac".into(),
            growing: None,
        });
        let id = run.id_of("a");
        run.engine(EngineEvent::Started { id });
        let ask = *run.asks.last().expect("asked");
        run.step(Input::Picked {
            ask,
            song: songs[1].clone(),
            path: "b.flac".into(),
            transition: Transition::Crossfade(CROSSFADE_S),
            made: Made::Here,
        });
        seen(&mut run, AT_S);
        if on_the_bar {
            analysed(&mut run, grid(BAR_S, 100), head(1.6));
        }

        run.step(Input::Skip);

        let gains = [source(&run, "a"), source(&run, "b")].map(|s| s.track.gain_db);
        assert_eq!(gains, TRACK_DB, "{on_the_bar}");
    }
}

/// The length of the crossfade that takes "a" out and "b" in.
fn blend_s(run: &Run) -> f64 {
    let b = source(run, "b");
    let ramp = b.ramps.iter().find(|r| r.side == Side::Incoming);
    ramp.expect("b comes along a plan").plan.length
}

/// A blend lasts no longer than the song going out, at once and on the bar, and a short
/// moment at least.
#[test]
fn a_blend_is_no_longer_than_what_is_left() {
    // (seconds "a" is long, bars known, seconds the blend lasts, on the bar)
    let cases = [
        (AT_S + 0.3, false, 0.3, false),
        (AT_S + 0.01, false, 0.1, false),
        (BAR_AHEAD_S + 0.5, true, 0.5, true),
        (BAR_AHEAD_S + 0.05, true, 1.0, false),
    ];
    for (length_s, bars, seconds, on_bar) in cases {
        let mut run = listed();
        if bars {
            analysed(&mut run, grid(BAR_S, 100), head(1.6));
        }
        let id = run.id_of("a");
        run.step(Input::Measured { id, length_s });

        run.step(Input::Skip);

        assert!(
            (blend_s(&run) - seconds).abs() < 1e-6,
            "{length_s}: {}",
            blend_s(&run)
        );
        assert_eq!(run.core.skip_waits(), on_bar, "{length_s}");
    }
}
