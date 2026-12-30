//! The DJ from the setting to the page, on the demo library.

use super::*;
use crate::core::queue::taken;
use klang_player::AlbumOrder;
use klang_wire::Guests;

/// The first songs of albums by different artists: nothing the DJ has to leave whole.
fn mixed(core: &Core) -> Vec<String> {
    let library = core.library().unwrap();
    let albums = library
        .albums(AlbumOrder::AlphabeticalByName, 20, 0)
        .unwrap();
    let mut artists = Vec::new();
    let mut ids = Vec::new();
    for album in albums {
        if artists.contains(&album.artist) || ids.len() == 4 {
            continue;
        }
        artists.push(album.artist.clone());
        ids.push(library.album(&album.id).unwrap().1[0].id.clone());
    }
    ids
}

#[test]
fn the_dj_s_guest_reaches_the_page_and_says_why() {
    let (_dir, mut core) = demo_core();
    core.set_setting("dj", "\"often\"").unwrap();
    let ids = mixed(&core);

    core.play_from(&ids, 0, After::Next, Guests::Welcome);
    // The guest is asked for once the first song plays, and the demo computes it first.
    let queue = queue_once(&mut core, ids.len() + 1);
    core.player = None;

    let entries = queue["entries"].as_array().unwrap();
    assert!(entries[2]["guest"].is_string(), "{queue}");
    assert!(!ids.contains(&entries[2]["song"]["id"].as_str().unwrap().to_string()));
    assert!(entries[1]["guest"].is_null());
}

/// The mode set from the window holds, and its guests say their reason.
#[test]
fn the_dj_s_mode_reaches_the_guests() {
    let (_dir, mut core) = demo_core();
    core.set_setting("dj", "\"often\"").unwrap();
    core.set_setting("dj-mode", "\"similar\"").unwrap();
    let ids = mixed(&core);

    core.play_from(&ids, 0, After::Next, Guests::Welcome);
    let queue = queue_once(&mut core, ids.len() + 1);
    core.player = None;

    assert_eq!(queue["entries"][2]["guest"], "similar", "{queue}");
}

/// The queue once it has `count` entries; waits as long as the demo's music may take.
fn queue_once(core: &mut Core, count: usize) -> serde_json::Value {
    let start = Instant::now();
    while start.elapsed() < MUSIC_IN {
        for update in core.poll() {
            let Some(json) = value_of(&update, QUEUE) else {
                continue;
            };
            let queue: serde_json::Value = serde_json::from_str(json).unwrap();
            if queue["entries"].as_array().unwrap().len() == count {
                return queue;
            }
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    panic!("the queue never had {count} entries");
}

#[test]
fn a_list_that_ends_in_silence_takes_no_guests() {
    use klang_player::Guests as Taken;

    assert_eq!(taken(Guests::Welcome, After::Next), Taken::Welcome);
    assert_eq!(taken(Guests::Welcome, After::Stop), Taken::Never);
    assert_eq!(taken(Guests::Never, After::Next), Taken::Never);
}

/// The first status with a song of which `held` is true.
fn status_once(core: &mut Core, held: impl Fn(&serde_json::Value) -> bool) -> serde_json::Value {
    let start = Instant::now();
    while start.elapsed() < MUSIC_IN {
        for update in core.poll() {
            let Some(json) = value_of(&update, Property::Player(Live::Status)) else {
                continue;
            };
            let status: serde_json::Value = serde_json::from_str(json).unwrap();
            if !status["song"].is_null() && held(&status) {
                return status;
            }
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    panic!("no such status");
}

#[test]
fn the_status_says_whether_the_queue_takes_guests() {
    let (_dir, mut core) = demo_core();
    let ids = mixed(&core);
    let takes = |welcome: bool| move |status: &serde_json::Value| status["guests"] == welcome;

    core.play_from(&ids, 0, After::Next, Guests::Welcome);
    status_once(&mut core, takes(true));

    // A mode's own list.
    core.play_list(&ids, 0.0, After::Next);
    status_once(&mut core, takes(false));

    core.play_from(&ids, 0, After::Next, Guests::Welcome);
    status_once(&mut core, takes(true));
    core.tune("decade:1980");
    let status = status_once(&mut core, takes(false));
    assert_eq!(status["station"], "decade:1980");
    core.player = None;
}
