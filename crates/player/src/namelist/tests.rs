//! Merging and noting; the list against a server is in `library/find_tests.rs`.

use super::*;

fn song(id: &str, title: &str, plays: u32) -> Song {
    Song {
        id: id.into(),
        title: title.into(),
        play_count: plays,
        ..Song::default()
    }
}

fn hits(songs: Vec<Song>) -> Hits {
    Hits {
        songs,
        ..Hits::default()
    }
}

#[test]
fn the_server_is_newer_and_what_fits_no_name_stands_last() {
    let own = hits(vec![song("a", "Nebelhorn", 1), song("b", "Nebel", 1)]);
    let server = hits(vec![
        song("x", "Something else", 0),
        song("a", "Nebelhorn", 9),
    ]);

    let merged = merge("nebel", own, server, 12);

    let ids: Vec<&str> = merged.songs.iter().map(|song| song.id.as_str()).collect();
    assert_eq!(ids, ["b", "a", "x"]);
    assert_eq!(merged.songs[1].play_count, 9);
    assert_eq!(
        merge("nebel", hits(vec![]), hits(vec![]), 12),
        Hits::default()
    );
}

/// A typo of the own list is a guess: what the server found by other means stands before.
#[test]
fn a_guess_of_the_own_list_stands_behind_the_server() {
    let own = hits(vec![song("a", "Rosen", 0), song("b", "Hosen", 0)]);
    let server = hits(vec![song("x", "Something else", 0)]);

    let merged = merge("rosen", own, server, 2);

    let ids: Vec<&str> = merged.songs.iter().map(|song| song.id.as_str()).collect();
    assert_eq!(ids, ["a", "x"]);
}

#[test]
fn after_failed_fetches_the_looks_grow_apart() {
    const MINUTE: u64 = 60;
    let mut soon = RETRY_SOON;
    let mut minutes = |renewed: Renewed| renewed.pause(&mut soon).as_secs() / MINUTE;

    let failing = [(); 6].map(|()| minutes(Renewed::Failed));
    assert_eq!(failing, [5, 10, 20, 40, 60, 60]);
    assert_eq!(minutes(Renewed::Refused), 60);
    assert_eq!(minutes(Renewed::Done), 60);
    assert_eq!(minutes(Renewed::Failed), 5);
}

/// A record says as little as it can, and reads back the same.
#[test]
fn a_row_reads_back_as_the_record() {
    let song = song("a", "Nebelhorn", 3);
    let row = row(&song).unwrap();

    assert!(!row.get().contains("null"), "{}", row.get());
    assert_eq!(serde_json::from_str::<Song>(row.get()).unwrap(), song);
}

#[test]
fn without_an_owner_nothing_is_kept() {
    let dir = tempfile::tempdir().unwrap();
    let names = Names::new(dir.path(), None);
    names.saw_songs(&[song("a", "Nebelhorn", 1)]);

    assert!(names.find("nebelhorn", 12).is_none());
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0);
}

/// Memory, file and times of a whole list: run by hand, in release, with `--ignored`.
#[test]
#[ignore = "measures a list of 200 000 songs"]
#[expect(clippy::print_stdout, reason = "the measured times are what it says")]
fn a_list_of_200_000_songs() {
    const COUNT: usize = 200_000;
    let person = |n: usize| klang_navidrome::Person {
        id: format!("artist{n:028}"),
        name: format!("Artist Number {n}"),
    };
    let songs = (0..COUNT).map(|n| Song {
        id: format!("{n:032}"),
        title: format!("A Title Of A Song {}", n % 40_000),
        artist: person(n / 20).name,
        album: format!("Album Number {}", n / 10),
        album_id: format!("{:032}", n / 10),
        duration_s: 217,
        suffix: "flac".into(),
        bit_rate: Some(987),
        sampling_rate: Some(44_100),
        bit_depth: Some(16),
        channels: Some(2),
        track: Some(3),
        year: Some(1999),
        genre: Some("Rock".into()),
        genres: vec!["Rock".into()],
        artists: vec![person(n / 20)],
        album_artists: vec![person(n / 20)],
        cover: Some(format!("mf-{n:032}")),
        ..Song::default()
    });
    let dir = tempfile::tempdir().unwrap();
    let names = Names::new(dir.path(), Some("measure".into()));
    let owner = names.owner.unwrap();
    let mut gathered = Gathered::default();
    gathered.take(songs.collect::<Vec<_>>());
    let file = File {
        owner: 0,
        fetched_s: 0,
        song_count: None,
        songs: gathered.rows,
        albums: Vec::new(),
        artists: Vec::new(),
    };
    drop(gathered.ids);
    let writing = std::time::Instant::now();
    names.adopt(file, owner);
    let written = writing.elapsed();
    let size = std::fs::metadata(&names.file).unwrap().len() >> 20;
    drop(names);

    let names = Names::new(dir.path(), Some("measure".into()));
    let reading = std::time::Instant::now();
    names.find("x", 12).unwrap();
    let read = reading.elapsed();
    let list = names.state().list.clone().unwrap();
    let rows: usize = list.songs.rows.iter().map(|row| row.get().len()).sum();
    let held = (rows + list.songs.index.bytes()) >> 20;
    let asking = std::time::Instant::now();
    let found = names.find("title nubmer 1234", 12).unwrap();
    println!(
        "file {size} MiB, built and written in {written:.1?}, read in {read:.1?}, \
         {held} MiB held, a search {:.1?} ({} songs)",
        asking.elapsed(),
        found.songs.len(),
    );
}
