//! The station of the run before comes back.

use super::*;

fn ambient(run: &mut Run) {
    run.step(Input::Ambience {
        mode: "garten".into(),
        fade_s: 1.0,
    });
    run.arrive(Piece::ambience("garten").id());
}

#[test]
fn under_an_ambience_it_waits_for_the_way_back() {
    let mut run = Run::new();
    ambient(&mut run);
    let sounding = run.ids();

    let effects = run.step(Input::LiveBack(radio("x"), RadioOrigin::Server));
    assert!(tuned(&effects).is_none());
    assert_eq!(run.ids(), sounding);
    assert_eq!(run.core.ambient(), Some("garten"));
    assert_eq!(run.core.air_waits().map(|air| air.id), Some("x".into()));
    assert!(!run.core.rests(), "music comes back");

    let effects = to_queue(&mut run);
    assert!(tuned(&effects).is_some());
    assert_eq!(on_air(&run).id, "x");
}

#[test]
fn with_nothing_over_it_it_plays() {
    let mut run = Run::new();
    let effects = run.step(Input::LiveBack(radio("x"), RadioOrigin::Server));
    assert!(tuned(&effects).is_some());
    assert_eq!(run.core.air_waits().map(|air| air.id), None);
}

/// A song still heard under the mode was chosen meanwhile: station and song never both.
#[test]
fn a_song_under_the_scene_keeps_the_station_away() {
    let mut run = playing_a();
    run.step(Input::Ambience {
        mode: "garten".into(),
        fade_s: 1.0,
    });
    run.step(Input::LiveBack(radio("x"), RadioOrigin::Server));
    assert_eq!(run.core.air_waits().map(|air| air.id), None);
}
