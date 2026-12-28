//! Leaving a mode over a station, and what counts as the connection ends.

use super::*;

#[test]
fn leaving_a_mode_leaves_the_station_alone() {
    let mut run = Run::new();
    let take = tune(&mut run, "x");
    let id = station_source(&run).unwrap();

    // The player page asks this whenever it is made.
    let effects = to_queue(&mut run);
    assert!(!untuned(&effects));
    assert_eq!(run.ids(), [id]);
    assert_eq!(on_air(&run).id, "x");
    news(&mut run, take, News::State(klang_live::State::Playing));
}

#[test]
fn a_mode_without_a_sound_leaves_the_station_alone() {
    let mut run = Run::new();
    tune(&mut run, "x");
    let id = station_source(&run).unwrap();
    run.step(Input::Ambience {
        mode: "garten".into(),
        fade_s: 1.0,
    });
    run.step(Input::FetchFailed {
        piece: Piece::ambience("garten"),
        why: "no sound".into(),
    });
    assert_eq!(run.ids(), [id]);
}

/// A way to disconnect the station and have it connect again.
type Cut = dyn Fn(&mut Run) -> Vec<Effect>;

/// Half a minute of sound counts however the connection ends, not only by breaking off.
#[test]
fn sound_heard_before_a_disconnect_lets_the_reason_be_said_again() {
    let broken =
        |run: &mut Run, take| -> usize { (0..3).map(|_| troubles(&retrying(run, take))).sum() };
    let paused = |run: &mut Run| {
        run.step(Input::Paused);
        run.step(Input::Resumed)
    };
    let lost = |run: &mut Run| lose(run, klang_engine::STREAM_LOST);
    let scene = |run: &mut Run| {
        run.step(Input::Scene {
            parts: vec![voice("v", 1.0)],
            fade_s: 1.0,
        });
        run.local("v");
        to_queue(run)
    };
    let ways: [&Cut; 3] = [&paused, &lost, &scene];

    for (way, cut) in ways.iter().enumerate() {
        let mut run = Run::new();
        let take = tune(&mut run, "x");
        assert_eq!(broken(&mut run, take), 1);
        let id = station_source(&run).unwrap();
        run.step(Input::Position { id, seconds: 40.0 });

        let take = tuned(&cut(&mut run)).unwrap().0;
        assert_eq!(broken(&mut run, take), 1, "way {way}");
    }
}

/// An empty scene, or one whose voice cannot be had, leaves the station the music.
#[test]
fn play_over_a_scene_without_voices_brings_the_station() {
    let empty = |run: &mut Run| {
        run.step(Input::Scene {
            parts: Vec::new(),
            fade_s: 1.0,
        });
    };
    let broken = |run: &mut Run| {
        run.step(Input::Scene {
            parts: vec![voice("v", 1.0)],
            fade_s: 1.0,
        });
        run.step(Input::FetchFailed {
            piece: Piece::Song(song("v")),
            why: "gone".into(),
        });
    };
    let scenes: [&dyn Fn(&mut Run); 2] = [&empty, &broken];

    for (kind, scene) in scenes.iter().enumerate() {
        let mut run = playing_a();
        tune(&mut run, "x");
        scene(&mut run);
        run.step(Input::Paused);
        run.step(Input::Resumed);

        assert!(station_source(&run).is_some(), "scene {kind}");
        assert_eq!(run.ids(), [station_source(&run).unwrap()], "scene {kind}");
    }
}
