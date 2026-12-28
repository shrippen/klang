use std::fs;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use klang_milkdrop::State;

use super::*;

const FRAME: f64 = 1.0 / 60.0;

fn folder(count: usize) -> tempfile::TempDir {
    let folder = tempfile::tempdir().unwrap();
    for i in 0..count {
        fs::write(
            folder.path().join(format!("{i}.milk")),
            format!("zoom={i}\n"),
        )
        .unwrap();
    }
    folder
}

fn told(folder: &tempfile::TempDir, live: bool) -> Told {
    Told {
        folder: folder.path().to_string_lossy().into(),
        song: "a".into(),
        live,
        ..Default::default()
    }
}

/// Steps until a preset is to be loaded or `seconds` are over.
fn next_load(dance: &mut Dance, seconds: f64) -> Option<(f64, PathBuf)> {
    let began = Instant::now();
    let mut passed = 0.0;
    while passed < seconds {
        assert!(began.elapsed() < Duration::from_secs(20), "scan never done");
        let load = dance.step(FRAME, &State::Shown);
        if let Some(path) = load {
            return Some((passed, path));
        }
        // the scan runs beside the frames
        if dance.scanning() {
            std::thread::sleep(Duration::from_millis(1));
            continue;
        }
        passed += FRAME;
    }
    None
}

#[test]
fn opened_paused_it_counts_shows_one_preset_and_rests() {
    let folder = folder(3);
    let mut dance = Dance::new(1);
    dance.tell(&told(&folder, false));
    next_load(&mut dance, 1.0).expect("one preset");
    assert_eq!(dance.presets(), 3);
    let mut frames = 0;
    while dance.awake() {
        assert!(dance.step(FRAME, &State::Shown).is_none(), "only one");
        frames += 1;
        assert!(frames < 60);
    }
}

#[test]
fn the_first_preset_stays() {
    let folder = folder(5);
    let mut dance = Dance::new(1);
    dance.tell(&told(&folder, true));
    next_load(&mut dance, 1.0).expect("a first preset");
    assert_eq!(next_load(&mut dance, 2.0), None);
}

#[test]
fn a_pause_comes_to_rest_within_a_second() {
    let folder = folder(3);
    let mut dance = Dance::new(1);
    dance.tell(&told(&folder, true));
    next_load(&mut dance, 1.0).expect("a first preset");
    dance.tell(&told(&folder, false));
    let began = dance.time();
    let mut frames = 0;
    while dance.awake() {
        assert!(dance.step(FRAME, &State::Shown).is_none(), "nothing loads");
        frames += 1;
        assert!(frames < 60);
    }
    let moved = dance.time() - began;
    assert!(moved > 0.2 && moved < 0.8, "{moved}");
    let still = dance.time();
    dance.step(FRAME, &State::Shown);
    assert_eq!(dance.time(), still);
}

#[test]
fn a_wish_loads_even_paused() {
    let folder = folder(3);
    let mut dance = Dance::new(1);
    dance.tell(&told(&folder, true));
    let (_, first) = next_load(&mut dance, 1.0).unwrap();
    dance.tell(&told(&folder, false));
    while dance.awake() {
        dance.step(FRAME, &State::Shown);
    }
    dance.wish(Command::Next);
    let (_, second) = next_load(&mut dance, 1.0).expect("the next one");
    assert_ne!(first, second);
    // and back
    dance.wish(Command::Previous);
    assert_eq!(next_load(&mut dance, 1.0).unwrap().1, first);
}

#[test]
fn it_changes_on_a_bar_of_the_song() {
    let folder = folder(3);
    let mut dance = Dance::new(1);
    let mut all = told(&folder, true);
    // bars every 3 s of the song, which is at 100 s
    let bars: Vec<String> = (0..80).map(|i| (i * 3).to_string()).collect();
    all.grid = format!(r#"{{"id":"a","bars":[{}]}}"#, bars.join(","));
    all.position = 100.0;
    dance.tell(&all);
    next_load(&mut dance, 1.0).unwrap();
    let began = dance.time();
    let (_, _) = next_load(&mut dance, 40.0).expect("a change after half a minute");
    let position = 100.0 + dance.time();
    assert!(
        position % 3.0 < 0.1,
        "{position} s is no bar, since {began}"
    );
}

#[test]
fn only_favorites_while_some_are_there() {
    let folder = folder(5);
    let mut dance = Dance::new(1);
    let mut all = told(&folder, true);
    let kept = folder.path().join("3.milk");
    all.favorites = serde_json::json!([kept.to_string_lossy(), "/gone.milk"]).to_string();
    all.only_favorites = true;
    dance.tell(&all);
    for _ in 0..3 {
        assert_eq!(next_load(&mut dance, 40.0).unwrap().1, kept);
        dance.wish(Command::Next);
    }
}

#[test]
fn a_preset_that_fails_is_left_for_another() {
    let folder = folder(2);
    let mut dance = Dance::new(1);
    dance.tell(&told(&folder, true));
    let (_, first) = next_load(&mut dance, 1.0).unwrap();
    let second = dance
        .step(FRAME, &State::Failed(first.clone()))
        .expect("another");
    assert_ne!(first, second);
    assert!(dance.step(FRAME, &State::Failed(second.clone())).is_none());
    assert_eq!(dance.status(&State::Failed(second)), Status::Failed);
}

#[test]
fn says_why_there_is_nothing() {
    let empty = tempfile::tempdir().unwrap();
    let mut dance = Dance::new(1);
    assert_eq!(dance.status(&State::Empty), Status::NoFolder);
    dance.tell(&told(&empty, true));
    next_load(&mut dance, 0.5);
    assert_eq!(dance.status(&State::Empty), Status::Empty);
}

#[test]
fn samples_as_the_player_says_them() {
    let (rate, samples) = heard(r#"{"rate":44100,"samples":[1,-2,32767,-32768]}"#).unwrap();
    assert_eq!((rate, samples), (44_100, vec![1, -2, 32767, -32768]));
    assert!(heard("").is_none() && heard(r#"{"rate":1,"samples":[]}"#).is_none());
}

#[test]
fn a_new_folder_inherits_nothing_of_the_old() {
    let [broken, good, many, few] = [3, 3, 20, 2].map(folder);
    let mut dance = Dance::new(1);
    dance.tell(&told(&broken, true));
    let mut load = next_load(&mut dance, 1.0);
    while let Some((_, path)) = load {
        load = dance
            .step(FRAME, &State::Failed(path))
            .map(|path| (0.0, path));
    }

    dance.tell(&told(&good, true));
    let (_, path) = next_load(&mut dance, 1.0).expect("a preset of the good folder");
    assert!(path.starts_with(good.path()));
    assert_eq!(dance.status(&State::Shown), Status::Shown);

    dance.tell(&told(&many, true));
    next_load(&mut dance, 1.0).unwrap();
    for _ in 0..19 {
        dance.wish(Command::Next);
        next_load(&mut dance, 1.0).unwrap();
    }
    dance.tell(&told(&few, true));
    next_load(&mut dance, 1.0).unwrap();
    dance.wish(Command::Previous);
    if let Some((_, path)) = next_load(&mut dance, 1.0) {
        assert!(path.starts_with(few.path()), "{path:?}");
    }
    assert!(dance.path().is_some_and(|p| p.starts_with(few.path())));
}

mod random;
