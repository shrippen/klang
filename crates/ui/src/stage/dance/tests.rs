use std::fs;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use klang_milkdrop::{Light, State};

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
fn without_a_folder_it_rests() {
    let mut dance = Dance::new(1);
    let mut all = Told {
        folder: "/nowhere/at/all".into(),
        ..Default::default()
    };
    all.live = false;
    dance.tell(&all);
    next_load(&mut dance, 3.0);
    assert!(!dance.awake());
    assert_eq!(dance.status(&State::Empty), Status::NoFolder);
}

#[test]
fn another_chooses_and_this_one_follows() {
    let folder = folder(4);
    let mut dance = Dance::new(1);
    let mut all = told(&folder, true);
    let path = folder.path().join("2.milk");
    all.follow = path.to_string_lossy().into();
    dance.tell(&all);
    assert_eq!(next_load(&mut dance, 1.0).unwrap().1, path);
    // nor after half a minute, nor when asked
    dance.wish(Command::Next);
    assert!(next_load(&mut dance, 40.0).is_none());

    // followed while paused, too
    all.live = false;
    all.follow = folder.path().join("3.milk").to_string_lossy().into();
    dance.tell(&all);
    assert_eq!(
        next_load(&mut dance, 1.0).unwrap().1,
        folder.path().join("3.milk")
    );

    // alone again it goes on with the same, and back through what it followed
    all.follow = String::new();
    all.live = true;
    dance.tell(&all);
    assert!(next_load(&mut dance, 5.0).is_none());
    assert_eq!(dance.path(), Some(folder.path().join("3.milk").as_path()));
    dance.wish(Command::Previous);
    assert_eq!(next_load(&mut dance, 1.0).unwrap().1, path);
}

#[test]
fn a_preset_followed_that_fails_is_not_asked_again() {
    let folder = folder(3);
    let mut dance = Dance::new(1);
    let mut all = told(&folder, true);
    let path = folder.path().join("2.milk");
    all.follow = path.to_string_lossy().into();
    dance.tell(&all);
    next_load(&mut dance, 1.0).unwrap();
    let other = dance.step(FRAME, &State::Failed(path.clone()));
    assert_ne!(other, Some(path.clone()));
    assert_ne!(dance.step(FRAME, &State::Shown), Some(path));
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

/// Where the count slipped, a line is no bar to change on: the change comes without one.
#[test]
fn it_waits_for_no_bar_where_the_count_slipped() {
    let folder = folder(3);
    let mut dance = Dance::new(1);
    let mut all = told(&folder, true);
    // lines every 40 s of the song from 101 s on, none of them to go by
    let bars: Vec<String> = (0..4).map(|i| (101 + i * 40).to_string()).collect();
    let unsure = "0,1,2,3";
    all.grid = format!(
        r#"{{"id":"a","bars":[{}],"unsure":[{unsure}]}}"#,
        bars.join(",")
    );
    all.position = 100.0;
    dance.tell(&all);
    next_load(&mut dance, 1.0).unwrap();

    next_load(&mut dance, 40.0).expect("a change after half a minute");
    let position = 100.0 + dance.time();
    assert!(
        (position - 141.0).abs() > 0.5,
        "{position} s waits for a line"
    );
}

/// The window has one grid: another song's, loaded for something else, takes no bars.
#[test]
fn another_songs_grid_takes_none_of_its_bars() {
    let folder = folder(3);
    let mut dance = Dance::new(1);
    let mut all = told(&folder, true);
    let bars: Vec<String> = (0..80).map(|i| (i * 3).to_string()).collect();
    all.grid = format!(r#"{{"id":"a","bars":[{}]}}"#, bars.join(","));
    all.position = 100.0;
    dance.tell(&all);
    all.grid = r#"{"id":"b","bars":[1,2]}"#.to_string();
    dance.tell(&all);
    next_load(&mut dance, 1.0).unwrap();
    next_load(&mut dance, 40.0).expect("a change after half a minute");
    let position = 100.0 + dance.time();
    assert!(position % 3.0 < 0.1, "{position} s is no bar");
}

/// The fingerprint a favorite of the text `zoom=3\n` is kept by.
const ZOOM_3: &str = "3a087d7e5f524da0";

fn only(folder: &tempfile::TempDir) -> Told {
    let mut all = told(folder, true);
    all.favorites = serde_json::json!([ZOOM_3, "/gone.milk"]).to_string();
    all.only_favorites = true;
    all
}

/// Every preset loaded is the one of that text.
fn stays_with_the_favorite(dance: &mut Dance, kept: &std::path::Path) {
    for _ in 0..3 {
        assert_eq!(next_load(dance, 40.0).unwrap().1, kept);
        dance.wish(Command::Next);
    }
}

#[test]
fn only_favorites_while_some_are_there() {
    let folder = folder(5);
    let mut dance = Dance::new(1);
    dance.tell(&only(&folder));
    stays_with_the_favorite(&mut dance, &folder.path().join("3.milk"));
    assert!(!dance.no_favorite());
}

/// As the window reads the list: what is no text is passed over, not all of it.
#[test]
fn an_entry_that_is_no_text_is_passed_over() {
    let folder = folder(5);
    let mut dance = Dance::new(1);
    let mut told = only(&folder);
    told.favorites = serde_json::json!([ZOOM_3, 5, null, ["x"]]).to_string();
    dance.tell(&told);
    stays_with_the_favorite(&mut dance, &folder.path().join("3.milk"));
    assert!(!dance.no_favorite());
}

/// While the next one loads the old one shows, and the star is about what shows.
#[test]
fn the_fingerprint_is_of_the_preset_that_shows() {
    let folder = folder(5);
    let mut dance = Dance::new(1);
    dance.tell(&told(&folder, true));
    let first = next_load(&mut dance, 1.0).unwrap().1;
    let print = dance.fingerprint(&first).unwrap();
    dance.wish(Command::Next);
    let second = next_load(&mut dance, 40.0).unwrap().1;

    assert_ne!(first, second);
    assert_eq!(dance.fingerprint(&first), Some(print.clone()));
    assert_ne!(dance.fingerprint(&second), Some(print));
    assert_eq!(dance.fingerprint(std::path::Path::new("/gone.milk")), None);
}

/// Another folder, or a newer collection: other paths and names, the same text.
#[test]
fn a_favorite_is_known_wherever_it_lies() {
    let collection = tempfile::tempdir().unwrap();
    let deeper = collection.path().join("v2/Dancer");
    fs::create_dir_all(&deeper).unwrap();
    for i in 0..5 {
        fs::write(
            deeper.join(format!("new {i}.milk")),
            format!("zoom={i}\r\n"),
        )
        .unwrap();
    }
    let mut dance = Dance::new(1);
    dance.tell(&only(&collection));
    stays_with_the_favorite(&mut dance, &deeper.join("new 3.milk"));
}

#[test]
fn a_changed_preset_is_no_favorite_and_that_is_said() {
    let folder = folder(5);
    fs::write(folder.path().join("3.milk"), "zoom=30\n").unwrap();
    let mut dance = Dance::new(1);
    dance.tell(&only(&folder));
    next_load(&mut dance, 1.0).expect("any preset");
    assert!(dance.no_favorite());

    let mut all = only(&folder);
    all.only_favorites = false;
    dance.tell(&all);
    assert!(!dance.no_favorite());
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

/// A dance that plays its first preset, black, with these samples sounding.
fn black(folder: &tempfile::TempDir, told: &Told, level: i16) -> (Dance, PathBuf) {
    let mut dance = Dance::new(1);
    dance.tell(told);
    let (_, first) = next_load(&mut dance, 1.0).expect("a first one");
    assert!(first.starts_with(folder.path()));
    dance.step(FRAME, &State::Shown);
    dance.saw(Light::Dark);
    dance.hear(&[level, -level]);
    (dance, first)
}

const LOUD: i16 = 8000;

#[test]
fn a_preset_that_stays_black_with_music_gives_way() {
    let folder = folder(3);
    let (mut dance, first) = black(&folder, &told(&folder, true), LOUD);
    let (after, next) = next_load(&mut dance, 6.0).expect("another one");
    assert!(after >= DARK_AFTER - 0.1, "{after}");
    assert_ne!(next, first);
}

#[test]
fn black_that_says_nothing_about_the_preset_stays() {
    let folder = folder(3);
    let held = Told {
        held: true,
        ..told(&folder, true)
    };
    for (why, told, level) in [
        ("quiet", told(&folder, true), 100),
        ("held", held, LOUD),
        ("paused", told(&folder, false), LOUD),
    ] {
        let (mut dance, _) = black(&folder, &told, level);
        assert!(next_load(&mut dance, 8.0).is_none(), "{why}");
    }
}

#[test]
fn a_preset_chosen_by_hand_stays_black() {
    let folder = folder(3);
    let (mut dance, _) = black(&folder, &told(&folder, true), LOUD);
    dance.wish(Command::Next);
    next_load(&mut dance, 1.0).expect("the wished one");
    dance.step(FRAME, &State::Shown);
    dance.saw(Light::Dark);
    assert!(next_load(&mut dance, 8.0).is_none());
}

#[test]
fn a_black_picture_at_rest_is_blank() {
    let folder = folder(3);
    let mut dance = Dance::new(1);
    dance.tell(&told(&folder, false));
    next_load(&mut dance, 1.0).expect("one preset");
    for _ in 0..90 {
        dance.step(FRAME, &State::Shown);
    }
    dance.saw(Light::Dark);
    assert!(dance.blank());
    dance.saw(Light::Lit);
    assert!(!dance.blank());
}

#[test]
fn a_pause_lets_a_blend_finish() {
    let folder = folder(3);
    let mut dance = Dance::new(1);
    dance.tell(&told(&folder, true));
    next_load(&mut dance, 1.0).expect("one preset");
    dance.set_blending(true);
    dance.tell(&told(&folder, false));
    for _ in 0..180 {
        dance.step(FRAME, &State::Shown);
    }
    assert!(dance.awake(), "rests half blended");
    dance.set_blending(false);
    for _ in 0..90 {
        dance.step(FRAME, &State::Shown);
    }
    assert!(!dance.awake());
}

#[test]
fn a_followed_preset_that_is_not_there_gives_way() {
    let folder = folder(3);
    let gone = folder.path().join("gone.milk");
    let mut dance = Dance::new(1);
    dance.tell(&Told {
        follow: gone.to_string_lossy().into(),
        ..told(&folder, true)
    });
    let (_, path) = next_load(&mut dance, 1.0).expect("one of the folder");
    assert!(path.starts_with(folder.path()));
}

#[test]
fn a_followed_preset_that_does_not_load_gives_way() {
    let folder = folder(3);
    let broken = folder.path().join("0.milk");
    let mut dance = Dance::new(1);
    dance.tell(&Told {
        follow: broken.to_string_lossy().into(),
        ..told(&folder, true)
    });
    let (_, first) = next_load(&mut dance, 1.0).expect("the followed one");
    assert_eq!(first, broken);
    let failed = State::Failed(first);
    let next = (0..60).find_map(|_| dance.step(FRAME, &failed));
    assert_ne!(next.expect("another one"), broken);
}

/// Playing a station that names `title`.
fn station(folder: &tempfile::TempDir, title: &str) -> Told {
    Told {
        song: String::new(),
        title: title.into(),
        ..told(folder, true)
    }
}

#[test]
fn a_stations_new_title_changes_the_preset() {
    let folder = folder(5);
    let mut dance = Dance::new(1);
    dance.tell(&station(&folder, ""));
    next_load(&mut dance, 1.0).expect("a first preset");
    assert!(next_load(&mut dance, TITLE_APART + 1.0).is_none());

    dance.tell(&station(&folder, "one"));
    next_load(&mut dance, 1.0).expect("a change with the title");
    // again, or quickly after another
    for title in ["one", "two", "three"] {
        dance.tell(&station(&folder, title));
        assert!(next_load(&mut dance, 0.5).is_none(), "{title}");
    }
    // late enough, but none, or the same as before the gap
    assert!(next_load(&mut dance, TITLE_APART).is_none());
    for title in ["", "three"] {
        dance.tell(&station(&folder, title));
        assert!(
            next_load(&mut dance, 1.0).is_none(),
            "nothing new: {title:?}"
        );
    }
    dance.tell(&station(&folder, "four"));
    next_load(&mut dance, 1.0).expect("the next title");
}

/// A collection deleted and fetched again lies at the same path.
#[test]
fn a_folder_that_comes_back_is_looked_through_again() {
    let folder = folder(3);
    let told = told(&folder, true);
    fs::remove_dir_all(folder.path()).unwrap();
    let mut dance = Dance::new(1);
    dance.tell(&told);
    assert!(next_load(&mut dance, 1.0).is_none());

    fs::create_dir(folder.path()).unwrap();
    fs::write(folder.path().join("back.milk"), "zoom=1\n").unwrap();
    let told = Told { stocked: 1, ..told };
    dance.tell(&told);
    next_load(&mut dance, 1.0).expect("the preset that is there now");
}
