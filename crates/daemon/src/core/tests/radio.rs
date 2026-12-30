//! Internet radio in the service, on the demo library.

use std::time::{Duration, Instant};

use klang_player::{AirState, Rest, Status};
use klang_wire::{Page, Property, SleepKind, ToWindow};

use super::told::value_of;
use crate::core::herald::{Heading, SETTLE};
use crate::core::on_air::sounds;
use crate::core::remote::now;
use crate::core::{Core, Outcome, Scratch, Update, Window};
use crate::mpris::Wish;
use crate::notify::{About, Message, Notifier};

const TIMEOUT: Duration = Duration::from_secs(60);
/// A demo station, and what its addresses begin with.
const RADIO: &str = "harbour-wave";
const NAME: &str = "Harbour Wave";
const HOST: &str = "radio.invalid";

fn core() -> (tempfile::TempDir, Core) {
    let dir = tempfile::tempdir().unwrap();
    let mut core = Core::scratch(dir.path(), Scratch::Demo);
    core.start();
    (dir, core)
}

/// Polls until `done`; everything that was told.
fn until(core: &mut Core, done: impl Fn(&Status, &[Update]) -> bool) -> Vec<Update> {
    let start = Instant::now();
    let mut updates = Vec::new();
    loop {
        updates.extend(core.poll());
        let status = core.player.as_ref().unwrap().status();
        if done(&status, &updates) {
            return updates;
        }
        assert!(start.elapsed() < TIMEOUT, "never: {status:?}");
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn status(core: &Core) -> Status {
    core.player.as_ref().unwrap().status()
}

fn playing(status: &Status) -> bool {
    let air = status.on_air.as_ref();
    air.is_some_and(|air| air.state == AirState::Playing && !air.title.is_empty())
}

fn tuned(core: &mut Core) -> Vec<Update> {
    core.tune_live(RADIO);
    until(core, |status, _| playing(status))
}

/// What the window reads under `"onAir"`, once the status says it.
fn on_air(core: &mut Core) -> serde_json::Value {
    let start = Instant::now();
    loop {
        for update in core.poll() {
            let status = Property::Player(klang_wire::Live::Status);
            let Some(json) = value_of(&update, status) else {
                continue;
            };
            let json: serde_json::Value = serde_json::from_str(json).unwrap();
            if json["onAir"]["state"] == "playing" {
                return json;
            }
        }
        assert!(start.elapsed() < TIMEOUT, "no station in the status");
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn troubles(updates: &[Update]) -> Vec<&str> {
    updates
        .iter()
        .filter_map(|update| match update {
            Update::Trouble(why) => Some(why.as_str()),
            _ => None,
        })
        .collect()
}

/// The window reads how far a station can be wound back, and its seek goes there.
#[test]
fn a_station_is_wound_back_by_seek() {
    let (_dir, mut core) = core();
    tuned(&mut core);
    let tape = |status: &Status| status.on_air.as_ref()?.tape.clone();
    until(&mut core, |status, _| {
        tape(status).is_some_and(|tape| tape.held_s > 5.0)
    });

    core.player.as_ref().unwrap().seek(0.0);
    until(&mut core, |status, _| {
        tape(status).is_some_and(|tape| tape.behind_s > 4.0)
    });

    let shown = on_air(&mut core);
    let air = &shown["onAir"];
    assert!(air["held"].as_f64().unwrap() > 5.0, "{air}");
    assert!(air["behind"].as_f64().unwrap() > 4.0, "{air}");
    assert!(air["marks"][0]["title"].is_string(), "{air}");
}

#[test]
fn the_radios_are_listed_without_their_addresses() {
    let (_dir, mut core) = core();
    core.load_radios();
    let radios = Property::Page(Page::Radios);
    let updates = until(&mut core, |_, updates| {
        updates
            .iter()
            .any(|update| value_of(update, radios).is_some())
    });

    let json = updates.iter().find_map(|update| value_of(update, radios));
    let list: serde_json::Value = serde_json::from_str(json.unwrap()).unwrap();
    assert_eq!(list[0]["id"], RADIO);
    assert_eq!(list[0]["name"], NAME);
    assert!(!json.unwrap().contains(HOST), "{list}");
}

#[test]
fn no_message_names_an_address() {
    let (_dir, mut core) = core();
    core.load_radios();
    core.tune_live(RADIO);
    let mut updates = until(&mut core, |status, updates| {
        let radios = Property::Page(Page::Radios);
        let listed = updates
            .iter()
            .any(|update| value_of(update, radios).is_some());
        playing(status) && listed
    });
    // And a status with the station in it.
    let shown = on_air(&mut core);
    assert_eq!(shown["onAir"]["id"], RADIO);
    assert_eq!(shown["onAir"]["name"], NAME);
    assert_eq!(shown["onAir"]["why"], "");
    assert_eq!(shown["song"], serde_json::Value::Null);
    updates.extend(core.poll());

    let mut lines = vec![shown.to_string()];
    for update in updates {
        lines.push(serde_json::to_string(&ToWindow::Update(update)).unwrap());
    }
    lines.push(serde_norway::to_string(&core.note().unwrap()).unwrap());
    for line in lines {
        assert!(!line.contains(HOST), "{line}");
    }
}

#[test]
fn an_unknown_radio_is_said_and_nothing_else_happens() {
    let (_dir, mut core) = core();
    let id = core.tune_live("nowhere");
    let why = until_failed(&mut core, id);
    assert_eq!(why, "no such internet radio");
    assert_eq!(status(&core).on_air, None);
}

#[test]
fn music_chosen_while_the_list_loads_keeps_the_station_away() {
    let (_dir, mut core) = core();
    core.tune_live(RADIO);
    core.stop();
    std::thread::sleep(Duration::from_secs(1));
    until(&mut core, |_, _| true);
    assert_eq!(status(&core).on_air, None);
}

#[test]
fn a_window_that_leaves_keeps_the_station_and_the_service() {
    let (_dir, mut core) = core();
    tuned(&mut core);
    core.window_came();
    core.window_left();
    until(&mut core, |_, _| true);
    std::thread::sleep(Duration::from_millis(500));
    core.poll();
    assert!(playing(&status(&core)));
    assert!(core.sounding());

    core.with_player(|player| player.pause());
    until(&mut core, |status, _| status.paused);
    std::thread::sleep(Duration::from_millis(100));
    core.poll();
    assert!(!core.sounding());
}

#[test]
fn leaving_the_station_and_stopping_end_it() {
    let (_dir, mut core) = core();
    tuned(&mut core);
    core.leave_live();
    until(&mut core, |status, _| status.on_air.is_none());

    tuned(&mut core);
    core.stop();
    until(&mut core, |status, _| status.on_air.is_none());
}

#[test]
fn no_sleep_after_the_song_on_a_station() {
    let (_dir, mut core) = core();
    tuned(&mut core);
    core.sleep(SleepKind::Song, 0.0);
    until(&mut core, |_, _| true);
    std::thread::sleep(Duration::from_millis(200));
    let now = status(&core);
    assert_eq!(now.sleep, Rest::Off);
    assert!(now.on_air.is_some(), "the window knows by it");
}

fn told(core: &mut Core) -> async_channel::Receiver<Message> {
    let (notifier, told) = Notifier::unplugged();
    core.herald.notifier = Some(notifier);
    told
}

#[test]
fn a_new_title_is_shown_to_a_window_behind() {
    let (_dir, mut core) = core();
    let told = told(&mut core);
    core.set_window(Window::Inactive);
    let updates = tuned(&mut core);
    assert_eq!(troubles(&updates), Vec::<&str>::new());
    let title = status(&core).on_air.unwrap().title;

    let message = told.try_recv().expect("no notice for the title");
    assert_eq!(message.about, About::Song);
    assert_eq!(message.body, NAME);
    assert!(title.ends_with(&message.title) || title.contains(&message.title));
    assert!(told.try_recv().is_err(), "told twice");
}

#[test]
fn no_title_is_shown_to_the_window_in_front() {
    let (_dir, mut core) = core();
    let told = told(&mut core);
    core.set_window(Window::Active);
    tuned(&mut core);
    assert!(told.try_recv().is_err());
}

#[test]
fn a_station_plays_on_without_the_window_and_says_so() {
    let (_dir, mut core) = core();
    let told = told(&mut core);
    core.set_window(Window::Active);
    tuned(&mut core);
    core.window_came();
    core.window_left();
    let now = status(&core);
    core.plays_on(&now, Instant::now() + SETTLE);
    let message = told.try_recv().expect("nothing said");
    assert_eq!(message.about, About::Klang);
}

/// A core with the station heard, and the note it leaves.
fn left_on_air(dir: &std::path::Path) -> crate::note::Note {
    let mut core = Core::scratch(dir, Scratch::Demo);
    core.start();
    tuned(&mut core);
    core.sleep(SleepKind::After, 10.0);
    until(&mut core, |status, _| status.sleep != Rest::Off);
    core.note().expect("no note")
}

#[test]
fn the_next_service_tunes_in_again() {
    let dir = tempfile::tempdir().unwrap();
    let note = left_on_air(dir.path());
    assert_eq!(note.on_air.as_deref(), Some(RADIO));

    let mut core = Core::scratch(dir.path(), Scratch::Demo);
    core.take_note(Some(note));
    core.start();
    until(&mut core, |status, _| {
        playing(status) && status.sleep != Rest::Off
    });
}

#[test]
fn a_station_gone_since_stays_silent() {
    let dir = tempfile::tempdir().unwrap();
    let mut note = left_on_air(dir.path());
    note.on_air = Some("gone".into());

    let mut core = Core::scratch(dir.path(), Scratch::Demo);
    core.take_note(Some(note));
    core.start();
    std::thread::sleep(Duration::from_secs(1));
    let updates = until(&mut core, |_, _| true);
    let now = status(&core);
    assert_eq!(troubles(&updates), Vec::<&str>::new());
    assert!(now.on_air.is_none() && now.song.is_none(), "{now:?}");
}

#[test]
fn a_paused_station_leaves_no_note() {
    let (_dir, mut core) = core();
    tuned(&mut core);
    core.with_player(|player| player.pause());
    until(&mut core, |status, _| status.paused);
    assert_eq!(core.note(), None);
}

/// A service that took over the note of one with the station heard, a window just come.
fn taken_over(dir: &std::path::Path) -> Core {
    let note = left_on_air(dir);
    let mut core = Core::scratch(dir, Scratch::Demo);
    core.take_note(Some(note));
    core.start();
    core
}

fn settle(core: &mut Core) {
    std::thread::sleep(Duration::from_secs(1));
    until(core, |_, _| true);
}

/// A window that opens in a mode asks for its ambience of its own.
#[test]
fn a_mode_that_opens_does_not_drop_the_station_coming_back() {
    let dir = tempfile::tempdir().unwrap();
    let mut core = taken_over(dir.path());
    core.ambience("garten", 0.5);
    settle(&mut core);
    core.with_player(|player| player.to_queue(0.5));
    until(&mut core, |status, _| playing(status));
}

#[test]
fn other_music_drops_the_station_coming_back() {
    type Choice = fn(&mut Core);
    let choices: [Choice; 2] = [Core::stop, |core| {
        core.tune_live("nowhere");
    }];
    for choose in choices {
        let dir = tempfile::tempdir().unwrap();
        let mut core = taken_over(dir.path());
        choose(&mut core);
        settle(&mut core);
        assert_eq!(status(&core).on_air, None);
    }
}

/// A jump, a skip and the way back are choices too; a pause is not.
#[test]
fn a_step_in_the_queue_keeps_a_loading_station_away() {
    type Choice = fn(&mut Core);
    let choices: [Choice; 3] = [|core| core.jump(0), Core::skip, Core::back];
    for choose in choices {
        let (_dir, mut core) = core();
        core.tune_live(RADIO);
        choose(&mut core);
        settle(&mut core);
        assert_eq!(status(&core).on_air, None);
    }

    let (_dir, mut core) = core();
    core.tune_live(RADIO);
    core.pause();
    until(&mut core, |status, _| status.on_air.is_some());
}

fn held(status: &Status) -> bool {
    let air = status.on_air.as_ref();
    status.paused && air.is_some_and(|air| air.state == AirState::Paused)
}

#[test]
fn a_pause_while_the_station_loads_brings_it_paused() {
    let (_dir, mut core) = core();
    core.tune_live(RADIO);
    core.pause();
    until(&mut core, |status, _| held(status));
}

#[test]
fn a_media_key_pause_holds_a_loading_station_too() {
    let (_dir, mut core) = core();
    core.tune_live(RADIO);
    core.grant(&Wish::Pause);
    until(&mut core, |status, _| held(status));
}

#[test]
fn play_after_the_pause_lets_the_loading_station_play() {
    let (_dir, mut core) = core();
    core.tune_live(RADIO);
    core.pause();
    core.resume();
    until(&mut core, |status, _| playing(status));
}

#[test]
fn a_media_key_to_the_next_song_keeps_a_loading_station_away() {
    let (_dir, mut core) = core();
    core.tune_live(RADIO);
    core.grant(&Wish::Next);
    settle(&mut core);
    assert_eq!(status(&core).on_air, None);
}

#[test]
fn one_press_brings_the_station_waiting_under_an_ambience() {
    let (_dir, mut core) = core();
    tuned(&mut core);
    core.ambience("garten", 0.5);
    until(&mut core, |status, _| status.on_air.is_none());
    settle(&mut core);
    let shown = now(&status(&core), 1.0, |_| String::new());
    assert!(shown.can_play);
    assert_eq!(shown.track.map(|track| track.artist), Some(NAME.into()));

    core.grant(&Wish::PlayPause);
    until(&mut core, |status, _| playing(status));
}

#[test]
fn only_a_station_that_sounds_keeps_the_service() {
    let (_dir, mut core) = core();
    tuned(&mut core);
    let mut now = status(&core);
    let cases = [
        (AirState::Playing, true),
        (AirState::Buffering, true),
        (AirState::Connecting, false),
        (AirState::Retrying, false),
        (AirState::Paused, false),
        (AirState::Failed, false),
    ];
    for (state, keeps) in cases {
        now.on_air.as_mut().unwrap().state = state;
        assert_eq!(sounds(&now), keeps, "{state:?}");
    }
}

#[test]
fn a_wish_that_failed_waits_no_more() {
    let dir = tempfile::tempdir().unwrap();
    let mut core = Core::scratch(dir.path(), Scratch::Servers);
    core.start();
    let id = core.tune_live(RADIO);
    until_failed(&mut core, id);
    assert!(core.book.take_waiting().is_empty(), "it would start later");
}

/// Why the load `asked` failed, as the window is told.
fn until_failed(core: &mut Core, asked: i32) -> String {
    let start = Instant::now();
    loop {
        for update in core.poll() {
            if let Update::Loaded {
                id,
                outcome: Outcome::Failed(why),
                ..
            } = update
                && id == asked
            {
                return why;
            }
        }
        assert!(start.elapsed() < TIMEOUT, "no failure told");
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// The load is done with the station: what is chosen later has nothing to do with it.
#[test]
fn a_station_that_came_back_is_no_longer_waited_for() {
    let dir = tempfile::tempdir().unwrap();
    let mut core = taken_over(dir.path());
    until(&mut core, |status, _| playing(status));
    assert!(!core.book.awaits_comeback());
}

/// Another station; a step that does nothing does not take its place away.
const OTHER: &str = "night-orchard";

#[test]
fn a_step_without_effect_keeps_a_loading_station() {
    type Choice = fn(&mut Core);
    let steps: [Choice; 4] = [
        Core::skip,
        Core::back,
        |core| {
            core.grant(&Wish::Next);
        },
        |core| {
            core.grant(&Wish::Back);
        },
    ];
    for step in steps {
        let (_dir, mut core) = core();
        tuned(&mut core);
        core.tune_live(OTHER);
        step(&mut core);
        until(&mut core, |status, _| {
            status.on_air.as_ref().is_some_and(|air| air.id == OTHER)
        });
    }
}

fn under_a_mode() -> (tempfile::TempDir, Core, i32) {
    let (dir, mut core) = core();
    core.ambience("garten", 0.5);
    until(&mut core, |status, _| {
        status.ambience.is_some() && status.scene
    });
    let load = core.tune_live(RADIO);
    (dir, core, load)
}

/// Polls until the load `asked` has arrived.
fn until_loaded(core: &mut Core, asked: i32) {
    until(core, |_, updates| {
        let arrived = |update: &Update| matches!(update, Update::Loaded { id, .. } if *id == asked);
        updates.iter().any(arrived)
    });
}

#[test]
fn a_media_key_under_a_mode_keeps_a_loading_station() {
    let (_dir, mut core, _load) = under_a_mode();
    core.grant(&Wish::Next);
    until(&mut core, |status, _| playing(status));
}

/// The window's "next" takes effect under a mode: the song chosen stays.
#[test]
fn a_skip_from_the_window_under_a_mode_drops_a_loading_station() {
    let (_dir, mut core, load) = under_a_mode();
    core.skip();
    until_loaded(&mut core, load);
    // The player runs on a thread of its own.
    settle(&mut core);
    assert_eq!(status(&core).on_air, None);
    assert_eq!(status(&core).air_waits, None);
}

#[test]
fn the_window_is_told_of_a_station_waiting_under_a_mode() {
    let (_dir, mut core) = core();
    tuned(&mut core);
    core.ambience("garten", 0.5);
    until(&mut core, |status, _| status.air_waits.is_some());
    let json = crate::views::status(&status(&core));
    assert_eq!(json["airWaits"]["id"], RADIO);
}

#[test]
fn a_title_held_back_is_not_shown_after_a_pause_or_a_failure() {
    let (_dir, mut core) = core();
    let told = told(&mut core);
    core.set_window(Window::Inactive);
    tuned(&mut core);
    told.try_recv().expect("the first title");

    let later = Instant::now() + SETTLE * 20;
    let heading = Heading {
        radio: RADIO.into(),
        name: NAME.into(),
        title: "Held Back".into(),
    };
    let mut now = status(&core);
    now.on_air.as_mut().unwrap().title = heading.title.clone();
    let paused = Status {
        paused: true,
        ..now.clone()
    };
    let mut failed = now.clone();
    failed.on_air.as_mut().unwrap().state = AirState::Failed;
    for (silent, title) in [(paused, "Held Back"), (failed, "Again")] {
        let heading = Heading {
            title: title.into(),
            ..heading.clone()
        };
        let mut silent = silent;
        silent.on_air.as_mut().unwrap().title = title.into();
        assert_eq!(core.herald.title(heading, Instant::now()), None);
        core.herald_held(&silent, later);
        assert!(told.try_recv().is_err(), "{title}");
    }
}
