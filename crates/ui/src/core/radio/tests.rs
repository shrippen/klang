//! A radio from an album or an artist: what plays first, and what its seeds are.

use std::time::{Duration, Instant};

use klang_player::{AlbumOrder, KeyStore};

use super::super::{Core, Kind, Origin as Source, Outcome, Update};
use super::*;

/// A core with the demo's player open.
fn demo_core(name: &str) -> (Core, std::path::PathBuf) {
    let dir = std::env::temp_dir().join(format!("klang-radio-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let mut core = Core::at(dir.join("settings.yaml"), KeyStore::Memory);
    core.origin = Source::Demo;
    core.connect();
    (core, dir)
}

/// Polls until the radio's load reported (or the time is up); what it reported.
fn reported(core: &mut Core) -> Option<(Kind, Outcome)> {
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(30) {
        for update in core.poll() {
            if let Update::Loaded(report) = update {
                return Some((report.ticket.kind, report.outcome));
            }
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    None
}

/// The song playing, once there is one.
fn playing(core: &Core) -> String {
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(20) {
        let status = core.player.as_ref().unwrap().status();
        if let Some(song) = status.song {
            return song.id;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    panic!("nothing plays");
}

#[test]
fn an_album_radio_starts_with_the_album() {
    let (mut core, dir) = demo_core("album");
    let library = core.library().unwrap();
    let album = library
        .albums(AlbumOrder::Frequent, 1, 0)
        .unwrap()
        .remove(0);
    let (_, songs) = library.album(&album.id).unwrap();

    core.radio(What::Album, &album.id);
    let report = reported(&mut core);
    let first = playing(&core);
    core.player = None;
    let _ = std::fs::remove_dir_all(dir);

    assert_eq!(report, Some((Kind::Radio, Outcome::Ok)));
    assert_eq!(first, songs[0].id);
}

#[test]
fn an_artist_radio_starts_from_their_songs() {
    let (core, dir) = demo_core("artist");
    let library = core.library().unwrap();
    let album = library
        .albums(AlbumOrder::Frequent, 1, 0)
        .unwrap()
        .remove(0);
    let (_, songs) = library.album(&album.id).unwrap();
    let seeds = seeds(&library, Origin::Artist, &album.artist_id).unwrap();
    let _ = std::fs::remove_dir_all(dir);

    assert_eq!(seeds.first().map(|seed| &seed.id), Some(&songs[0].id));
}

/// Albums give in turn, and the seeds stop at the cap.
#[test]
fn the_seeds_of_many_albums_are_spread() {
    let song = |id: String| Song {
        id,
        ..Song::default()
    };
    let shelf = |album: usize, count: usize| -> Vec<Song> {
        (0..count).map(|n| song(format!("{album}-{n}"))).collect()
    };
    let seeds = spread(vec![shelf(0, 30), shelf(1, 1), shelf(2, 30)]);
    let ids: Vec<&str> = seeds.iter().map(|seed| seed.id.as_str()).collect();

    assert_eq!(seeds.len(), SEED_CAP);
    assert_eq!(ids[..5], ["0-0", "1-0", "2-0", "0-1", "2-1"]);
}

#[test]
fn a_radio_without_songs_is_a_failure() {
    assert!(playable(Vec::new()).is_err());
}

#[test]
fn a_radio_from_a_song_is_no_radio() {
    let (mut core, dir) = demo_core("song");

    core.radio(What::Song, "any");
    let report = reported(&mut core);
    core.player = None;
    let _ = std::fs::remove_dir_all(dir);

    let failed = Outcome::Failed("no such radio".into());
    assert_eq!(report, Some((Kind::Radio, failed)));
}
