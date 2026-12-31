//! The core's decisions, input by input. Each test is a path the old worker got wrong or
//! a rule the player keeps.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use klang_dsp::Plan;
use klang_engine::{Begin, Ending, Event as EngineEvent, Growing, Scene, Side};
use klang_navidrome::{ReplayGain, Scrobble, Song};

use super::{Core, Effect, Guests, Input, LOST_AGAIN, Outlet, Piece, Tuning};
use crate::mixer::{Made, Transition};
use crate::settings::{Dj, Loudness};
use crate::{Event, Part, Place, Start, Strip};

mod gap;
mod handover;
mod onbeat;

const CROSSFADE_S: f64 = 6.0;

fn tuned(loudness: Loudness, crossfade_s: f64) -> Tuning {
    Tuning {
        loudness,
        crossfade_s,
        ambience: true,
        ..Default::default()
    }
}

fn song(id: &str) -> Song {
    Song {
        id: id.into(),
        duration_s: 200,
        ..Song::default()
    }
}

fn path(id: &str) -> PathBuf {
    PathBuf::from(format!("{id}.flac"))
}

/// A core and the time inputs arrive at.
struct Run {
    core: Core,
    now: Instant,
    /// Asks the chooser got, the last one last.
    asks: Vec<u64>,
    scene: Option<Scene>,
}

impl Run {
    fn new() -> Run {
        Run {
            core: Core::new(tuned(Loudness::Off, CROSSFADE_S)),
            now: Instant::now(),
            asks: Vec::new(),
            scene: None,
        }
    }

    fn step(&mut self, input: Input) -> Vec<Effect> {
        let effects = self.core.step(input, self.now);
        for effect in &effects {
            match effect {
                Effect::Ask { ask, .. } => self.asks.push(*ask),
                Effect::Scene(scene) => self.scene = Some(scene.clone()),
                _ => {}
            }
        }
        effects
    }

    fn engine(&mut self, event: EngineEvent) -> Vec<Effect> {
        self.step(Input::Engine(event))
    }

    fn local(&mut self, id: &str) -> Vec<Effect> {
        self.step(Input::Local {
            piece: Piece::Song(song(id)),
            path: path(id),
            growing: None,
        })
    }

    /// The chooser's answer to the last ask.
    fn picked(&mut self, id: &str, transition: Transition) -> Vec<Effect> {
        let ask = *self.asks.last().expect("the chooser was asked");
        self.step(Input::Picked {
            ask,
            song: song(id),
            path: path(id),
            transition,
            made: Made::Here,
        })
    }

    /// Source ids in the scene, in order.
    fn ids(&self) -> Vec<String> {
        let scene = self.scene.as_ref().expect("a scene was set");
        scene
            .sources
            .iter()
            .map(|source| source.id.clone())
            .collect()
    }

    /// The id of the source playing song `track`.
    fn id_of(&self, track: &str) -> String {
        let scene = self.scene.as_ref().expect("a scene was set");
        let source = scene.sources.iter().find(|source| source.track.id == track);
        source.expect("the song is in the scene").id.clone()
    }

    /// `track` started playing alone: fetched, placed, begun.
    fn playing(&mut self, track: &str) {
        self.step(Input::Start {
            song: song(track),
            how: Start::Cut,
        });
        self.local(track);
        let id = self.id_of(track);
        self.engine(EngineEvent::Started { id });
    }
}

fn emitted(effects: &[Effect]) -> Vec<&Event> {
    effects
        .iter()
        .filter_map(|effect| match effect {
            Effect::Emit(event) => Some(event),
            _ => None,
        })
        .collect()
}

fn fetched(effects: &[Effect]) -> Vec<&str> {
    effects
        .iter()
        .filter_map(|effect| match effect {
            Effect::Fetch(piece) | Effect::Refetch(piece) => Some(piece.id()),
            _ => None,
        })
        .collect()
}

fn voice(id: &str, gain: f32) -> Part {
    Part {
        song: song(id),
        gain,
        start_s: 0.0,
        ending: Ending::Loop,
        place: Place::Flat,
        strip: Strip::default(),
    }
}

#[test]
fn a_song_still_downloading_plays_with_its_handle_and_the_next_does_not() {
    let mut run = Run::new();
    run.step(Input::Start {
        song: song("a"),
        how: Start::Cut,
    });
    let growing = Growing::new();
    run.step(Input::Local {
        piece: Piece::Song(song("a")),
        path: path("a"),
        growing: Some(growing.clone()),
    });
    let scene = run.scene.as_ref().expect("a scene was set");
    assert_eq!(scene.sources[0].track.growing, Some(growing));

    // What follows comes whole: a mix may enter it at once.
    let id = run.id_of("a");
    run.engine(EngineEvent::Started { id });
    run.picked("b", Transition::Gapless);
    let scene = run.scene.as_ref().expect("a scene was set");
    let next = scene.sources.iter().find(|source| source.track.id == "b");
    assert_eq!(next.expect("b is queued").track.growing, None);
}

#[test]
fn a_started_song_plays_once_local_and_asks_what_follows() {
    let mut run = Run::new();
    let effects = run.step(Input::Start {
        song: song("a"),
        how: Start::Cut,
    });
    assert_eq!(fetched(&effects), ["a"]);
    assert!(run.scene.is_none(), "a scene before the file is there");

    run.local("a");
    assert_eq!(run.ids().len(), 1);
    let id = run.id_of("a");
    let effects = run.engine(EngineEvent::Started { id });

    assert_eq!(emitted(&effects), [&Event::Playing(song("a"))]);
    assert!(
        effects
            .iter()
            .any(|e| matches!(e, Effect::Scrobble(_, Scrobble::NowPlaying)))
    );
    assert_eq!(run.asks.len(), 1);
}

#[test]
fn what_follows_waits_for_the_lead_as_its_transition_says() {
    let mut run = Run::new();
    run.playing("a");
    let lead = run.id_of("a");

    let effects = run.picked("b", Transition::Crossfade(4.0));
    assert_eq!(emitted(&effects), [&Event::Next(song("b"), Made::Here)]);

    let scene = run.scene.clone().unwrap();
    let b = &scene.sources[1];
    assert_eq!(
        b.begin,
        Begin::BeforeEnd {
            source: lead.clone(),
            seconds: 4.0
        }
    );
    assert_eq!(b.ramps[0].side, Side::Incoming);
    let a = &scene.sources[0];
    assert_eq!(a.ramps[0].side, Side::Outgoing);
    assert_eq!(a.ramps[0].clock, b.id);
}

#[test]
fn the_next_song_starting_becomes_the_lead_and_the_old_one_is_logged() {
    let mut run = Run::new();
    run.playing("a");
    let a = run.id_of("a");
    run.picked("b", Transition::Gapless);
    let b = run.id_of("b");

    // Gapless as the engine reports it: the next one begins, then the old one ends.
    let effects = run.engine(EngineEvent::Started { id: b.clone() });
    assert_eq!(emitted(&effects), [&Event::Playing(song("b"))]);
    assert_eq!(run.core.playing(None), Some(song("b")));
    assert_eq!(run.asks.len(), 2, "what follows b was not asked");

    let (id, seconds) = (a.clone(), 1.0);
    run.step(Input::Position { id, seconds });
    let effects = run.engine(EngineEvent::Ended { id: a });
    assert!(
        effects
            .iter()
            .any(|e| matches!(e, Effect::Listen(song, _) if song.id == "a"))
    );
    // A scene sent meanwhile may have started "a" again: the engine is told what is left.
    assert_eq!(run.ids(), [b]);
}

/// The library's answer comes after the quick crossfade: an album goes on without one.
#[test]
fn gapless_takes_the_place_of_a_crossfade_already_queued() {
    let mut run = Run::new();
    run.playing("a");
    run.picked("b", Transition::Crossfade(4.0));
    run.picked("b", Transition::Gapless);

    let scene = run.scene.clone().unwrap();
    assert_eq!(scene.sources.len(), 2);
    assert!(scene.sources.iter().all(|source| source.ramps.is_empty()));
}

#[test]
fn a_song_can_follow_itself() {
    let mut run = Run::new();
    run.playing("a");
    run.picked("a", Transition::Crossfade(2.0));

    let ids = run.ids();
    assert_eq!(ids.len(), 2);
    assert_ne!(ids[0], ids[1]);
    let effects = run.engine(EngineEvent::Started { id: ids[1].clone() });
    assert_eq!(emitted(&effects), [&Event::Playing(song("a"))]);
}

#[test]
fn a_plan_whose_mix_point_passed_becomes_a_crossfade() {
    let mut run = Run::new();
    run.playing("a");
    let id = run.id_of("a");
    run.step(Input::Position { id, seconds: 100.0 });
    let plan = Plan {
        pitch: None,
        start: 99.0,
        ..Plan::crossfade(8.0, 8.0)
    };

    let effects = run.picked("b", Transition::Plan(plan));

    let Event::Next(_, made) = emitted(&effects)[0] else {
        panic!("no next");
    };
    assert!(matches!(made, Made::Crossfade { .. }), "{made:?}");
    let b = &run.scene.as_ref().unwrap().sources[1];
    assert!(matches!(b.begin, Begin::BeforeEnd { seconds, .. } if seconds == CROSSFADE_S));
}

/// Picked in time, joining the scene too late: the sleep timer held it out.
#[test]
fn a_mix_point_passed_before_joining_becomes_a_crossfade() {
    let mut run = Run::new();
    run.playing("a");
    run.step(Input::Sleep(super::Sleep::SongEnd));
    let plan = Plan {
        pitch: None,
        start: 99.0,
        ..Plan::crossfade(8.0, 8.0)
    };
    run.picked("b", Transition::Plan(plan));
    let id = run.id_of("a");
    run.step(Input::Position { id, seconds: 100.0 });

    run.step(Input::Sleep(super::Sleep::Off));

    let made = run.core.next().map(|(_, made)| made);
    assert!(matches!(made, Some(Made::Crossfade { .. })), "{made:?}");
    let b = &run.scene.as_ref().unwrap().sources[1];
    assert!(matches!(b.begin, Begin::BeforeEnd { seconds, .. } if seconds == CROSSFADE_S));
}

#[test]
fn asked_again_while_on_its_way_plays_the_last_wish() {
    // X, then Y, then X again before either arrived: X plays, Y never cuts in.
    let mut run = Run::new();
    for id in ["x", "y", "x"] {
        run.step(Input::Start {
            song: song(id),
            how: Start::Cut,
        });
    }
    run.local("y");
    assert!(run.scene.is_none(), "y played though x was asked for last");
    run.local("x");
    assert_eq!(run.scene.as_ref().unwrap().sources[0].track.id, "x");
}

#[test]
fn a_spoiled_lead_is_fetched_again_and_plays_with_what_followed() {
    let mut run = Run::new();
    run.playing("a");
    run.picked("b", Transition::Crossfade(4.0));
    let a = run.id_of("a");

    let effects = run.engine(EngineEvent::Failed {
        id: a,
        why: "cut short".into(),
    });
    assert_eq!(fetched(&effects), ["a"]);
    assert!(
        emitted(&effects).is_empty(),
        "a first failure reported: {effects:?}"
    );
    assert!(run.ids().is_empty(), "b plays in a's place");

    // The engine stops: not the end of the music.
    let effects = run.engine(EngineEvent::Idle);
    assert!(emitted(&effects).is_empty(), "{effects:?}");

    run.local("a");
    let again = run.id_of("a");
    run.engine(EngineEvent::Started { id: again });
    assert_eq!(run.ids().len(), 2, "b no longer follows a");
    assert_eq!(run.core.next().map(|(song, _)| song.id), Some("b".into()));
}

#[test]
fn a_lost_song_is_reported_and_what_follows_plays() {
    let mut run = Run::new();
    run.playing("a");
    run.picked("b", Transition::Crossfade(4.0));
    let a = run.id_of("a");
    run.engine(EngineEvent::Failed {
        id: a,
        why: "cut short".into(),
    });

    let effects = run.step(Input::FetchFailed {
        piece: Piece::Song(song("a")),
        why: "gone".into(),
    });

    assert!(matches!(emitted(&effects)[0], Event::Failed { song, .. } if song.id == "a"));
    assert_eq!(run.scene.as_ref().unwrap().sources[0].track.id, "b");
}

#[test]
fn a_song_broken_when_fresh_is_reported_and_skipped() {
    let mut run = Run::new();
    run.playing("a");
    let a = run.id_of("a");
    run.engine(EngineEvent::Failed {
        id: a,
        why: "bad".into(),
    });
    run.local("a");
    let again = run.id_of("a");
    run.now += Duration::from_secs(1);

    let effects = run.engine(EngineEvent::Failed {
        id: again,
        why: "bad".into(),
    });

    assert!(matches!(emitted(&effects)[0], Event::Failed { song, .. } if song.id == "a"));
    // The chooser was asked when a started: its answer plays at once.
    run.picked("b", Transition::Gapless);
    assert_eq!(run.ids().len(), 1);
    assert_eq!(run.scene.as_ref().unwrap().sources[0].track.id, "b");
}

#[test]
fn idle_only_when_nothing_more_comes() {
    let mut run = Run::new();
    run.playing("a");
    let a = run.id_of("a");

    run.engine(EngineEvent::Ended { id: a });
    let effects = run.engine(EngineEvent::Idle);
    assert!(emitted(&effects).is_empty(), "idle while the chooser picks");

    let ask = *run.asks.last().unwrap();
    let effects = run.step(Input::NothingMore { ask });
    assert_eq!(emitted(&effects), [&Event::Idle]);
}

#[test]
fn a_chooser_with_nothing_left_lets_the_last_song_end_and_idles() {
    let mut run = Run::new();
    run.playing("a");
    let a = run.id_of("a");
    let ask = *run.asks.last().unwrap();

    // The chooser has nothing while a still plays: no transition is planned.
    let effects = run.step(Input::NothingMore { ask });
    assert!(emitted(&effects).is_empty(), "idle while a plays");
    assert_eq!(run.ids(), std::slice::from_ref(&a));

    // a ends by itself: the chooser is not asked again, the player idles.
    let effects = run.engine(EngineEvent::Ended { id: a });
    assert!(
        !effects.iter().any(|e| matches!(e, Effect::Ask { .. })),
        "asked again after the last song: {effects:?}"
    );
    let effects = run.engine(EngineEvent::Idle);
    assert_eq!(emitted(&effects), [&Event::Idle]);
}

#[test]
fn a_spoiled_voice_comes_back_and_a_broken_one_stays_out() {
    let mut run = Run::new();
    run.step(Input::Scene {
        parts: vec![voice("a", 1.0), voice("b", 0.5)],
        fade_s: 1.0,
    });
    run.local("a");
    run.local("b");
    assert_eq!(run.ids().len(), 2);

    let effects = run.engine(EngineEvent::Failed {
        id: "a".into(),
        why: "cut".into(),
    });
    assert_eq!(fetched(&effects), ["a"]);
    assert_eq!(run.ids(), ["b"]);
    run.local("a");
    assert_eq!(run.ids().len(), 2, "the voice did not come back");

    run.now += Duration::from_secs(1);
    let effects = run.engine(EngineEvent::Failed {
        id: "a".into(),
        why: "bad".into(),
    });
    assert!(matches!(emitted(&effects)[0], Event::Failed { .. }));
    run.local("b");
    assert_eq!(run.ids(), ["b"], "the broken voice sings again");
}

#[test]
fn voices_asked_again_and_again_fetch_each_song_once() {
    let mut run = Run::new();
    let mut fetches = Vec::new();
    for _ in 0..4 {
        let effects = run.step(Input::Scene {
            parts: vec![voice("a", 1.0)],
            fade_s: 1.0,
        });
        fetches.extend(fetched(&effects).into_iter().map(str::to_string));
    }
    assert_eq!(fetches, ["a"]);
}

#[test]
fn a_list_over_the_voices_takes_over_when_its_song_is_there() {
    let mut run = Run::new();
    run.step(Input::Scene {
        parts: vec![voice("a", 1.0), voice("b", 0.5)],
        fade_s: 1.0,
    });
    run.local("a");
    run.step(Input::Choose(Vec::new()));

    // A voice arriving late does not join any more.
    run.local("b");
    assert_eq!(run.ids(), ["a"], "a stale voice sings");

    run.picked("c", Transition::Crossfade(3.0));
    let scene = run.scene.clone().unwrap();
    assert_eq!(scene.sources.len(), 1);
    assert_eq!(scene.sources[0].track.id, "c");
    assert_eq!(scene.sources[0].ending, Ending::Once);
    assert_eq!(scene.glide_s, 3.0, "the voices cut instead of fading");
}

#[test]
fn a_skip_takes_what_follows_now() {
    let mut run = Run::new();
    run.playing("a");
    run.step(Input::Skip);
    run.picked("b", Transition::Crossfade(4.0));
    assert_eq!(run.ids().len(), 1);
    assert_eq!(run.scene.as_ref().unwrap().sources[0].track.id, "b");
}

#[test]
fn a_fade_start_leads_the_old_song_out() {
    let mut run = Run::new();
    run.playing("a");
    run.step(Input::Start {
        song: song("b"),
        how: Start::Fade(2.0),
    });
    assert_eq!(run.ids().len(), 1, "a stopped before b was there");

    run.local("b");
    let scene = run.scene.clone().unwrap();
    assert_eq!(scene.sources.len(), 2);
    assert_eq!(scene.sources[0].ramps[0].side, Side::Outgoing);
    assert_eq!(scene.sources[1].ramps[0].side, Side::Incoming);
}

#[test]
fn after_stop_a_late_pick_plays_nothing() {
    let mut run = Run::new();
    run.playing("a");
    run.step(Input::Stop);
    assert!(run.ids().is_empty());
    run.picked("b", Transition::Gapless);
    assert!(run.ids().is_empty());
}

#[test]
fn a_mix_ending_keeps_the_ramp_of_the_song_waiting_next() {
    // A, B mixing; C waits after B. A ends: C still comes in along its curve.
    let mut run = Run::new();
    run.playing("a");
    let a = run.id_of("a");
    run.picked("b", Transition::Crossfade(4.0));
    let b = run.id_of("b");
    run.engine(EngineEvent::Started { id: b });
    run.picked("c", Transition::Crossfade(4.0));
    run.engine(EngineEvent::Ended { id: a });
    let c = run.id_of("c");
    run.engine(EngineEvent::Started { id: c.clone() });
    run.picked("d", Transition::Crossfade(4.0));

    let scene = run.scene.clone().unwrap();
    let c = scene.sources.iter().find(|source| source.id == c).unwrap();
    let sides: Vec<Side> = c.ramps.iter().map(|ramp| ramp.side).collect();
    assert!(sides.contains(&Side::Incoming), "{sides:?}");
}

#[test]
fn a_last_song_broken_when_fresh_ends_in_idle() {
    let mut run = Run::new();
    run.playing("a");
    let a = run.id_of("a");
    run.engine(EngineEvent::Failed {
        id: a,
        why: "bad".into(),
    });
    run.local("a");
    let again = run.id_of("a");
    run.engine(EngineEvent::Started { id: again.clone() });
    run.now += Duration::from_secs(1);
    run.engine(EngineEvent::Failed {
        id: again,
        why: "bad".into(),
    });
    run.engine(EngineEvent::Idle);

    let ask = *run.asks.last().unwrap();
    let effects = run.step(Input::NothingMore { ask });
    assert_eq!(emitted(&effects), [&Event::Idle]);
}

#[test]
fn a_song_that_led_is_named_by_its_song_as_a_voice() {
    let mut run = Run::new();
    run.playing("a");
    run.step(Input::Scene {
        parts: vec![voice("a", 1.0), voice("b", 0.5)],
        fade_s: 1.0,
    });
    run.local("b");
    let engine: Vec<(String, f32, f32)> = run.ids().into_iter().map(|id| (id, 1.0, 1.0)).collect();
    let named: Vec<String> = run
        .core
        .voices(engine)
        .into_iter()
        .map(|(id, ..)| id)
        .collect();
    assert_eq!(named, ["a", "b"]);
}

#[test]
fn a_song_cut_away_is_logged_and_kept_in_the_history() {
    let mut run = Run::new();
    run.playing("a");
    run.step(Input::Position {
        id: run.id_of("a"),
        seconds: 150.0,
    });
    let effects = run.step(Input::Start {
        song: song("b"),
        how: Start::Cut,
    });
    let mut effects = effects;
    effects.extend(run.local("b"));
    assert!(
        effects
            .iter()
            .any(|e| matches!(e, Effect::Listen(song, _) if song.id == "a"))
    );
    assert!(
        effects
            .iter()
            .any(|e| matches!(e, Effect::Scrobble(song, Scrobble::Played) if song.id == "a"))
    );

    let effects = run.step(Input::Choose(Vec::new()));
    let history = effects.iter().find_map(|effect| match effect {
        Effect::Ask { history, .. } => Some(history.clone()),
        _ => None,
    });
    assert_eq!(history, Some(vec![song("a")]));
}

#[test]
fn voices_singing_on_after_the_list_ran_dry_are_not_idle() {
    let mut run = Run::new();
    run.step(Input::Scene {
        parts: vec![voice("a", 1.0)],
        fade_s: 1.0,
    });
    run.local("a");
    run.step(Input::Choose(Vec::new()));
    let ask = *run.asks.last().unwrap();
    let effects = run.step(Input::NothingMore { ask });
    assert!(emitted(&effects).is_empty(), "{effects:?}");
}

#[test]
fn a_started_song_still_on_its_way_plays_when_the_old_one_ends() {
    let mut run = Run::new();
    run.playing("a");
    let a = run.id_of("a");
    run.step(Input::Start {
        song: song("x"),
        how: Start::Cut,
    });
    run.engine(EngineEvent::Ended { id: a });
    run.local("x");
    assert_eq!(run.ids().len(), 1);
    assert_eq!(run.scene.as_ref().unwrap().sources[0].track.id, "x");

    // A late pick of the chooser does not cut it away.
    let x = run.id_of("x");
    run.engine(EngineEvent::Started { id: x.clone() });
    if let Some(&ask) = run.asks.last() {
        run.step(Input::Picked {
            ask,
            song: song("y"),
            path: path("y"),
            transition: Transition::Gapless,
            made: Made::Here,
        });
    }
    assert_eq!(run.ids()[0], x, "x was cut away");
}

#[test]
fn a_pick_that_cannot_be_fetched_is_asked_again_while_nothing_plays() {
    let mut run = Run::new();
    run.playing("a");
    let a = run.id_of("a");
    run.engine(EngineEvent::Ended { id: a });
    let asked = run.asks.len();

    let ask = *run.asks.last().unwrap();
    let effects = run.step(Input::PickFailed {
        ask,
        song: song("b"),
        why: "gone".into(),
    });
    assert!(!emitted(&effects).contains(&&Event::Idle), "{effects:?}");
    assert_eq!(run.asks.len(), asked + 1, "not asked again");
}

#[test]
fn the_outgoing_song_failing_mid_mix_keeps_the_incoming_one() {
    let mut run = Run::new();
    run.playing("a");
    let a = run.id_of("a");
    run.picked("b", Transition::Crossfade(4.0));
    let b = run.id_of("b");
    run.engine(EngineEvent::Started { id: b.clone() });

    let effects = run.engine(EngineEvent::Failed {
        id: a,
        why: "cut short".into(),
    });
    assert_eq!(run.ids(), [b], "b left with a");
    assert!(
        fetched(&effects).is_empty(),
        "a fetched though nobody wants it"
    );
}

mod ambience;
mod begun;
mod dj;
mod dj_modes;
mod ends;
mod failures;
mod homeward;
mod keep;
mod level;
mod live;
mod mix;
mod outlet;
mod queue;
mod repeat;
mod scene;
mod server;
mod sleep;
mod tempo;

fn gain_of(run: &Run, track: &str) -> f32 {
    let scene = run.scene.as_ref().expect("a scene was set");
    let source = scene.sources.iter().find(|source| source.track.id == track);
    source.expect("the song is in the scene").track.gain_db
}

#[test]
fn a_loudness_change_levels_what_plays_at_once() {
    let mut run = Run::new();
    let leveled = Song {
        gain: Some(ReplayGain {
            track_db: Some(-4.0),
            album_db: Some(-7.0),
            ..ReplayGain::default()
        }),
        ..song("a")
    };
    run.step(Input::Start {
        song: leveled.clone(),
        how: Start::Cut,
    });
    run.step(Input::Local {
        piece: Piece::Song(leveled),
        path: path("a"),
        growing: None,
    });
    assert_eq!(gain_of(&run, "a"), 0.0, "loudness is off");

    let effects = run.step(Input::Settings(tuned(Loudness::Album, CROSSFADE_S)));

    assert!(
        effects.iter().any(|e| matches!(e, Effect::Scene(_))),
        "no scene sent: {effects:?}"
    );
    assert_eq!(gain_of(&run, "a"), -7.0);
}

#[test]
fn a_change_that_levels_nothing_sends_no_scene() {
    let mut run = Run::new();
    run.playing("a");

    let effects = run.step(Input::Settings(tuned(Loudness::Track, CROSSFADE_S + 1.0)));

    assert!(effects.is_empty(), "{effects:?}");
}
