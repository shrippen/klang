//! A playlist played smoothed, and what is suggested for it, on the demo library.

use std::time::{Duration, Instant};

use klang_wire::{Page, Property};
use serde_json::Value;

use super::*;

/// The demo's own playlists: one that takes songs, and the smart one.
const EDITABLE: &str = "late-night";
const SMART: &str = "most-played";

fn ids(core: &Core, playlist: &str) -> Vec<String> {
    let library = core.library().unwrap();
    let (_, songs) = library.playlist(playlist).unwrap();
    songs.into_iter().map(|song| song.id).collect()
}

/// The queue's song ids, once there are `count` of them.
fn queued(core: &Core, count: usize) -> Vec<String> {
    let start = Instant::now();
    while start.elapsed() < MUSIC_IN {
        let status = core.player.as_ref().unwrap().status();
        let entries = status.queue.entries();
        if entries.len() >= count {
            return entries.iter().map(|entry| entry.song.id.clone()).collect();
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    panic!("nothing queued");
}

fn suggested(updates: &[Update]) -> Vec<String> {
    let page = Property::Page(Page::Suggestions);
    let text = updates.iter().find_map(|update| value_of(update, page));
    let told: Value = serde_json::from_str(text.expect("told")).unwrap();
    let songs = told["songs"].as_array().unwrap().iter();
    songs
        .map(|song| song["id"].as_str().unwrap().to_string())
        .collect()
}

#[test]
fn a_smoothed_playlist_plays_all_its_songs_and_stays_as_it_is() {
    for playlist in [EDITABLE, SMART] {
        let (_dir, mut core) = demo_core();
        let before = ids(&core, playlist);

        core.smooth_playlist(playlist);
        let updates = poll_reports(&mut core, 1);
        let played = queued(&core, before.len());
        let after = ids(&core, playlist);
        core.player = None;

        assert_eq!(reports(&updates)[0].outcome, Outcome::Ok);
        assert_eq!(after, before);
        assert_eq!(played[0], before[0], "the first stays first");
        let mut sorted = [played, before];
        sorted.iter_mut().for_each(|list| list.sort());
        assert_eq!(sorted[0], sorted[1]);
    }
}

#[test]
fn music_chosen_meanwhile_is_not_taken_over() {
    let (_dir, mut core) = demo_core();
    let songs = ids(&core, EDITABLE);
    let chosen = songs.last().unwrap().clone();

    core.smooth_playlist(EDITABLE);
    core.play_list(std::slice::from_ref(&chosen), 0.0, After::Stop);
    let updates = poll_reports(&mut core, 1);
    let played = queued(&core, 1);
    core.player = None;

    assert_eq!(reports(&updates)[0].outcome, Outcome::Replaced);
    assert_eq!(played[0], chosen);
}

/// Puts the song `id` on and waits until it is heard.
fn heard(core: &mut Core, id: &str) {
    core.play_list(&[id.to_string()], 0.0, After::Stop);
    let start = Instant::now();
    while start.elapsed() < MUSIC_IN {
        let status = core.player.as_ref().unwrap().status();
        let playing = status.song.is_some_and(|song| song.id == id);
        if playing && !status.paused && status.position_s > 0.0 {
            return;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    panic!("{id} is not heard");
}

/// As for a station: a pause asked while the order was on its way holds it.
#[test]
fn a_pause_asked_while_ordering_holds_the_music() {
    let (_dir, mut core) = demo_core();
    let songs = ids(&core, EDITABLE);
    // The order begins with the list's first song: its file is there, so it starts at once.
    heard(&mut core, &songs[0]);
    let other = ids(&core, SMART).pop().unwrap();
    heard(&mut core, &other);

    core.smooth_playlist(EDITABLE);
    core.pause();
    let updates = poll_reports(&mut core, 1);
    queued(&core, songs.len());
    std::thread::sleep(Duration::from_secs(2));
    let status = core.player.as_ref().unwrap().status();
    core.player = None;

    assert_eq!(reports(&updates)[0].outcome, Outcome::Ok);
    assert_eq!(status.song.map(|song| song.id).as_ref(), Some(&songs[0]));
    assert!(status.paused, "the music began by itself");
}

/// A new connect leaves the order behind: it asks the old server no more, and no `ok` sends
/// the window to a player that got nothing.
#[test]
fn a_new_connect_replaces_an_order_on_its_way() {
    let (_dir, mut core) = demo_core();

    core.smooth_playlist(EDITABLE);
    core.connect();
    let updates = poll_reports(&mut core, 1);
    core.player = None;

    assert_eq!(reports(&updates)[0].outcome, Outcome::Replaced);
}

#[test]
fn suggestions_are_new_to_the_playlist_and_each_once() {
    let (_dir, mut core) = demo_core();
    let has = ids(&core, EDITABLE);

    core.load_suggestions(EDITABLE);
    let updates = poll_reports(&mut core, 1);
    let found = suggested(&updates);
    core.player = None;

    assert_eq!(reports(&updates)[0].outcome, Outcome::Ok);
    assert!(found.len() > 6, "none to move up: {found:?}");
    assert!(found.iter().all(|id| !has.contains(id)), "{found:?}");
    let mut unique = found.clone();
    unique.sort();
    unique.dedup();
    assert_eq!(unique.len(), found.len());
}

/// Without AudioMuse-AI there is nothing to suggest, and nothing went wrong: no banner.
#[test]
fn without_audiomuse_nothing_is_suggested() {
    let dir = tempfile::tempdir().unwrap();
    let mut core = Core::at(dir.path().join("settings.yaml"), KeyStore::Memory);
    core.open(klang_player::Muse::Skip).unwrap();

    core.load_suggestions(EDITABLE);
    let updates = poll_reports(&mut core, 1);
    core.player = None;

    assert_eq!(reports(&updates)[0].outcome, Outcome::Empty);
    assert!(suggested(&updates).is_empty());
    assert!(!updates.iter().any(|u| matches!(u, Update::Trouble(_))));
}
