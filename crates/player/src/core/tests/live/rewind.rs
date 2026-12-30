//! A station held on tape: pause, winding back, live, and titles at the place heard.

use std::time::Duration;

use super::super::super::Taped;
use super::super::super::live::PAUSE_MOST;
use super::*;
use crate::tape::TapeSpot;

/// Seconds the tape holds as most tests begin.
const HELD: f64 = 60.0;

fn replayed(effects: &[Effect]) -> Option<TapeSpot> {
    effects.iter().find_map(|effect| match effect {
        Effect::Replay { spot, .. } => Some(*spot),
        _ => None,
    })
}

fn hung_up(effects: &[Effect]) -> bool {
    effects
        .iter()
        .any(|effect| matches!(effect, Effect::Hangup))
}

fn holds(run: &mut Run, take: u64, from: f64, to: f64) -> Vec<Effect> {
    let held = Some((from, to));
    run.step(Input::Tape { take, held })
}

/// A station that was heard from its start for [`HELD`] seconds.
fn taped_station() -> (Run, u64) {
    let mut run = Run::new();
    let take = tune(&mut run, "x");
    news(&mut run, take, News::State(klang_live::State::Playing));
    holds(&mut run, take, 0.0, HELD);
    heard_for(&mut run, HELD);
    (run, take)
}

fn heard_for(run: &mut Run, seconds: f64) -> Vec<Effect> {
    let id = station_source(run).expect("the station is in the scene");
    run.step(Input::Position { id, seconds })
}

fn taped(run: &Run) -> Taped {
    on_air(run).tape.expect("held on tape")
}

fn seek(run: &mut Run, seconds: f64) -> Vec<Effect> {
    run.step(Input::Sought(seconds))
}

fn wait(run: &mut Run, time: Duration) -> Vec<Effect> {
    run.now += time;
    run.step(Input::Tick)
}

#[test]
fn a_pause_keeps_the_reception_and_the_place() {
    let (mut run, take) = taped_station();
    let source = station_source(&run).unwrap();

    let effects = run.step(Input::Paused);

    assert!(!untuned(&effects) && tuned(&effects).is_none());
    assert_eq!(station_source(&run), Some(source.clone()));
    assert_eq!(on_air(&run).state, AirState::Paused);

    holds(&mut run, take, 0.0, HELD + 30.0);
    assert_eq!(taped(&run).behind_s, 30.0);
    assert_eq!(taped(&run).held_s, HELD + 30.0);

    let effects = run.step(Input::Resumed);
    assert!(tuned(&effects).is_none() && replayed(&effects).is_none());
    assert_eq!(station_source(&run), Some(source));
    assert_eq!(on_air(&run).state, AirState::Playing);
    assert_eq!(taped(&run).behind_s, 30.0);
}

#[test]
fn what_is_heard_live_is_not_behind() {
    let (mut run, take) = taped_station();
    holds(&mut run, take, 0.0, HELD + 4.0);

    assert_eq!(taped(&run).behind_s, 0.0);
}

#[test]
fn a_seek_reads_the_tape_from_there() {
    let (mut run, take) = taped_station();
    holds(&mut run, take, 10.0, HELD);
    let before = station_source(&run).unwrap();

    let effects = seek(&mut run, 20.0);

    assert_eq!(replayed(&effects), Some(TapeSpot::At(30.0)));
    assert!(!untuned(&effects) && tuned(&effects).is_none());
    assert_ne!(station_source(&run).unwrap(), before);
    assert_eq!(taped(&run).behind_s, HELD - 30.0);
    heard_for(&mut run, 5.0);
    assert_eq!(taped(&run).behind_s, HELD - 35.0);
}

#[test]
fn a_seek_to_the_end_is_live() {
    let (mut run, take) = taped_station();
    seek(&mut run, 20.0);

    let effects = seek(&mut run, HELD);

    assert_eq!(replayed(&effects), Some(TapeSpot::Live));
    assert_eq!(taped(&run).behind_s, 0.0);
    holds(&mut run, take, 0.0, HELD + 9.0);
    assert_eq!(taped(&run).behind_s, 0.0);
}

#[test]
fn a_seek_while_paused_stays_paused() {
    let (mut run, _) = taped_station();
    run.step(Input::Paused);

    let effects = seek(&mut run, 20.0);

    assert_eq!(replayed(&effects), Some(TapeSpot::At(20.0)));
    assert!(!effects.iter().any(|e| matches!(e, Effect::Resume)));
    assert_eq!(on_air(&run).state, AirState::Paused);
    assert_eq!(taped(&run).behind_s, HELD - 20.0);
}

#[test]
fn a_long_pause_ends_the_reception_and_play_goes_on_from_the_oldest() {
    let (mut run, take) = taped_station();
    run.step(Input::Paused);
    wait(&mut run, Duration::ZERO);
    assert!(!hung_up(&wait(&mut run, PAUSE_MOST / 2)));
    assert!(hung_up(&wait(&mut run, PAUSE_MOST / 2)));
    assert!(!hung_up(&wait(&mut run, PAUSE_MOST)), "asked twice");
    holds(&mut run, take, 100.0, 7_300.0);

    let effects = run.step(Input::Resumed);

    assert_eq!(replayed(&effects), Some(TapeSpot::At(100.0)));
    let redial = effects.iter().find_map(|effect| match effect {
        Effect::Redial { take, .. } => Some(*take),
        _ => None,
    });
    let new = redial.expect("received again");
    assert_ne!(new, take);
    holds(&mut run, new, 100.0, 7_310.0);
    assert_eq!(taped(&run).behind_s, 7_210.0);
}

#[test]
fn a_place_dropped_during_the_pause_is_left_for_the_oldest() {
    let (mut run, take) = taped_station();
    run.step(Input::Paused);
    holds(&mut run, take, HELD + 5.0, HELD + 600.0);

    let effects = run.step(Input::Resumed);

    assert_eq!(replayed(&effects), Some(TapeSpot::At(HELD + 5.0)));
}

/// A title belongs to the place heard, not to what arrives.
#[test]
fn a_title_is_that_of_the_place_heard() {
    let (mut run, take) = taped_station();
    holds(&mut run, take, 0.0, 0.0);
    title(&mut run, take, "Ada - One");
    holds(&mut run, take, 0.0, 30.0);
    title(&mut run, take, "Ada - Two");
    holds(&mut run, take, 0.0, HELD);

    let effects = seek(&mut run, 10.0);
    assert_eq!(on_air(&run).title, "Ada - One");
    let told = |title: &str| Event::Title {
        radio: "x".into(),
        name: "Radio x".into(),
        title: title.into(),
    };
    assert_eq!(emitted(&effects), [&told("Ada - One")]);

    // A new one arrives: not heard yet.
    title(&mut run, take, "Ada - Three");
    assert_eq!(on_air(&run).title, "Ada - One");

    heard_for(&mut run, 25.0);
    assert_eq!(on_air(&run).title, "Ada - Two");
    let marks = taped(&run).marks;
    let marks: Vec<_> = marks.iter().map(|m| (m.at_s, m.title.as_str())).collect();
    assert_eq!(
        marks,
        [
            (0.0, "Ada - One"),
            (30.0, "Ada - Two"),
            (HELD, "Ada - Three")
        ]
    );
}

#[test]
fn a_mode_ends_the_tape() {
    let (mut run, _) = taped_station();

    let effects = run.step(Input::Scene {
        parts: vec![voice("v", 1.0)],
        fade_s: 0.0,
    });
    let more = run.local("v");

    assert!(untuned(&effects) || untuned(&more));
    assert!(run.core.on_air(Heard::Sound).is_none());
}

#[test]
fn a_station_gone_plays_on_until_the_tape_is_through() {
    let (mut run, take) = taped_station();
    seek(&mut run, 50.0);
    let gone = klang_live::State::GaveUp(klang_live::Refusal::Gone(404));

    let effects = news(&mut run, take, News::State(gone));

    assert!(hung_up(&effects) && !untuned(&effects));
    assert_eq!(on_air(&run).state, AirState::Playing);
    heard_for(&mut run, 9.0);
    assert!(!untuned(&wait(&mut run, Duration::ZERO)));
    heard_for(&mut run, 10.0);
    assert!(untuned(&wait(&mut run, Duration::ZERO)));
    assert_eq!(on_air(&run).state, AirState::Failed);
}

#[test]
fn a_lost_stream_is_read_again_from_the_tape() {
    let (mut run, _) = taped_station();
    seek(&mut run, 20.0);
    heard_for(&mut run, 5.0);

    let effects = lose(&mut run, STREAM_LOST);

    assert_eq!(replayed(&effects), Some(TapeSpot::At(25.0)));
    assert!(!untuned(&effects) && tuned(&effects).is_none());
}

/// Nothing is held where no file can be written: as without a tape.
#[test]
fn without_a_tape_a_pause_disconnects() {
    let (mut run, take) = taped_station();
    run.step(Input::Tape { take, held: None });

    let effects = run.step(Input::Paused);

    assert!(untuned(&effects));
    assert_eq!(on_air(&run).tape, None);
}
