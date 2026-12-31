//! Internet radio: the station on air and the queue waiting behind it.

use klang_engine::{STREAM_LOST, Stream};
use klang_navidrome::InternetRadio;

use super::super::live::same_song;
use super::super::{AirState, Edit, Heard, News, OnAir, RadioOrigin, Repeat, Sleep, find_song};
use super::*;
use crate::Rest;

mod comeback;
mod leaving;
mod rewind;

const SECRET: &str = "s3cret";
/// The second the queue's song is at as the station comes.
const AT_S: f64 = 42.0;

fn radio(id: &str) -> InternetRadio {
    InternetRadio {
        id: id.into(),
        name: format!("Radio {id}"),
        stream_url: format!("http://user:{SECRET}@radio.invalid/{id}"),
        home_page: None,
        cover: None,
    }
}

fn tuned(effects: &[Effect]) -> Option<(u64, &Stream)> {
    effects.iter().find_map(|effect| match effect {
        Effect::Tune { take, stream, .. } => Some((*take, stream)),
        _ => None,
    })
}

fn untuned(effects: &[Effect]) -> bool {
    effects
        .iter()
        .any(|effect| matches!(effect, Effect::Untune))
}

fn searched(effects: &[Effect]) -> Option<&str> {
    effects.iter().find_map(|effect| match effect {
        Effect::Search { title, .. } => Some(title.as_str()),
        _ => None,
    })
}

/// No history, scrobble or line in the log.
fn counted(effects: &[Effect]) -> bool {
    effects
        .iter()
        .any(|effect| matches!(effect, Effect::Scrobble(..) | Effect::Listen(..)))
}

fn on_air(run: &Run) -> OnAir {
    run.core.on_air(Heard::Sound).expect("a station is on air")
}

/// The same while nothing of it is heard: as it connects or breaks off.
fn silent(run: &Run) -> OnAir {
    run.core
        .on_air(Heard::Nothing)
        .expect("a station is on air")
}

fn tune(run: &mut Run, id: &str) -> u64 {
    let effects = run.step(Input::Live(radio(id), RadioOrigin::Server));
    tuned(&effects).expect("tuned").0
}

fn news(run: &mut Run, take: u64, news: News) -> Vec<Effect> {
    run.step(Input::OnAir { take, news })
}

fn title(run: &mut Run, take: u64, title: &str) -> Vec<Effect> {
    news(run, take, News::Title(title.into()))
}

/// The station's source in the scene.
fn station_source(run: &Run) -> Option<String> {
    let scene = run.scene.as_ref()?;
    let source = scene
        .sources
        .iter()
        .find(|source| source.track.stream.is_some());
    source.map(|source| source.id.clone())
}

fn lose(run: &mut Run, why: &str) -> Vec<Effect> {
    let id = station_source(run).expect("the station is in the scene");
    run.engine(EngineEvent::Failed {
        id,
        why: why.into(),
    })
}

/// "a" plays at [`AT_S`].
fn playing_a() -> Run {
    let mut run = Run::new();
    run.playing("a");
    let id = run.id_of("a");
    run.step(Input::Position { id, seconds: AT_S });
    run
}

/// The person leaves the station.
fn leave_live(run: &mut Run) -> Vec<Effect> {
    run.step(Input::LeaveLive)
}

/// A mode is left.
fn to_queue(run: &mut Run) -> Vec<Effect> {
    run.step(Input::ToQueue { fade_s: 1.0 })
}

/// The source of "a" and where it starts, if it is in the scene.
fn song_a(run: &Run) -> Option<f64> {
    let scene = run.scene.as_ref()?;
    let source = scene.sources.iter().find(|source| source.track.id == "a");
    source.map(|source| source.start_s)
}

#[test]
fn tuning_leaves_the_queue_waiting_and_connects() {
    let mut run = playing_a();
    let asked = run.asks.len();
    let effects = run.step(Input::Live(radio("x"), RadioOrigin::Server));

    assert!(tuned(&effects).is_some());
    assert_eq!(run.ids(), [station_source(&run).unwrap()]);
    assert_eq!(run.core.queue().waits(), Some(AT_S));
    assert_eq!(run.asks.len(), asked);
    assert_eq!(silent(&run).state, AirState::Connecting);
    assert_eq!(run.core.playing(None), None);
}

#[test]
fn a_title_is_told_once_and_searched_in_the_library() {
    let mut run = Run::new();
    let take = tune(&mut run, "x");
    news(&mut run, take, News::State(klang_live::State::Playing));
    assert_eq!(on_air(&run).state, AirState::Playing);

    let effects = title(&mut run, take, "Vane - Salt Road");
    let told = Event::Title {
        radio: "x".into(),
        name: "Radio x".into(),
        title: "Vane - Salt Road".into(),
    };
    assert_eq!(emitted(&effects), [&told]);
    assert_eq!(searched(&effects), Some("Vane - Salt Road"));
    assert!(emitted(&title(&mut run, take, "Vane - Salt Road")).is_empty());

    // Gone and named again, as over a reconnect: no news.
    title(&mut run, take, "");
    assert!(emitted(&title(&mut run, take, "Vane - Salt Road")).is_empty());

    assert_eq!(searched(&title(&mut run, take, "News at nine")), None);
}

#[test]
fn a_late_hit_or_an_old_connection_changes_nothing() {
    let mut run = Run::new();
    let old = tune(&mut run, "x");
    let take = tune(&mut run, "y");
    assert!(title(&mut run, old, "Vane - Salt Road").is_empty());

    title(&mut run, take, "Vane - Salt Road");
    let found = |title: &str| Input::Found {
        radio: "y".into(),
        title: title.into(),
        song: Some(song("s")),
    };
    run.step(found("Vane - Dry River"));
    assert_eq!(on_air(&run).song, None);
    run.step(found("Vane - Salt Road"));
    assert_eq!(on_air(&run).song, Some(song("s")));
}

#[test]
fn only_the_same_title_by_the_same_artist_counts() {
    let hit = |artist: &str, title: &str| Song {
        artist: artist.into(),
        title: title.into(),
        ..song("s")
    };
    let hits = vec![
        hit("Vane", "Salt Road (live)"),
        hit("Other", "Salt Road"),
        hit("vane", "salt road"),
    ];
    assert_eq!(
        same_song("Vane - Salt Road", hits.clone()),
        Some(hits[2].clone())
    );
    assert_eq!(same_song("Vane - Road", hits.clone()), None);
    assert_eq!(same_song("Salt Road", hits), None);
}

#[test]
fn a_pause_disconnects_and_play_connects_anew() {
    let mut run = Run::new();
    let first = tune(&mut run, "x");
    let source = station_source(&run).unwrap();
    title(&mut run, first, "Vane - Salt Road");

    let effects = run.step(Input::Paused);
    assert!(untuned(&effects));
    assert!(run.ids().is_empty());
    assert_eq!(on_air(&run).state, AirState::Paused);
    assert_eq!(on_air(&run).title, "Vane - Salt Road");

    let effects = run.step(Input::Resumed);
    let (take, _) = tuned(&effects).expect("tuned anew");
    assert_ne!(take, first);
    assert_ne!(station_source(&run).unwrap(), source);
}

#[test]
fn a_lost_stream_is_connected_anew_thrice_at_most() {
    let mut run = Run::new();
    run.step(Input::Live(radio("x"), RadioOrigin::Server));
    let first = station_source(&run).unwrap();

    let effects = lose(&mut run, STREAM_LOST);
    assert!(tuned(&effects).is_some());
    assert_ne!(station_source(&run).unwrap(), first);

    lose(&mut run, STREAM_LOST);
    let effects = lose(&mut run, STREAM_LOST);
    assert!(tuned(&effects).is_none());
    assert!(untuned(&effects));
    assert_eq!(on_air(&run).state, AirState::Failed);
    let why = Event::Trouble("Radio x: the stream keeps breaking off".into());
    assert_eq!(emitted(&effects), [&why]);
}

#[test]
fn half_a_minute_of_sound_ends_the_row_of_losses() {
    let mut run = Run::new();
    run.step(Input::Live(radio("x"), RadioOrigin::Server));
    lose(&mut run, STREAM_LOST);
    lose(&mut run, STREAM_LOST);

    let id = station_source(&run).unwrap();
    run.step(Input::Position { id, seconds: 31.0 });
    let effects = lose(&mut run, STREAM_LOST);
    assert!(tuned(&effects).is_some());
    assert!(tuned(&lose(&mut run, STREAM_LOST)).is_some());
}

#[test]
fn a_station_that_says_no_fails_and_stays_silent_until_asked() {
    let mut run = playing_a();
    let take = tune(&mut run, "x");
    let gone = klang_live::State::GaveUp(klang_live::Refusal::Gone(404));
    let effects = news(&mut run, take, News::State(gone));

    let why = Event::Trouble("Radio x: the station is gone (HTTP 404)".into());
    assert_eq!(emitted(&effects), [&why]);
    assert!(untuned(&effects));
    assert!(run.ids().is_empty());
    assert_eq!(on_air(&run).state, AirState::Failed);
    assert!(tuned(&run.step(Input::Paused)).is_none());
    assert!(tuned(&run.step(Input::Tick)).is_none());
    assert_eq!(on_air(&run).state, AirState::Failed);

    assert!(tuned(&run.step(Input::Resumed)).is_some());
}

#[test]
fn a_source_the_engine_cannot_play_fails_the_station() {
    let mut run = Run::new();
    run.step(Input::Live(radio("x"), RadioOrigin::Server));
    let effects = lose(&mut run, "no audio");
    let why = Event::Trouble("Radio x: no audio".into());
    assert_eq!(emitted(&effects), [&why]);
}

#[test]
fn back_to_the_queue_it_plays_on_at_its_second() {
    let mut run = playing_a();
    tune(&mut run, "x");
    let effects = leave_live(&mut run);

    assert!(untuned(&effects));
    assert_eq!(song_a(&run), Some(AT_S));
    assert_eq!(station_source(&run), None);
    assert!(run.core.on_air(Heard::Sound).is_none());
}

#[test]
fn also_after_another_station_and_a_pause_in_between() {
    let mut run = playing_a();
    tune(&mut run, "x");
    run.step(Input::Paused);
    tune(&mut run, "y");
    leave_live(&mut run);
    assert_eq!(song_a(&run), Some(AT_S));
}

#[test]
fn a_silent_queue_stays_silent_after_the_station() {
    let mut run = playing_a();
    run.step(Input::Stop);
    tune(&mut run, "x");
    leave_live(&mut run);

    assert!(run.ids().is_empty());
    assert_eq!(run.core.queue().waits(), Some(AT_S));
}

#[test]
fn a_paused_queue_comes_back_paused() {
    let mut run = playing_a();
    run.step(Input::Paused);
    let effects = run.step(Input::Live(radio("x"), RadioOrigin::Server));
    assert!(effects.iter().any(|e| matches!(e, Effect::Resume)));

    let effects = leave_live(&mut run);
    assert_eq!(song_a(&run), Some(AT_S));
    assert!(effects.iter().any(|e| matches!(e, Effect::Pause)));
}

#[test]
fn a_song_on_its_way_comes_back_after_the_station() {
    let mut run = Run::new();
    run.step(Input::Start {
        song: song("a"),
        how: Start::Cut,
    });
    tune(&mut run, "x");
    run.local("a");
    assert_eq!(run.ids(), [station_source(&run).unwrap()]);

    leave_live(&mut run);
    assert_eq!(song_a(&run), Some(0.0));
}

#[test]
fn stop_disconnects_and_the_queue_waits() {
    let mut run = playing_a();
    let take = tune(&mut run, "x");
    let effects = run.step(Input::Stop);

    assert!(untuned(&effects));
    assert!(!counted(&effects));
    assert!(run.ids().is_empty());
    assert_eq!(run.core.queue().waits(), Some(AT_S));
    assert!(run.core.on_air(Heard::Sound).is_none());
    assert!(title(&mut run, take, "Vane - Salt Road").is_empty());
    assert!(tuned(&run.step(Input::Resumed)).is_none());
}

#[test]
fn a_song_tapped_replaces_the_station() {
    let mut run = Run::new();
    tune(&mut run, "x");
    let effects = run.step(Input::Start {
        song: song("b"),
        how: Start::Fade(2.0),
    });
    assert!(untuned(&effects));
    assert!(run.ids().is_empty());

    run.local("b");
    assert_eq!(run.ids(), [run.id_of("b")]);
    assert!(run.core.on_air(Heard::Sound).is_none());
}

#[test]
fn a_queue_put_on_lays_the_waiting_one_aside_with_its_second() {
    // Only what the person put on is laid aside.
    let mut run = Run::new();
    run.step(Input::PutOn {
        songs: vec![song("a")],
        at: 0,
        guests: Guests::Never,
    });
    run.local("a");
    let id = run.id_of("a");
    run.engine(EngineEvent::Started { id: id.clone() });
    run.step(Input::Position { id, seconds: AT_S });
    tune(&mut run, "x");
    run.step(Input::PutOn {
        songs: vec![song("b")],
        at: 0,
        guests: Guests::Never,
    });

    let begun = run.core.begun();
    assert_eq!(begun.len(), 1);
    run.step(Input::TakeUp(begun[0].id));
    run.local("a");
    assert_eq!(song_a(&run), Some(AT_S));
}

#[test]
fn what_follows_a_queue_under_a_station_does_not_end_it() {
    let mut run = playing_a();
    tune(&mut run, "x");
    let asked = run.asks.len();
    let effects = run.step(Input::Choose(vec![song("b")]));

    assert!(!untuned(&effects));
    assert_eq!(run.asks.len(), asked);
    assert_eq!(on_air(&run).id, "x");
}

#[test]
fn a_station_has_no_song_to_skip_or_sleep_after() {
    let mut run = playing_a();
    tune(&mut run, "x");
    let ids = run.ids();

    for input in [
        Input::Skip,
        Input::Back { position_s: 9.0 },
        Input::Sought(9.0),
        Input::Edit(Edit::Repeat(Repeat::All)),
        Input::Sleep(Sleep::SongEnd),
    ] {
        let effects = run.step(input);
        assert!(tuned(&effects).is_none() && !untuned(&effects));
        assert_eq!(run.ids(), ids);
    }
    assert_eq!(run.core.rest(run.now), Rest::Off);
}

#[test]
fn the_sleep_timer_pauses_a_station() {
    let mut run = Run::new();
    tune(&mut run, "x");
    run.step(Input::Sleep(Sleep::After(Duration::from_secs(1))));
    run.now += Duration::from_secs(60);
    let effects = run.step(Input::Tick);
    assert!(effects.iter().any(|e| matches!(e, Effect::Pause)));

    // As the runner does.
    assert!(untuned(&run.step(Input::Paused)));
}

#[test]
fn a_scene_takes_the_stations_place_and_gives_it_back() {
    let mut run = playing_a();
    let take = tune(&mut run, "x");
    let effects = run.step(Input::Scene {
        parts: vec![voice("v", 1.0)],
        fade_s: 1.0,
    });
    // It plays on until the voices are there.
    assert!(!untuned(&effects));

    let effects = run.local("v");
    assert!(untuned(&effects));
    assert!(run.core.on_air(Heard::Sound).is_none());
    assert!(!run.core.rests());
    assert!(title(&mut run, take, "Vane - Salt Road").is_empty());

    let effects = to_queue(&mut run);
    assert!(tuned(&effects).is_some());
    assert_eq!(run.ids(), [station_source(&run).unwrap()]);

    leave_live(&mut run);
    assert_eq!(song_a(&run), Some(AT_S));
}

#[test]
fn a_station_paused_before_a_mode_comes_back_paused() {
    let mut run = Run::new();
    tune(&mut run, "x");
    run.step(Input::Paused);
    run.step(Input::Ambience {
        mode: "feuer".into(),
        fade_s: 1.0,
    });
    run.step(Input::Local {
        piece: Piece::Ambience {
            mode: "feuer".into(),
            key: "ambience:feuer".into(),
        },
        path: path("feuer"),
        growing: None,
    });
    assert!(run.core.rests());

    let effects = to_queue(&mut run);
    assert!(tuned(&effects).is_none());
    assert!(effects.iter().any(|e| matches!(e, Effect::Pause)));
    assert_eq!(on_air(&run).state, AirState::Paused);
}

#[test]
fn a_failed_station_does_not_come_back_by_itself_after_a_mode() {
    let mut run = Run::new();
    tune(&mut run, "x");
    lose(&mut run, "no audio");
    run.step(Input::Scene {
        parts: vec![voice("v", 1.0)],
        fade_s: 1.0,
    });
    run.local("v");

    let effects = to_queue(&mut run);
    assert!(tuned(&effects).is_none());
    assert_eq!(on_air(&run).state, AirState::Failed);
}

#[test]
fn the_address_is_told_to_nobody() {
    let mut run = Run::new();
    let effects = run.step(Input::Live(radio("x"), RadioOrigin::Server));
    let take = tuned(&effects).unwrap().0;
    assert!(!counted(&effects));
    let mut told = format!("{:?}", run.scene);
    told += &format!("{:?}", emitted(&title(&mut run, take, "Vane - Salt Road")));
    told += &format!("{:?}", run.core.on_air(Heard::Nothing));
    told += &format!("{:?}", emitted(&lose(&mut run, "no audio")));
    assert!(!told.contains(SECRET), "{told}");
}

/// Tapped out of a pause and not there yet, the song was to play: it still does.
#[test]
fn a_song_tapped_out_of_a_pause_plays_after_the_station() {
    let mut run = playing_a();
    run.step(Input::Paused);
    run.step(Input::List {
        songs: vec![song("b")],
        at: 0,
        how: Start::Cut,
        pause: super::super::Pause::End,
    });
    tune(&mut run, "x");
    leave_live(&mut run);

    let effects = run.local("b");
    assert!(effects.iter().any(|e| matches!(e, Effect::Resume)));
    assert!(!effects.iter().any(|e| matches!(e, Effect::Pause)));
}

/// A pause made at the station holds that song too.
#[test]
fn a_pause_at_the_station_holds_the_song_that_was_coming() {
    let mut run = Run::new();
    run.step(Input::List {
        songs: vec![song("b")],
        at: 0,
        how: Start::Cut,
        pause: super::super::Pause::End,
    });
    tune(&mut run, "x");
    run.step(Input::Paused);
    leave_live(&mut run);
    assert!(!run.local("b").iter().any(|e| matches!(e, Effect::Resume)));
}

/// Nothing sounds yet, the chooser is asked: its song was to play.
#[test]
fn the_choosers_song_still_asked_for_comes_after_the_station() {
    let mut run = Run::new();
    run.step(Input::Choose(Vec::new()));
    tune(&mut run, "x");
    leave_live(&mut run);
    run.picked("c", Transition::Gapless);
    assert_eq!(run.ids(), [run.id_of("c")]);
}

/// The chooser named the very song on its way: its file counts as here, it was not placed.
#[test]
fn a_song_here_but_not_placed_yet_comes_after_the_station() {
    let mut run = Run::new();
    run.step(Input::Start {
        song: song("a"),
        how: Start::Cut,
    });
    run.step(Input::Choose(Vec::new()));
    run.picked("a", Transition::Gapless);
    tune(&mut run, "x");
    leave_live(&mut run);
    assert_eq!(song_a(&run), Some(0.0));
}

fn retrying(run: &mut Run, take: u64) -> Vec<Effect> {
    let why = klang_live::Broke::Status(503);
    news(run, take, News::State(klang_live::State::Retrying(why)))
}

fn troubles(effects: &[Effect]) -> usize {
    let trouble = |event: &&Event| matches!(event, Event::Trouble(_));
    emitted(effects).into_iter().filter(trouble).count()
}

#[test]
fn a_station_that_keeps_breaking_off_says_why_once() {
    let mut run = Run::new();
    let take = tune(&mut run, "x");
    assert_eq!(silent(&run).why, "");

    assert_eq!(troubles(&retrying(&mut run, take)), 0);
    assert_eq!(silent(&run).why, "the station answers HTTP 503");
    // The next try does not end that it is asked again.
    news(&mut run, take, News::State(klang_live::State::Connecting));
    assert_eq!(silent(&run).state, AirState::Retrying);
    assert_eq!(troubles(&retrying(&mut run, take)), 0);
    let told = Event::Trouble("Radio x: the station answers HTTP 503".into());
    assert_eq!(emitted(&retrying(&mut run, take)), [&told]);
    assert_eq!(troubles(&retrying(&mut run, take)), 0);
    assert_eq!(silent(&run).state, AirState::Retrying);
    assert!(station_source(&run).is_some(), "it goes on trying");

    news(&mut run, take, News::State(klang_live::State::Playing));
    assert_eq!(silent(&run).why, "");
}

#[test]
fn half_a_minute_of_sound_at_a_stretch_and_it_may_say_so_again() {
    let mut run = Run::new();
    let take = tune(&mut run, "x");
    let id = station_source(&run).unwrap();
    let heard = |run: &mut Run, seconds| {
        run.step(Input::Position {
            id: id.clone(),
            seconds,
        });
    };
    // 20 s before each break: never 30 at a stretch.
    for seconds in [20.0, 40.0] {
        heard(&mut run, seconds);
        assert_eq!(troubles(&retrying(&mut run, take)), 0);
    }
    heard(&mut run, 60.0);
    assert_eq!(troubles(&retrying(&mut run, take)), 1);

    heard(&mut run, 91.0);
    assert_eq!(troubles(&retrying(&mut run, take)), 0);
    assert_eq!(troubles(&retrying(&mut run, take)), 0);
    assert_eq!(troubles(&retrying(&mut run, take)), 1);
}

fn ambience_local(run: &mut Run) {
    run.step(Input::Local {
        piece: Piece::Ambience {
            mode: "feuer".into(),
            key: "ambience:feuer".into(),
        },
        path: path("feuer"),
        growing: None,
    });
}

#[test]
fn play_under_an_ambience_tries_a_failed_station_again() {
    let mut run = Run::new();
    tune(&mut run, "x");
    lose(&mut run, "no audio");
    run.step(Input::Ambience {
        mode: "feuer".into(),
        fade_s: 1.0,
    });
    ambience_local(&mut run);

    let effects = run.step(Input::Resumed);
    assert!(tuned(&effects).is_some());
    assert_eq!(run.ids(), [station_source(&run).unwrap()]);
}

#[test]
fn pause_and_play_while_voices_load_bring_the_station_back_meanwhile() {
    let mut run = Run::new();
    tune(&mut run, "x");
    run.step(Input::Scene {
        parts: vec![voice("v", 1.0)],
        fade_s: 1.0,
    });
    run.step(Input::Paused);
    let effects = run.step(Input::Resumed);
    assert!(tuned(&effects).is_some());
    assert_eq!(run.ids(), [station_source(&run).unwrap()]);

    let effects = run.local("v");
    assert!(untuned(&effects));
    assert_eq!(run.ids(), [run.id_of("v")]);
}

#[test]
fn titles_are_searched_one_at_a_time_and_then_the_newest() {
    let mut run = Run::new();
    let take = tune(&mut run, "x");
    let asked: Vec<String> = (0..100)
        .filter_map(|n| {
            let effects = title(&mut run, take, &format!("Vane - {n}"));
            searched(&effects).map(str::to_string)
        })
        .collect();
    assert_eq!(asked, ["Vane - 0"]);

    let found = |title: &str| Input::Found {
        radio: "x".into(),
        title: title.into(),
        song: None,
    };
    assert_eq!(searched(&run.step(found("Vane - 0"))), Some("Vane - 99"));
    assert_eq!(searched(&run.step(found("Vane - 99"))), None);
}

#[test]
fn the_artist_is_searched_too_and_the_title_alone_after_nothing() {
    let hit = Song {
        artist: "Vane".into(),
        title: "Home".into(),
        ..song("s")
    };
    let mut asked = Vec::new();
    let found = find_song("Vane - Home", |query| {
        asked.push(query.to_string());
        Ok::<_, ()>(vec![hit.clone()])
    });
    assert_eq!(found, Ok(Some(hit.clone())));
    assert_eq!(asked, ["Vane Home"]);

    asked.clear();
    let found = find_song("Vane - Home", |query| {
        asked.push(query.to_string());
        Ok::<_, ()>(Vec::new())
    });
    assert_eq!(found, Ok(None));
    assert_eq!(asked, ["Vane Home", "Home"]);
}

#[test]
fn no_sleep_after_the_song_over_the_way_back_to_a_station() {
    let mut run = Run::new();
    tune(&mut run, "x");
    run.step(Input::Scene {
        parts: vec![voice("v", 1.0)],
        fade_s: 1.0,
    });
    run.step(Input::Sleep(Sleep::SongEnd));
    to_queue(&mut run);

    assert_eq!(on_air(&run).id, "x");
    assert_eq!(run.core.rest(run.now), Rest::Off);
}

/// A station of the list is told apart from one of the server.
#[test]
fn the_status_says_where_a_station_comes_from() {
    let mut run = Run::new();
    tune(&mut run, "x");
    assert_eq!(on_air(&run).origin, RadioOrigin::Server);

    let listed = RadioOrigin::Listed {
        place: "town/DE/Hamburg".into(),
    };
    run.step(Input::Live(radio("y"), listed.clone()));
    assert_eq!(on_air(&run).origin, listed);
}
