use super::*;
#[cfg(feature = "demo")]
use std::os::unix::fs::OpenOptionsExt;
#[cfg(feature = "demo")]
use std::sync::Arc;
#[cfg(feature = "demo")]
use std::time::Duration;

#[test]
fn a_cover_id_cannot_leave_its_folder() {
    for id in [
        "../../etc/passwd",
        "..",
        "a/b",
        "a\\b",
        ".hidden",
        "",
        "a\0b",
    ] {
        let key = cover_key(id, 300);
        assert!(!key.contains(['/', '\\', '.', '\0']), "{id:?} -> {key}");
        let dir = Path::new("/cache/covers");
        let path = dir.join(format!("{key}.{COVER_SUFFIX}"));
        assert_eq!(path.parent(), Some(dir), "{id:?} -> {path:?}");
    }
}

/// Id and ending both come from the server: neither leaves the folder.
#[test]
fn a_song_cannot_leave_its_folder() {
    let opus = Delivery::Transcoded {
        codec: klang_navidrome::Codec::Opus,
        max_kbps: 128,
    };
    let songs = [
        ("../../etc/x", "flac"),
        ("a/b", "flac"),
        ("..", "flac"),
        ("", "/../../x"),
        ("a", "flac/../../x"),
        ("a", "../x"),
    ];
    let dir = Path::new("/cache/audio");
    for (id, suffix) in songs {
        for delivery in [Delivery::Original, opus] {
            let (key, ending) = file_name(id, suffix, delivery);
            let name = format!("{key}.{ending}");
            let inside = !name.contains(['/', '\\']) && dir.join(&name).parent() == Some(dir);
            assert!(inside, "{id:?} {suffix:?} -> {name}");
        }
    }
}

#[test]
fn a_transcode_has_its_own_key_and_ending() {
    let opus = Delivery::Transcoded {
        codec: klang_navidrome::Codec::Opus,
        max_kbps: 128,
    };
    let mp3 = Delivery::Transcoded {
        codec: klang_navidrome::Codec::Mp3,
        max_kbps: 128,
    };
    let names = [
        file_name("a", "flac", Delivery::Original),
        file_name("a", "flac", opus),
        file_name("a", "flac", mp3),
        file_name(
            "a",
            "flac",
            Delivery::Transcoded {
                codec: klang_navidrome::Codec::Opus,
                max_kbps: 192,
            },
        ),
    ];
    for (index, name) in names.iter().enumerate() {
        assert!(!names[..index].contains(name), "{name:?} twice");
    }
    assert_eq!(names[0], ("a".to_string(), "flac".to_string()));
}

/// After a switch of the delivery, fetching a song gives a file of the new kind, not the
/// one fetched before.
#[cfg(feature = "demo")]
#[test]
fn switching_does_not_serve_the_other_kinds_file() {
    let world = Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../demo/world.json"
    ));
    let dir = tempfile::tempdir().unwrap();
    let library = Library::demo(world, dir.path()).unwrap();
    let song = library.random(1).unwrap().remove(0);

    let original = library.fetch(&song).unwrap();
    library.set_delivery(Delivery::Transcoded {
        codec: klang_navidrome::Codec::Opus,
        max_kbps: 128,
    });
    let opus = library.fetch(&song).unwrap();

    assert_ne!(original, opus);
    assert_eq!(opus.extension().and_then(|e| e.to_str()), Some("opus"));
}

/// A song is looked up and dropped under the key it was fetched with, not under the
/// delivery set since.
#[cfg(feature = "demo")]
#[test]
fn a_fetched_song_keeps_its_key_over_a_switch() {
    let world = Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../demo/world.json"
    ));
    let dir = tempfile::tempdir().unwrap();
    let library = Library::demo(world, dir.path()).unwrap();
    let song = library.random(1).unwrap().remove(0);

    let original = library.fetch(&song).unwrap();
    library.set_delivery(Delivery::Transcoded {
        codec: klang_navidrome::Codec::Opus,
        max_kbps: 128,
    });
    let found = library.wait_whole(&song);
    library.forget(&song.id);
    let gone = !original.exists();

    assert_eq!(found, Some(original));
    assert!(gone, "forget removed the file that was fetched");
}

#[test]
fn different_ids_and_sizes_have_different_names() {
    let keys = [
        cover_key("a-1", 5),
        cover_key("a", 15),
        cover_key("a%2F", 5),
        cover_key("a/", 5),
        cover_key("a-1", 50),
    ];
    let mut sorted = keys.to_vec();
    sorted.sort();
    sorted.dedup();
    assert_eq!(sorted.len(), keys.len(), "{keys:?}");
}

/// Eight askers of one cover get one file; the cover of another size is another file.
#[cfg(feature = "demo")]
#[test]
fn a_cover_is_made_once_per_size() {
    let world = Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../demo/world.json"
    ));
    let dir = tempfile::tempdir().unwrap();
    let library = Library::demo(world, dir.path()).unwrap();

    let paths: Vec<PathBuf> = std::thread::scope(|scope| {
        let asks: Vec<_> = (0..8)
            .map(|_| scope.spawn(|| library.cover("harbour-lights", 64).unwrap()))
            .collect();
        asks.into_iter().map(|ask| ask.join().unwrap()).collect()
    });
    let other = library.cover("harbour-lights", 128).unwrap();
    let missing = library.cover("../nope", 64);
    let files = std::fs::read_dir(dir.path().join("covers"))
        .unwrap()
        .count();

    assert!(paths.iter().all(|path| *path == paths[0]));
    assert_ne!(other, paths[0]);
    assert!(missing.is_err());
    assert_eq!(files, 2, "one file per size, no part files left");
}

/// The demo's song has a waveform; the second ask is answered from disk alone.
#[cfg(feature = "demo")]
#[test]
fn a_waveform_is_kept_after_the_first_ask() {
    let world = Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../demo/world.json"
    ));
    let dir = tempfile::tempdir().unwrap();
    let library = Library::demo(world, dir.path()).unwrap();
    let song = library.search("", 1).unwrap().songs.remove(0);

    let first = library.waveform(&song).unwrap();
    library.forget(&song.id);
    let again = library.waveform(&song).unwrap();
    let files = std::fs::read_dir(dir.path().join("waves-1"))
        .unwrap()
        .count();

    assert_eq!(first.len(), waveform::POINTS);
    assert!(first.iter().all(|p| (0.0..=1.0).contains(p)));
    assert_eq!(first, again, "from the kept file, the audio being gone");
    assert_eq!(files, 1);
}

/// One decoding keeps both waveforms: the fine one is there without the audio.
#[cfg(feature = "demo")]
#[test]
fn a_waveform_keeps_the_fine_one_too() {
    let world = Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../demo/world.json"
    ));
    let dir = tempfile::tempdir().unwrap();
    let library = Library::demo(world, dir.path()).unwrap();
    let song = library.search("", 1).unwrap().songs.remove(0);

    library.waveform(&song).unwrap();
    library.forget(&song.id);
    let fine = library.fine_wave(&song).unwrap().expect("a fine waveform");
    let files = std::fs::read_dir(dir.path().join("bands-1"))
        .unwrap()
        .count();

    let seconds = fine.low.len() as u32 / fine.rate;
    assert!(seconds.abs_diff(song.duration_s) <= 1, "{seconds}");
    assert_eq!(files, 1);
}

#[cfg(feature = "demo")]
fn demo_library(dir: &Path) -> Library {
    let world = Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../demo/world.json"
    ));
    Library::demo(world, dir).unwrap()
}

/// How many fine waveforms are kept.
#[cfg(feature = "demo")]
fn fine_kept(dir: &Path) -> usize {
    std::fs::read_dir(dir.join("bands-1")).unwrap().count()
}

/// `O_NONBLOCK` of Linux.
#[cfg(feature = "demo")]
const NONBLOCKING: i32 = 0o4000;

/// Another song's decoding, however long it takes, holds up no other song's waveform.
#[cfg(feature = "demo")]
#[test]
fn a_waveform_does_not_wait_for_another_songs() {
    const SOON: Duration = Duration::from_secs(30);
    let dir = tempfile::tempdir().unwrap();
    let library = Arc::new(demo_library(dir.path()));
    let mut songs = library.search("", 2).unwrap().songs;
    let (stuck, other) = (songs.remove(0), songs.remove(0));
    // Its file is a pipe without a writer: opening it to decode waits until one comes.
    let (key, suffix) = file_name(&stuck.id, &stuck.suffix, library.note_fetch(&stuck.id));
    let pipe = dir.path().join("audio").join(format!("{key}.{suffix}"));
    let made = std::process::Command::new("mkfifo").arg(&pipe).status();
    assert!(made.unwrap().success());
    // A reader that does not wait, so the cache can touch the file.
    let _reader = std::fs::File::options()
        .read(true)
        .custom_flags(NONBLOCKING)
        .open(&pipe)
        .unwrap();

    let first = library.clone();
    let waits = std::thread::spawn(move || first.waveform(&stuck));
    std::thread::sleep(Duration::from_secs(1));
    assert!(!waits.is_finished(), "the first one is not held");
    let (done, came) = std::sync::mpsc::channel();
    let second = library.clone();
    std::thread::spawn(move || done.send(second.waveform(&other).is_ok()));
    let came = came.recv_timeout(SOON);
    // A writer that comes and goes: the first one reads its end.
    drop(std::fs::File::options().write(true).open(&pipe).unwrap());
    let _ = waits.join();

    assert_eq!(came, Ok(true), "it waited for the other song");
}

/// Who never opens the display that shows them fills no folder with them.
#[cfg(feature = "demo")]
#[test]
fn fine_waveforms_are_kept_only_once_asked_for() {
    let dir = tempfile::tempdir().unwrap();
    let library = demo_library(dir.path());
    let song = library.search("", 1).unwrap().songs.remove(0);

    library.waveform(&song).unwrap();
    assert_eq!(fine_kept(dir.path()), 0);
    library.fine_wave(&song).unwrap().expect("a fine waveform");
    assert_eq!(fine_kept(dir.path()), 1);
}

/// Trimming takes the oldest: one shown again is not among them.
#[cfg(feature = "demo")]
#[test]
fn a_fine_waveform_read_again_counts_as_used() {
    let dir = tempfile::tempdir().unwrap();
    let library = demo_library(dir.path());
    let song = library.search("", 1).unwrap().songs.remove(0);
    library.fine_wave(&song).unwrap().expect("a fine waveform");
    let kept = std::fs::read_dir(dir.path().join("bands-1")).unwrap();
    let kept = kept.flatten().next().unwrap().path();
    let long_ago = std::time::SystemTime::UNIX_EPOCH;
    let file = std::fs::File::options().append(true).open(&kept).unwrap();
    file.set_modified(long_ago).unwrap();

    library.fine_wave(&song).unwrap().expect("a fine waveform");

    let used = std::fs::metadata(&kept).unwrap().modified().unwrap();
    assert!(used > long_ago);
}

#[cfg(feature = "demo")]
#[test]
fn the_oldest_fine_waveforms_make_room() {
    let dir = tempfile::tempdir().unwrap();
    let library = demo_library(dir.path());
    let song = library.search("", 1).unwrap().songs.remove(0);
    // Sparse: over the limit on paper only.
    let old = dir.path().join("bands-1").join("old.yaml");
    let file = std::fs::File::create(&old).unwrap();
    file.set_len(200 * 1024 * 1024).unwrap();
    file.set_modified(std::time::SystemTime::UNIX_EPOCH)
        .unwrap();

    library.fine_wave(&song).unwrap().expect("a fine waveform");

    assert!(!old.exists());
    assert_eq!(fine_kept(dir.path()), 1);
}

/// The demo's made music has bars; the second ask is answered from disk alone.
#[cfg(feature = "demo")]
#[test]
fn a_grid_is_kept_after_the_first_ask() {
    let world = Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../demo/world.json"
    ));
    let dir = tempfile::tempdir().unwrap();
    let library = Library::demo(world, dir.path()).unwrap();
    let song = library.search("Friday, Elbe", 1).unwrap().songs.remove(0);

    let first = library.grid(&song).unwrap().expect("a grid");
    library.forget(&song.id);
    let again = library.grid(&song).unwrap();
    let files = std::fs::read_dir(dir.path().join(format!("grids-{}", crate::grid::VERSION)))
        .unwrap()
        .count();

    let bar = 240. / f64::from(song.bpm.unwrap());
    let bars = f64::from(song.duration_s) / bar;
    assert!(
        (first.downbeats.len() as f64 - bars).abs() <= 2.,
        "{} bars of {bars:.1}",
        first.downbeats.len()
    );
    assert_eq!(
        Some(first),
        again,
        "from the kept file, the audio being gone"
    );
    assert_eq!(files, 1);
}

/// The bars of a whole song go by its tempo tag too: a wrong one gets none.
#[cfg(feature = "demo")]
#[test]
fn a_grid_goes_by_the_songs_tempo_tag() {
    let world = Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../demo/world.json"
    ));
    for (tag, told) in [(1.0, true), (1.1, false)] {
        // A library of its own each: what one found is kept.
        let dir = tempfile::tempdir().unwrap();
        let library = Library::demo(world, dir.path()).unwrap();
        let mut song = library.search("Friday, Elbe", 1).unwrap().songs.remove(0);
        let bpm = f64::from(song.bpm.expect("a tempo tag"));
        song.bpm = Some((bpm * tag).round() as _);

        assert_eq!(library.grid(&song).unwrap().is_some(), told, "{tag}");
    }
}

/// What an analysis without a version left is of no use to this one.
#[cfg(feature = "demo")]
#[test]
fn analyses_without_a_version_are_removed() {
    let world = Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../demo/world.json"
    ));
    let dir = tempfile::tempdir().unwrap();
    for old in ["waves", "grids"] {
        std::fs::create_dir(dir.path().join(old)).unwrap();
        std::fs::write(dir.path().join(old).join("s.yaml"), "- 0.1\n").unwrap();
    }
    let _library = Library::demo(world, dir.path()).unwrap();

    for old in ["waves", "grids"] {
        assert!(!dir.path().join(old).exists(), "{old}");
    }
}

/// The kept station list carries its version in its name, as the analyses do.
#[cfg(feature = "demo")]
#[test]
fn a_station_list_without_a_version_is_removed() {
    let world = Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../demo/world.json"
    ));
    let dir = tempfile::tempdir().unwrap();
    for old in ["radios.yaml", "radios.failed"] {
        std::fs::write(dir.path().join(old), "[]").unwrap();
    }
    let _library = Library::demo(world, dir.path()).unwrap();

    for old in ["radios.yaml", "radios.failed"] {
        assert!(!dir.path().join(old).exists(), "{old}");
    }
}

/// "On this day": one entry per span with something heard, the others left out.
#[cfg(feature = "demo")]
#[test]
fn on_days_leaves_out_the_silent_ones() {
    let dir = tempfile::tempdir().unwrap();
    let world = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../demo/world.json");
    let library = Library::demo(&world, dir.path()).unwrap();
    let past = library.listens().unwrap();
    let at = past.iter().find_map(|listen| listen.at).unwrap();

    let silent = (at - 1_000_000_000, at - 999_999_000);
    let days = library
        .on_days(&[silent, (at, at + 1)], 3, &|| true)
        .unwrap()
        .0;

    assert_eq!(days.len(), 1);
    assert_eq!((days[0].from, days[0].albums.len()), (at, 1));
}
