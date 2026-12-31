//! The way back of the song a skip brought in, while the person goes on doing things.

use klang_engine::{Event as EngineEvent, Side, Source};

use super::*;

/// "b" still on its way back, `seconds` of it before its end; "c" is picked and its bars known.
fn near_the_end_of_the_way_back(seconds: f64) -> (Run, String, f64) {
    let (mut run, b) = gliding();
    let back = back_s(&run, &b);
    run.picked("c", Transition::Gapless);
    run.step(Input::Beats(Found::Grid("b".into(), Some(grid(1.9, 100)))));
    run.step(Input::Beats(Found::Head("c".into(), Some(head(1.95)))));
    run.step(Input::Position {
        id: b.clone(),
        seconds: back - seconds,
    });
    (run, b, back)
}

fn leads_out(source: &Source) -> bool {
    source.ramps.iter().any(|ramp| ramp.side == Side::Outgoing)
}

/// Skipped twice, the way back of "b" over while it fades out: it keeps its way out.
#[test]
fn a_way_back_ending_during_the_way_out_leaves_the_way_out() {
    let (mut run, b, back) = near_the_end_of_the_way_back(1.0);
    run.step(Input::Skip);
    assert!(run.core.skip_waits(), "{:?}", run.scene);
    assert!(
        leads_out(&source(&run, "b")),
        "c has its own tempo to reach"
    );

    run.step(Input::Position {
        id: b,
        seconds: back + 0.1,
    });
    let c = source(&run, "c").id;
    run.engine(EngineEvent::Started { id: c });
    run.picked("a", Transition::Gapless);

    assert!(leads_out(&source(&run, "b")), "{:?}", run.scene);
}

#[test]
fn a_pause_and_the_tempo_button_leave_the_way_back() {
    for inputs in [
        vec![Input::Paused, Input::Resumed],
        vec![Input::Tempo(Tempo::of(110))],
    ] {
        let (mut run, b) = gliding();
        run.step(Input::Settings(smart(true)));

        for input in inputs {
            run.step(input);
        }

        assert!(on_way_back(&run.core.scene[0]), "{b}: {:?}", run.core.scene);
    }
}

#[test]
fn a_seek_and_back_to_the_start_end_the_way_back() {
    for input in [Input::Sought(30.0), Input::Back { position_s: 30.0 }] {
        let (mut run, _) = gliding();

        run.step(input);

        assert!(!on_way_back(&run.core.scene[0]), "{:?}", run.core.scene);
    }
}

/// Another transition out of "b" while it is on its way back: both, side by side.
#[test]
fn a_new_transition_leaves_the_way_back() {
    let (mut run, b) = gliding();

    run.picked("c", Transition::Crossfade(CROSSFADE_S));

    let out = source(&run, "b");
    assert_eq!(out.id, b);
    assert!(leads_out(&out) && on_way_back(&out), "{out:?}");
}

/// A mode that takes the song going out over gets the song, not its fade-out.
#[test]
fn a_mode_taking_the_song_going_out_leaves_its_fade_behind() {
    let mut run = known();
    run.step(Input::Skip);
    let b = source(&run, "b").id;
    run.engine(EngineEvent::Started { id: b });

    run.step(Input::Scene {
        parts: vec![voice("a", 1.0)],
        fade_s: 1.0,
    });

    let a = source(&run, "a");
    assert!(a.ramps.is_empty(), "{:?}", a.ramps);
}
