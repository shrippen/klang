//! Internet radio in the service, on the demo library.

use std::time::{Duration, Instant};

use klang_player::{AirState, Rest, Status};
use klang_wire::{Page, Property, SleepKind, ToWindow};

use super::told::value_of;
use crate::core::herald::SETTLE;
use crate::core::{Core, Scratch, Update, Window};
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
    core.tune_live("nowhere");
    let updates = until(&mut core, |_, updates| !troubles(updates).is_empty());
    assert_eq!(troubles(&updates), ["no such internet radio"]);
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
