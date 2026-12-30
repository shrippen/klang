use std::time::{Duration, Instant};

use super::*;

fn song(id: &str) -> Song {
    Song {
        id: id.into(),
        ..Song::default()
    }
}

fn score(id: &str, energy: f32, tempo: f32, key: &str, scale: &str) -> Score {
    Score {
        id: id.into(),
        tempo: Some(tempo),
        energy: Some(energy),
        key: Some(key.into()),
        scale: Some(scale.into()),
        ..Score::default()
    }
}

fn ordered(ids: &[&str], scores: &[Score]) -> Vec<String> {
    let songs = ids.iter().map(|id| song(id)).collect();
    order(songs, scores)
        .into_iter()
        .map(|song| song.id)
        .collect()
}

fn plain(id: &str, energy: f32) -> Score {
    score(id, energy, 120.0, "C", "major")
}

#[test]
fn each_song_leads_to_a_near_one_and_the_first_stays() {
    let scores = [
        plain("a", 0.1),
        plain("b", 0.9),
        plain("c", 0.2),
        plain("d", 0.6),
    ];
    assert_eq!(
        ordered(&["a", "b", "c", "d"], &scores),
        ["a", "c", "d", "b"]
    );
    // Begun in the middle, it goes one way and then the other.
    assert_eq!(
        ordered(&["d", "a", "b", "c"], &scores),
        ["d", "b", "c", "a"]
    );
}

#[test]
fn tempo_decides_between_songs_that_sound_alike() {
    let scores = [
        score("a", 0.5, 100.0, "C", "major"),
        score("far", 0.5, 137.0, "C", "major"),
        score("double", 0.5, 201.0, "C", "major"),
    ];
    assert_eq!(
        ordered(&["a", "far", "double"], &scores),
        ["a", "double", "far"]
    );
}

#[test]
fn a_key_that_mixes_comes_first() {
    let scores = [
        score("a", 0.5, 120.0, "C", "major"),
        score("clash", 0.5, 120.0, "F#", "major"),
        score("fifth", 0.5, 120.0, "G", "major"),
    ];
    assert_eq!(
        ordered(&["a", "clash", "fifth"], &scores),
        ["a", "fifth", "clash"]
    );
}

#[test]
fn keys_are_read_as_named() {
    let read = |name: &str, scale: &str| key(&score("a", 0.0, 0.0, name, scale));
    let minor = |tonic| {
        Some(Key {
            tonic,
            mode: Mode::Minor,
        })
    };
    assert_eq!(read("A", "minor"), minor(9));
    assert_eq!(read("D#", "minor"), minor(3));
    assert_eq!(read("Eb", "minor"), minor(3));
    assert_eq!(read("Cb", "minor"), minor(11));
    assert_eq!(read("H", "minor"), None);
    assert_eq!(read("C", "dorian"), None);
}

#[test]
fn unknown_songs_keep_their_order_at_the_end() {
    let scores = [plain("a", 0.1), plain("b", 0.9), plain("c", 0.2)];
    let found = ordered(&["y", "a", "x", "b", "c"], &scores);
    assert_eq!(found, ["a", "c", "b", "y", "x"]);
    assert_eq!(ordered(&["y", "x"], &[]), ["y", "x"]);
    assert!(ordered(&[], &scores).is_empty());
}

#[test]
fn a_song_twice_stays_twice() {
    let scores = [plain("a", 0.1), plain("b", 0.9)];
    assert_eq!(ordered(&["a", "b", "a"], &scores), ["a", "b", "a"]);
}

#[test]
fn a_song_never_follows_itself_where_another_fits_between() {
    let scores = [plain("a", 0.1), plain("b", 0.5), plain("c", 0.9)];
    let lists: [&[&str]; 3] = [
        &["a", "a", "b"],
        &["a", "b", "c", "c"],
        &["a", "c", "c", "b", "b"],
    ];
    for list in lists {
        let found = ordered(list, &scores);
        assert!(found.windows(2).all(|pair| pair[0] != pair[1]), "{found:?}");
        assert_eq!(found.len(), list.len());
    }
    assert_eq!(ordered(&["a", "a"], &scores), ["a", "a"]);
}

/// Energies, tempos and keys all over the place, the same every run.
fn many(count: usize) -> (Vec<Song>, Vec<Score>) {
    const KEYS: [&str; 5] = ["C", "D#", "F", "G", "A#"];
    let scores: Vec<Score> = (0..count)
        .map(|i| {
            let energy = (i * 7919 % 1000) as f32 / 1000.0;
            let tempo = 70.0 + (i * 613 % 110) as f32;
            score(&i.to_string(), energy, tempo, KEYS[i % KEYS.len()], "minor")
        })
        .collect();
    let songs = scores.iter().map(|score| song(&score.id)).collect();
    (songs, scores)
}

#[test]
fn a_thousand_songs_are_ordered_soon_and_the_same_every_time() {
    let (songs, scores) = many(1000);
    let started = Instant::now();
    let first = order(songs.clone(), &scores);
    assert!(
        started.elapsed() < Duration::from_secs(20),
        "{:?}",
        started.elapsed()
    );

    assert_eq!(first, order(songs, &scores));
    let mut ids: Vec<&str> = first.iter().map(|song| song.id.as_str()).collect();
    assert_eq!(ids[0], "0");
    ids.sort();
    ids.dedup();
    assert_eq!(ids.len(), 1000);
}
