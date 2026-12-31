//! The names klang searches in, new in 0.2 (`namelist.rs`).

use super::*;
use crate::namelist::{Kept as NamesKept, Names};

const NAMES_WRITTEN: &str = "0.2";

fn album() -> Album {
    Album {
        id: "al-1".into(),
        name: "Gleis Sieben".into(),
        artist: "Die Laternen".into(),
        artist_id: "ar-1".into(),
        year: Some(1987),
        genre: Some("Dream Pop".into()),
        song_count: 9,
        duration_s: 2210,
        play_count: 12,
        played: Some("2026-11-02T21:14:00Z".into()),
        starred: true,
        rating: 5,
        cover: Some("al-1_cover".into()),
        release: Release {
            version: "Deluxe".into(),
            types: vec!["Album".into()],
            labels: vec!["Hafenton".into()],
            original_year: Some(1986),
            year: Some(1987),
            disc_titles: vec![DiscTitle {
                disc: 2,
                title: "Demos".into(),
            }],
            genres: vec!["Dream Pop".into()],
            moods: vec!["Still".into()],
            compilation: true,
        },
    }
}

fn artist() -> Artist {
    Artist {
        id: "ar-1".into(),
        name: "Die Laternen".into(),
        album_count: 4,
        cover: Some("ar-1_cover".into()),
        starred: true,
        rating: 3,
    }
}

#[test]
fn the_names_file() {
    let kept = NamesKept {
        fetched_s: 1_793_650_000,
        song_count: Some(9),
        songs: vec![song()],
        albums: vec![album()],
        artists: vec![artist()],
    };
    let dir = tempfile::tempdir().unwrap();
    let names = || {
        Names::new(
            dir.path(),
            Some("http://music.example:4533\nmira".to_string()),
        )
    };
    let written = dir.path().join("names-1.yaml");

    // The file of 0.2 reads as this, record for record.
    let fixed = text(&fixture(NAMES_WRITTEN, "names-1.yaml"));
    std::fs::write(&written, &fixed).unwrap();
    assert_eq!(names().read_back().as_ref(), Some(&kept));

    // And klang writes the same, whatever the order within a record.
    names().write(&kept);
    let now = text(&written);
    let value = |text: &str| serde_json::from_str::<serde_json::Value>(text).unwrap();
    assert_eq!(value(&now), value(&fixed), "klang writes {now}");

    let album = Album {
        release: Release {
            disc_titles: vec![DiscTitle::default()],
            ..Release::default()
        },
        ..Album::default()
    };
    let default = json!({
        "owner": 0, "fetched-s": 0, "song-count": 0,
        "songs": [plain_song()], "albums": [album], "artists": [Artist::default()],
    });
    let mut found = Vec::new();
    let default = serde_norway::to_value(default).unwrap();
    let file = serde_norway::from_str(&fixed).unwrap();
    unsaid(&file, &default, "", &mut found);
    assert!(found.is_empty(), "the example holds too little: {found:?}");
}
