//! A library whose servers cannot be opened: what still works, and what the person reads
//! when something does not.

use super::*;
use crate::history::{Listen, Missing};

/// What a blank Navidrome address reads as.
const NO_ADDRESS: &str = "Navidrome: The Navidrome address must start with http:// or https://";

/// No Navidrome address; AudioMuse-AI has one, so only the former is the reason.
fn open(dir: &Path) -> Library {
    let mut settings = Settings::default();
    settings.audiomuse.url = "http://127.0.0.1:9".into();
    Library::open(&settings, dir, dir.join("history.yaml")).unwrap()
}

fn song() -> Song {
    Song {
        id: "s".into(),
        suffix: "flac".into(),
        ..Song::default()
    }
}

fn why<T>(asked: Result<T, Error>) -> String {
    match asked {
        Ok(_) => "answered".into(),
        Err(why) => why.to_string(),
    }
}

#[test]
fn every_ask_of_a_server_fails_with_the_reason() {
    let dir = tempfile::tempdir().unwrap();
    let library = open(dir.path());
    let ids = vec!["s".to_string()];
    let mut ready = false;

    let asks = [
        ("song", why(library.song("s"))),
        ("search", why(library.search("q", 1))),
        ("random", why(library.random(1))),
        ("albums", why(library.albums(AlbumOrder::Newest, 1, 0))),
        ("genres", why(library.genres())),
        ("album", why(library.album("a"))),
        ("artist", why(library.artist("a"))),
        ("artist_info", why(library.artist_info("a"))),
        ("album_notes", why(library.album_notes("a"))),
        ("top_songs", why(library.top_songs("n", 1))),
        ("playlists", why(library.playlists())),
        ("playlist", why(library.playlist("p"))),
        ("create_playlist", why(library.create_playlist("n", &ids))),
        ("add_to_playlist", why(library.add_to_playlist("p", &ids))),
        ("rename_playlist", why(library.rename_playlist("p", "n"))),
        ("delete_playlist", why(library.delete_playlist("p"))),
        ("remove", why(library.remove_from_playlist("p", 0, "s"))),
        ("move", why(library.move_in_playlist("p", 0, 1, "s"))),
        ("shelf", why(library.shelf(AlbumOrder::Newest, 1))),
        ("scrobble", why(library.scrobble("s", Scrobble::Played))),
        (
            "mark",
            why(library.mark(Markable::Song, "s", Mark::Starred)),
        ),
        ("lyrics", why(library.lyrics("s"))),
        ("similar", why(library.similar("s", 1))),
        ("describe", why(library.describe("rain", 1))),
        ("path", why(library.path("a", "b", 2))),
        ("scores", why(library.scores(&ids))),
        ("catalog", why(library.catalog(1))),
        ("sounds", why(library.sounds(Vec::new()))),
        ("server_plan", why(library.server_plan("a", "b"))),
        ("fetch", why(library.fetch(&song()))),
        (
            "fetch_early",
            why(library.fetch_early(&song(), |_, _| ready = true)),
        ),
        ("waveform", why(library.waveform(&song()))),
        ("cover", why(library.cover("c", 64))),
    ];

    for (ask, why) in asks {
        assert_eq!(why, NO_ADDRESS, "{ask}");
    }
    assert!(!ready, "a song without servers was ready");
}

#[test]
fn audiomuse_is_not_there_without_navidrome() {
    let dir = tempfile::tempdir().unwrap();
    let has = open(dir.path()).has_audiomuse();

    assert!(!has);
}

#[test]
fn the_history_needs_no_server() {
    let dir = tempfile::tempdir().unwrap();
    let library = open(dir.path());
    let empty = library.history(&[], &|| true).map(|history| history.rows);
    history::append(
        library.history_file(),
        Listen {
            year: 2026,
            album_id: "a".into(),
            seconds: 3600.0,
            song_id: None,
            artist: None,
            at: None,
            radio: false,
        },
    );
    let shares = library
        .history(&[], &|| true)
        .map(|history| history.rows)
        .unwrap();
    let heard = library.heard(&[], &|| true).unwrap().rows;
    std::fs::write(library.history_file(), "{").unwrap();
    let broken = library.history(&[], &|| true).map(|history| history.rows);

    assert_eq!(empty, Ok(Vec::new()));
    assert_eq!(shares.len(), 1);
    assert_eq!((shares[0].year, shares[0].hours), (2026, 1.0));
    assert_eq!(heard[0].album, Err(Missing::Failed(NO_ADDRESS.into())));
    assert!(broken.unwrap_err().contains("not readable"));
}

#[test]
fn what_is_kept_on_disk_needs_no_server() {
    let dir = tempfile::tempdir().unwrap();
    let library = open(dir.path());
    let none = library.later_albums();
    library.note_later("a", 1).unwrap();
    let noted = library.noted_later().len();
    let asked = why(library.later_albums());
    let points = vec![0.5; waveform::POINTS];
    waveform::write(&library.waves, "s", &points);
    let wave = library.waveform(&song());

    assert_eq!(none, Ok(Vec::new()));
    assert_eq!(noted, 1);
    assert_eq!(asked, NO_ADDRESS);
    assert_eq!(wave, Ok(points));
}

/// Kept grids and waveforms are read.
#[test]
fn kept_grids_and_waveforms_are_read() {
    let dir = tempfile::tempdir().unwrap();
    let library = open(dir.path());
    let grid = library.grids.join("s.yaml");

    std::fs::write(
        &grid,
        "!beats\nbpm: 120.0\nconfidence: 0.5\ndownbeats:\n- 0.5\n- 2.5\nloudness_db:\n- -12.0\n- -12.0\n\
         doubted: []\nkeys: []\n",
    )
    .unwrap();
    let found = library.grid(&song());
    std::fs::write(&grid, "!untrusted no steady beat\n").unwrap();
    let none = library.grid(&song());
    let text = "- 0.25\n".repeat(waveform::POINTS);
    std::fs::write(library.waves.join("s.yaml"), text).unwrap();
    let wave = library.waveform(&song());

    let found = found.unwrap().expect("a grid");
    assert_eq!((found.bpm, found.downbeats), (120.0, vec![0.5, 2.5]));
    assert_eq!(none.unwrap(), None);
    assert_eq!(wave, Ok(vec![0.25; waveform::POINTS]));
}

/// Songs and pictures fetched while there were servers are still served.
#[cfg(feature = "demo")]
#[test]
fn kept_files_are_served_without_a_server() {
    let world = Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../demo/world.json"
    ));
    let dir = tempfile::tempdir().unwrap();
    let before = Library::demo(world, dir.path()).unwrap();
    let song = before.random(1).unwrap().remove(0);
    let audio = before.fetch(&song).unwrap();
    let cover = before.cover("harbour-lights", 64).unwrap();

    let library = open(dir.path());
    let mut early = None;
    let fetched = library.fetch(&song);
    let fetched_early = library.fetch_early(&song, |path, _| early = Some(path));
    let shown = library.cover("harbour-lights", 64);

    assert_eq!(fetched, Ok(audio.clone()));
    assert_eq!(fetched_early, Ok(audio.clone()));
    assert_eq!(early, Some(audio));
    assert_eq!(shown, Ok(cover));
}

/// An AudioMuse-AI address that cannot be used keeps the servers shut too, and says so.
#[test]
fn a_bad_audiomuse_address_is_the_reason() {
    let dir = tempfile::tempdir().unwrap();
    let mut settings = Settings::default();
    settings.navidrome.url = "http://127.0.0.1:9".into();
    settings.audiomuse.url = "music.lan:8000".into();
    let library = Library::open(&settings, dir.path(), dir.path().join("history.yaml")).unwrap();
    let asked = why(library.random(1));
    let has = library.has_audiomuse();

    assert_eq!(
        asked,
        "AudioMuse-AI: the address must start with http:// or https://"
    );
    assert!(!has);
}
