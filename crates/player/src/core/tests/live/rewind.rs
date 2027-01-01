//! A station held on tape: pause, winding back, live, and titles at the place heard.

use std::time::Duration;

use super::super::super::Taped;
use super::super::super::live::PAUSE_MOST;
use super::*;
use crate::tape::{Gone, TapeSpot};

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
        .any(|effect| matches!(effect, Effect::Hangup(Gone::ForNow)))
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

fn closed(effects: &[Effect]) -> bool {
    let closes = |effect: &Effect| matches!(effect, Effect::Hangup(Gone::ForGood));
    effects.iter().any(closes)
}

fn gone(run: &mut Run, take: u64) -> Vec<Effect> {
    let refusal = klang_live::Refusal::Gone(404);
    let state = klang_live::State::GaveUp(refusal);
    news(run, take, News::State(state))
}

const GONE: &str = "the station is gone (HTTP 404)";

/// The reader tells the engine where the tape ends; the engine says when that is played.
#[test]
fn a_station_gone_fails_once_its_tape_has_played() {
    for behind in [Some(50.0), None] {
        let (mut run, take) = taped_station();
        if let Some(second) = behind {
            seek(&mut run, second);
        }

        let effects = gone(&mut run, take);

        assert!(closed(&effects) && !untuned(&effects));
        assert_eq!(on_air(&run).state, AirState::Playing);
        assert!(!untuned(&wait(&mut run, PAUSE_MOST)));

        let id = station_source(&run).unwrap();
        let effects = run.engine(EngineEvent::Ended { id });
        assert!(untuned(&effects));
        assert_eq!(on_air(&run).state, AirState::Failed);
        assert_eq!(on_air(&run).why, GONE);
    }
}

/// What is left of a gone station's tape may be nothing a decoder opens on.
#[test]
fn a_gone_stations_tape_that_does_not_play_fails_with_its_reason() {
    let (mut run, take) = taped_station();
    gone(&mut run, take);

    lose(&mut run, STREAM_LOST);

    assert_eq!(on_air(&run).state, AirState::Failed);
    assert_eq!(on_air(&run).why, GONE);
}

/// The live button in a pause, also after the reception has ended.
#[test]
fn a_place_chosen_in_a_long_pause_holds() {
    for (chosen, spot, behind) in [
        (7_200.0, TapeSpot::Next, 0.0),
        (3_000.0, TapeSpot::At(3_100.0), 4_200.0),
    ] {
        let (mut run, take) = taped_station();
        run.step(Input::Paused);
        wait(&mut run, Duration::ZERO);
        wait(&mut run, PAUSE_MOST);
        holds(&mut run, take, 100.0, 7_300.0);

        let mut effects = seek(&mut run, chosen);
        effects.extend(run.step(Input::Resumed));

        let last = effects.iter().rev().find_map(|effect| match effect {
            Effect::Replay { spot, .. } => Some(*spot),
            _ => None,
        });
        assert_eq!(last, Some(spot));
        assert!(effects.iter().any(|e| matches!(e, Effect::Redial { .. })));
        assert_eq!(taped(&run).behind_s, behind);
    }
}

#[test]
fn a_tape_lost_in_a_pause_disconnects_it() {
    let (mut run, take) = taped_station();
    run.step(Input::Paused);

    let effects = run.step(Input::Tape { take, held: None });

    assert!(untuned(&effects));
    assert_eq!(on_air(&run).state, AirState::Paused);
    assert!(tuned(&run.step(Input::Resumed)).is_some());
}

/// Short pauses add up.
#[test]
fn what_short_pauses_miss_is_counted() {
    let (mut run, take) = taped_station();

    for pause in 1..=10 {
        run.step(Input::Paused);
        holds(&mut run, take, 0.0, HELD + 1.9 * f64::from(pause));
        run.step(Input::Resumed);
    }

    assert!((taped(&run).behind_s - 19.0).abs() < 0.001);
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

/// Far from its end a gone station's tape is read anew, not given up; not without end.
#[test]
fn a_gone_stations_tape_is_read_anew_far_from_its_end() {
    let (mut run, take) = taped_station();
    seek(&mut run, 5.0);
    gone(&mut run, take);

    for _ in 0..2 {
        let effects = lose(&mut run, STREAM_LOST);
        assert_eq!(replayed(&effects), Some(TapeSpot::At(5.0)));
    }
    let effects = lose(&mut run, STREAM_LOST);

    assert!(untuned(&effects));
    assert_eq!(on_air(&run).state, AirState::Failed);
    assert_eq!(on_air(&run).why, GONE);
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Reception {
    Connects,
    Sends,
    Retries,
    Gone,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Sound {
    Plays,
    Nothing,
    Broke,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Listens {
    Live,
    Behind,
    Paused,
}

fn shown(reception: Reception, sound: Sound, listens: Listens) -> (AirState, String) {
    let (mut run, take) = taped_station();
    match listens {
        Listens::Live => {}
        Listens::Behind => {
            seek(&mut run, 20.0);
        }
        Listens::Paused => {
            run.step(Input::Paused);
            holds(&mut run, take, 0.0, HELD + 30.0);
        }
    }
    let _ = match reception {
        Reception::Connects => news(&mut run, take, News::State(klang_live::State::Connecting)),
        Reception::Sends => Vec::new(),
        Reception::Retries => retrying(&mut run, take),
        Reception::Gone => gone(&mut run, take),
    };
    if sound == Sound::Broke {
        lose(&mut run, STREAM_LOST);
    }

    let heard = match sound {
        Sound::Plays => Heard::Sound,
        Sound::Nothing | Sound::Broke => Heard::Nothing,
    };
    let on = run.core.on_air(heard).expect("a station is on air");
    (on.state, on.why)
}

/// A pause goes first; then what sounds is playing; else the reception has the word.
#[test]
fn what_is_shown_of_a_taped_station() {
    const BUSY: &str = "the station answers HTTP 503";
    let receptions = [
        (Reception::Connects, AirState::Connecting, ""),
        (Reception::Sends, AirState::Buffering, ""),
        (Reception::Retries, AirState::Retrying, BUSY),
        (Reception::Gone, AirState::Failed, GONE),
    ];
    let places = [Listens::Live, Listens::Behind, Listens::Paused];

    for (reception, state, why) in receptions {
        for listens in places {
            for sound in [Sound::Plays, Sound::Nothing, Sound::Broke] {
                let kept = match reception {
                    Reception::Retries => BUSY,
                    _ => "",
                };
                let expected = match (listens, sound) {
                    (Listens::Paused, _) => (AirState::Paused, kept),
                    (_, Sound::Plays) => (AirState::Playing, ""),
                    // Wound back, there is tape left, and it opens in a moment.
                    (Listens::Behind, _) if reception == Reception::Gone => {
                        (AirState::Buffering, "")
                    }
                    _ => (state, why),
                };

                let (shown, told) = shown(reception, sound, listens);

                let case = (reception, sound, listens);
                assert_eq!((shown, told.as_str()), expected, "{case:?}");
            }
        }
    }
}

/// A station that changes its title without end fills neither memory nor the window.
#[test]
fn a_flood_of_titles_is_held_in_bounds() {
    let (mut run, take) = taped_station();
    for n in 0..100 {
        title(&mut run, take, &format!("at once {n}"));
    }
    // The newest of one second counts.
    assert_eq!(taped(&run).marks.len(), 1);
    assert_eq!(taped(&run).marks[0].title, "at once 99");

    for n in 1..=1_000 {
        holds(&mut run, take, 0.0, HELD + f64::from(n) * 2.0);
        title(&mut run, take, &format!("later {n}"));
    }
    let marks = taped(&run).marks;
    assert_eq!(marks.len(), 500);
    assert_eq!(marks[499].title, "later 1000");
}

/// Winding back into a flood finds its titles, not the one before it.
#[test]
fn a_flood_of_titles_leaves_marks_all_along() {
    let (mut run, take) = taped_station();
    title(&mut run, take, "before");
    for n in 1..=40 {
        holds(&mut run, take, 0.0, HELD + f64::from(n) * 0.5);
        title(&mut run, take, &format!("running {n}"));
    }

    let marks = taped(&run).marks;
    assert_eq!(marks.len(), 21, "{marks:?}");
    let apart = marks.windows(2).map(|two| two[1].at_s - two[0].at_s);
    assert!(apart.into_iter().all(|apart| apart <= 1.0), "{marks:?}");
}
