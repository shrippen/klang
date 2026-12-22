//! Searching, lists of albums and artists, as the everyday player's tabs ask for them.

use super::*;

/// Typing asks at every letter; the answers come in any order.
#[test]
fn an_older_answer_does_not_replace_a_newer_search() {
    let dir = temp_dir("find-overtaken");
    let mut core = Core::at(dir.join("settings.yaml"), KeyStore::Memory);
    let older = core.book.ticket(Kind::Find);
    let newer = core.book.ticket(Kind::Find);
    let found = || Loaded::Found(Ok(Hits::default()));
    let first = core.take(Arrived::Load(newer, found()));
    let late = core.take(Arrived::Load(older, found()));
    let failed = core.take(Arrived::Load(
        older,
        Loaded::Found(Err("too late to matter".into())),
    ));
    let _ = std::fs::remove_dir_all(dir);

    assert!(
        first
            .iter()
            .any(|u| matches!(u, Update::Browse(Browse::Found(_))))
    );
    let replaced = report(older.id, Kind::Find, Outcome::Replaced);
    for updates in [late, failed] {
        assert_eq!(updates.len(), 1, "only the report");
        assert_eq!(reports(&updates), std::slice::from_ref(&replaced));
    }
}

/// Several albums loaded at once each come in: a mode may ask for more than one.
#[test]
fn other_loads_do_not_overtake_each_other() {
    let dir = temp_dir("find-others");
    let mut core = Core::at(dir.join("settings.yaml"), KeyStore::Memory);
    let older = core.book.ticket(Kind::Album);
    core.book.ticket(Kind::Album);
    let updates = core.take(Arrived::Load(older, Loaded::Shelf(Ok(Vec::new()))));
    let _ = std::fs::remove_dir_all(dir);

    assert!(updates.iter().any(|u| matches!(u, Update::Shelf(_))));
}

#[cfg(feature = "demo")]
fn json_of(updates: &[Update], pick: fn(&Update) -> Option<&String>) -> Value {
    let text = updates.iter().find_map(pick).expect("the data came");
    serde_json::from_str(text).unwrap()
}

#[cfg(feature = "demo")]
#[test]
fn a_song_found_can_be_played_without_asking_again() {
    let (mut core, dir) = demo_core("find-play");
    let id = core.load_found("nebelhorn", 5);
    let updates = poll_reports(&mut core, 1);
    let _ = std::fs::remove_dir_all(dir);

    assert_eq!(reports(&updates), [report(id, Kind::Find, Outcome::Ok)]);
    let found = json_of(&updates, |u| match u {
        Update::Browse(Browse::Found(json)) => Some(json),
        _ => None,
    });
    let song = found["songs"][0]["id"].as_str().expect("a song");
    assert!(core.songs.contains_key(song));
}

#[cfg(feature = "demo")]
#[test]
fn nothing_found_is_empty() {
    let (mut core, dir) = demo_core("find-nothing");
    let id = core.load_found("no such thing anywhere", 5);
    let updates = poll_reports(&mut core, 1);
    let _ = std::fs::remove_dir_all(dir);
    assert_eq!(reports(&updates), [report(id, Kind::Find, Outcome::Empty)]);
}

/// The playlists come as a list; one opens with its songs in order.
#[cfg(feature = "demo")]
#[test]
fn playlists_list_and_open_with_their_songs() {
    let (mut core, dir) = demo_core("find-playlists");
    core.load_playlists();
    let updates = poll_reports(&mut core, 1);
    let lists = json_of(&updates, |u| match u {
        Update::Browse(Browse::Playlists(json)) => Some(json),
        _ => None,
    });
    let first = lists[0]["id"].as_str().unwrap().to_string();
    let count = lists[0]["count"].as_u64().unwrap();
    core.load_playlist(&first);
    let opened = poll_reports(&mut core, 1);
    let one = json_of(&opened, |u| match u {
        Update::Browse(Browse::Playlist(json)) => Some(json),
        _ => None,
    });
    let _ = std::fs::remove_dir_all(dir);

    assert!(!lists.as_array().unwrap().is_empty());
    assert_eq!(one["id"], lists[0]["id"]);
    assert_eq!(one["songs"].as_array().unwrap().len() as u64, count);
    assert_eq!(reports(&opened), [report(2, Kind::Playlist, Outcome::Ok)]);
}

/// Songs put into a playlist and a new playlist report as `toPlaylist` and show in the list.
#[cfg(feature = "demo")]
#[test]
fn songs_go_into_playlists_old_and_new() {
    let (mut core, dir) = demo_core("find-to-playlist");
    core.load_playlists();
    let first = poll_reports(&mut core, 1);
    let lists = json_of(&first, |u| match u {
        Update::Browse(Browse::Playlists(json)) => Some(json),
        _ => None,
    });
    let open = lists
        .as_array()
        .unwrap()
        .iter()
        .find(|l| l["readonly"] == false);
    let open = open.expect("a playlist to write");
    let (id, count) = (
        open["id"].as_str().unwrap(),
        open["count"].as_u64().unwrap(),
    );
    core.load_playlist(id);
    let opened = poll_reports(&mut core, 1);
    let page = json_of(&opened, |u| match u {
        Update::Browse(Browse::Playlist(json)) => Some(json),
        _ => None,
    });
    let song = page["songs"][0]["id"].as_str().unwrap().to_string();

    let added = core.add_to_playlist(id, vec![song.clone()]);
    let made = core.new_playlist("Mine", vec![song]);
    let done = poll_reports(&mut core, 2);
    core.load_playlists();
    let after = poll_reports(&mut core, 1);
    let listed = json_of(&after, |u| match u {
        Update::Browse(Browse::Playlists(json)) => Some(json),
        _ => None,
    });
    let _ = std::fs::remove_dir_all(dir);

    let mut got = reports(&done);
    got.sort_by_key(|r| r.ticket.id);
    let ok = |id| report(id, Kind::ToPlaylist, Outcome::Ok);
    assert_eq!(got, [ok(added), ok(made)]);
    let lists = listed.as_array().unwrap();
    assert_eq!(lists.len(), 4);
    let grown = lists.iter().find(|l| l["id"] == id).unwrap();
    assert_eq!(grown["count"].as_u64().unwrap(), count + 1);
    assert!(lists.iter().any(|l| l["name"] == "Mine" && l["count"] == 1));
}

/// A write never waits for the player: with none open it fails at once, and a player that
/// opens later does not run it.
#[cfg(feature = "demo")]
#[test]
fn writes_without_a_player_fail_and_do_not_wait() {
    let dir = temp_dir("find-write-no-player");
    let mut core = Core::at(dir.join("settings.yaml"), KeyStore::Memory);
    core.origin = Origin::Demo;

    let first = core.add_to_playlist("late-night", vec!["a".into()]);
    let second = core.new_playlist("Mine", vec!["a".into()]);
    let updates = core.poll();
    let failed = |id| report(id, Kind::ToPlaylist, Outcome::Failed(NO_PLAYER.into()));
    let got = reports(&updates);
    let troubles = updates
        .iter()
        .filter(|u| matches!(u, Update::Trouble(_)))
        .count();
    assert_eq!(got, [failed(first), failed(second)]);
    assert_eq!(troubles, 2);

    core.connect();
    core.load_playlists();
    let later = poll_reports(&mut core, 1);
    let lists = json_of(&later, |u| match u {
        Update::Browse(Browse::Playlists(json)) => Some(json),
        _ => None,
    });
    let _ = std::fs::remove_dir_all(dir);

    assert_eq!(lists.as_array().unwrap().len(), 3);
    assert!(
        reports(&later)
            .iter()
            .all(|r| r.ticket.kind == Kind::Playlists)
    );
}

/// A list grows page by page: the second goes on where the first ended.
#[cfg(feature = "demo")]
#[test]
fn albums_come_in_pages_and_lead_to_their_artist() {
    const PAGE: usize = 4;
    let (mut core, dir) = demo_core("find-pages");
    let mut page = |offset| {
        core.load_albums("name", PAGE, offset);
        let updates = poll_reports(&mut core, 1);
        let albums = json_of(&updates, |u| match u {
            Update::Browse(Browse::Albums(json)) => Some(json),
            _ => None,
        });
        albums.as_array().unwrap().clone()
    };
    let (first, second) = (page(0), page(PAGE));
    let artist = first[0]["artistId"].as_str().unwrap().to_string();
    core.load_artist(&artist);
    let updates = poll_reports(&mut core, 1);
    let _ = std::fs::remove_dir_all(dir);

    assert_eq!((first.len(), second.len()), (PAGE, PAGE));
    let name = |album: &Value| album["name"].as_str().unwrap().to_lowercase();
    assert!(name(&first[PAGE - 1]) <= name(&second[0]));
    let of = json_of(&updates, |u| match u {
        Update::Browse(Browse::Artist(json)) => Some(json),
        _ => None,
    });
    assert_eq!(of["name"], first[0]["artist"]);
    let theirs = of["albums"].as_array().unwrap();
    assert!(theirs.iter().any(|album| album["id"] == first[0]["id"]));
}

#[cfg(feature = "demo")]
#[test]
fn picks_come_with_their_reasons() {
    let (mut core, dir) = demo_core("find-picks");
    let id = core.load_picks();
    let updates = poll_reports(&mut core, 1);
    let _ = std::fs::remove_dir_all(dir);

    assert_eq!(reports(&updates), [report(id, Kind::Picks, Outcome::Ok)]);
    let picks = json_of(&updates, |u| match u {
        Update::Browse(Browse::Picks(json)) => Some(json),
        _ => None,
    });
    let reasons: Vec<&str> = picks
        .as_array()
        .unwrap()
        .iter()
        .map(|album| album["reason"].as_str().unwrap())
        .collect();
    assert_eq!(reasons, ["often", "longAgo", "barely"]);
}

#[cfg(feature = "demo")]
#[test]
fn what_was_heard_and_added_lately_comes_in_one_load() {
    const EACH: usize = 3;
    let (mut core, dir) = demo_core("find-lately");
    let id = core.load_lately(EACH);
    let updates = poll_reports(&mut core, 1);
    let library = core.library().unwrap();
    let recent = library.albums(AlbumOrder::Recent, EACH, 0).unwrap();
    let _ = std::fs::remove_dir_all(dir);

    assert_eq!(reports(&updates), [report(id, Kind::Lately, Outcome::Ok)]);
    let lately = json_of(&updates, |u| match u {
        Update::Browse(Browse::Lately(json)) => Some(json),
        _ => None,
    });
    assert_eq!(lately["heard"][0]["id"], recent[0].id);
    assert_eq!(lately["heard"].as_array().unwrap().len(), EACH);
    assert_eq!(lately["added"].as_array().unwrap().len(), EACH);
}

/// Newest first; an album the server no longer has is dropped quietly, but stays noted.
#[cfg(feature = "demo")]
#[test]
fn noted_albums_come_newest_first_and_the_gone_are_dropped() {
    let (mut core, dir) = demo_core("later");
    let albums = core
        .library()
        .unwrap()
        .albums(AlbumOrder::Recent, 2, 0)
        .unwrap();
    core.note_later(&albums[0].id);
    core.note_later("gone-album");
    core.note_later(&albums[1].id);

    let id = core.load_later();
    let updates = poll_reports(&mut core, 1);
    let ids: Vec<String> = serde_json::from_str(&core.later_ids()).unwrap();
    core.unnote_later(&albums[1].id);
    let after: Vec<String> = serde_json::from_str(&core.later_ids()).unwrap();
    let _ = std::fs::remove_dir_all(dir);

    assert_eq!(reports(&updates), [report(id, Kind::Later, Outcome::Ok)]);
    let json = updates.iter().find_map(|u| match u {
        Update::Browse(Browse::Later(json)) => Some(json),
        _ => None,
    });
    let shown: Value = serde_json::from_str(json.unwrap()).unwrap();
    assert_eq!(shown[0]["id"], albums[1].id);
    assert_eq!(shown[1]["id"], albums[0].id);
    assert_eq!(shown.as_array().unwrap().len(), 2);
    assert_eq!(ids, [&albums[1].id, "gone-album", &albums[0].id]);
    assert_eq!(after, ["gone-album", &albums[0].id]);
}

#[cfg(feature = "demo")]
#[test]
fn unheard_albums_are_often_played_and_old() {
    const UNHEARD_COUNT: usize = 4;
    let (mut core, dir) = demo_core("find-unheard");
    let id = core.load_unheard(UNHEARD_COUNT);
    let updates = poll_reports(&mut core, 1);
    let _ = std::fs::remove_dir_all(dir);

    assert_eq!(reports(&updates), [report(id, Kind::Unheard, Outcome::Ok)]);
    let albums = json_of(&updates, |u| match u {
        Update::Browse(Browse::Unheard(json)) => Some(json),
        _ => None,
    });
    let albums = albums.as_array().unwrap();
    assert!(!albums.is_empty() && albums.len() <= UNHEARD_COUNT);
    let days: Vec<i64> = albums
        .iter()
        .map(|album| album["lastDays"].as_i64().unwrap())
        .collect();
    assert!(days.iter().all(|days| *days >= 180), "{days:?}");
    let plays: Vec<i64> = albums
        .iter()
        .map(|album| album["plays"].as_i64().unwrap())
        .collect();
    assert!(plays.windows(2).all(|pair| pair[0] >= pair[1]), "{plays:?}");
}

/// Editing playlists: from the core's commands to what the demo library holds.
#[cfg(feature = "demo")]
mod edits {
    use super::*;
    use klang_player::{Library, Player};
    use std::path::Path;

    const WORLD: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../demo/world.json");
    const SILENT: &str = "alsa:null";

    /// A core over the demo library, with its cache and settings in the test's own folder and
    /// the output on the silent device.
    fn quiet_core(name: &str) -> (Core, PathBuf) {
        let dir = temp_dir(name);
        let mut core = Core::at(dir.join("settings.yaml"), KeyStore::Memory);
        core.origin = Origin::Demo;
        let mut settings = core.settings.get();
        settings.output.device = Some(SILENT.to_string());
        core.settings.set(settings);
        let library = Library::demo(Path::new(WORLD), &dir).unwrap();
        core.player =
            Some(Player::with_library(core.settings.clone(), library, dir.clone()).unwrap());

        (core, dir)
    }

    fn song_ids(core: &Core, id: &str) -> Vec<String> {
        let (_, songs) = core.library().unwrap().playlist(id).unwrap();
        songs.into_iter().map(|song| song.id).collect()
    }

    /// Runs one write and returns how it ended.
    fn finish(core: &mut Core, id: i32) -> Outcome {
        let updates = poll_reports(core, 1);
        let found = reports(&updates).into_iter().find(|r| r.ticket.id == id);

        found.expect("no report").outcome
    }

    #[test]
    fn an_edit_reaches_the_library_and_reports() {
        let (mut core, dir) = quiet_core("playlist-edit");
        let before = song_ids(&core, "late-night");
        assert!(before.len() >= 3);

        let id = core.move_in_playlist("late-night", 0, 2, &before[0]);
        assert_eq!(finish(&mut core, id), Outcome::Ok);
        let mut moved = before.clone();
        let first = moved.remove(0);
        moved.insert(2, first);
        assert_eq!(song_ids(&core, "late-night"), moved);

        let id = core.remove_from_playlist("late-night", 0, &moved[0]);
        assert_eq!(finish(&mut core, id), Outcome::Ok);
        moved.remove(0);
        assert_eq!(song_ids(&core, "late-night"), moved);

        let id = core.rename_playlist("late-night", "Dusk");
        assert_eq!(finish(&mut core, id), Outcome::Ok);
        let (list, _) = core.library().unwrap().playlist("late-night").unwrap();
        assert_eq!(list.name, "Dusk");

        let id = core.delete_playlist("late-night");
        assert_eq!(finish(&mut core, id), Outcome::Ok);
        assert!(core.library().unwrap().playlist("late-night").is_err());
        drop(core);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn an_edit_that_cannot_be_done_fails_with_a_reason() {
        let (mut core, dir) = quiet_core("playlist-edit-failed");
        let first = song_ids(&core, "late-night").remove(0);
        let id = core.move_in_playlist("late-night", 0, 99, &first);
        let moved = finish(&mut core, id);
        let id = core.delete_playlist("most-played");
        let deleted = finish(&mut core, id);
        drop(core);
        let _ = std::fs::remove_dir_all(dir);

        assert!(matches!(moved, Outcome::Failed(_)), "{moved:?}");
        assert!(matches!(deleted, Outcome::Failed(_)), "{deleted:?}");
    }

    #[test]
    fn an_edit_without_a_player_fails_at_once() {
        let dir = temp_dir("playlist-edit-none");
        let mut core = Core::at(dir.join("settings.yaml"), KeyStore::Memory);
        let id = core.delete_playlist("late-night");
        let updates = core.poll();
        let _ = std::fs::remove_dir_all(dir);

        let found = reports(&updates).into_iter().find(|r| r.ticket.id == id);
        assert!(matches!(found.map(|r| r.outcome), Some(Outcome::Failed(_))));
    }

    /// A place that no longer holds the song the person saw is refused, and nothing changes.
    #[test]
    fn an_edit_of_a_stale_place_is_refused() {
        let (mut core, dir) = quiet_core("playlist-edit-stale");
        let before = song_ids(&core, "late-night");

        let id = core.remove_from_playlist("late-night", 1, &before[0]);
        let removed = finish(&mut core, id);
        let id = core.move_in_playlist("late-night", 0, 1, &before[1]);
        let moved = finish(&mut core, id);
        let after = song_ids(&core, "late-night");
        drop(core);
        let _ = std::fs::remove_dir_all(dir);

        let changed = Outcome::Failed("the playlist changed; reloaded".into());
        assert_eq!(removed, changed);
        assert_eq!(moved, changed);
        assert_eq!(after, before);
    }
}
