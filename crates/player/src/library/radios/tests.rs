use std::fs::File;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::SystemTime;

use klang_radiobrowser::Error as Fetched;

use super::*;

const WEEK_AND_MORE: Duration = Duration::from_secs(8 * 24 * 60 * 60);

fn list(id: &str) -> Vec<Record> {
    let yaml = format!(
        "- {{id: {id}, name: N, url: 'https://radio.invalid/{id}', homepage: '', country: DE, \
         state: '', at: null, tags: '', codec: MP3, bitrate: 128, clicks: 1, hls: false}}"
    );

    serde_norway::from_str(&yaml).unwrap()
}

/// Radios over `file` that answer `answer`, and how often they were asked.
fn radios(
    file: &std::path::Path,
    answer: Result<Vec<Record>, Fetched>,
) -> (Radios, Arc<AtomicUsize>) {
    let asked = Arc::new(AtomicUsize::new(0));
    let count = asked.clone();
    let fetch = move || {
        count.fetch_add(1, Ordering::SeqCst);
        answer.clone()
    };

    (Radios::new(Box::new(fetch), file.to_path_buf()), asked)
}

fn age(file: &std::path::Path) {
    let file = File::options().write(true).open(file).unwrap();
    file.set_modified(SystemTime::now() - WEEK_AND_MORE)
        .unwrap();
}

#[test]
fn a_young_list_is_not_asked_for_again() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join(RADIOS_FILE);
    let (first, _) = radios(&file, Ok(list("a")));
    assert_eq!(first.records().unwrap(), list("a"));

    let (second, asked) = radios(&file, Ok(list("b")));
    assert_eq!(second.records().unwrap(), list("a"));
    assert_eq!(asked.load(Ordering::SeqCst), 0);
}

#[test]
fn an_old_list_is_renewed_and_stands_when_that_fails() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join(RADIOS_FILE);
    radios(&file, Ok(list("a"))).0.records().unwrap();

    age(&file);
    let (down, asked) = radios(&file, Err(Fetched::Unreachable));
    assert_eq!(down.records().unwrap(), list("a"));
    assert_eq!(asked.load(Ordering::SeqCst), 1);

    // A day later.
    age(&file.with_extension("failed"));
    let (up, _) = radios(&file, Ok(list("b")));
    assert_eq!(up.records().unwrap(), list("b"));
}

#[test]
fn the_kept_file_is_yaml() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join(RADIOS_FILE);
    radios(&file, Ok(list("a"))).0.records().unwrap();

    let text = std::fs::read_to_string(&file).unwrap();
    let back: Vec<Record> = serde_norway::from_str(&text).unwrap();
    assert_eq!(back, list("a"));
}

#[test]
fn a_broken_file_is_asked_for_anew() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join(RADIOS_FILE);
    std::fs::write(&file, "- {id: ").unwrap();
    assert_eq!(radios(&file, Ok(list("a"))).0.records().unwrap(), list("a"));
}

#[test]
fn without_a_list_the_failure_is_told() {
    let dir = tempfile::tempdir().unwrap();
    let (down, _) = radios(&dir.path().join(RADIOS_FILE), Err(Fetched::TimedOut));
    assert!(matches!(down.records(), Err(Error::Radio(_))));
}

#[test]
fn nothing_is_asked_without_the_yes() {
    let dir = tempfile::tempdir().unwrap();
    let library = crate::Library::open(
        &crate::Settings::default(),
        dir.path(),
        dir.path().join("h"),
    )
    .unwrap();
    assert_eq!(
        library
            .radio_directory(&crate::Settings::default())
            .map(|_| ()),
        Err(Error::RadioNotAllowed)
    );
    assert!(!dir.path().join(RADIOS_FILE).exists());
}

#[cfg(feature = "demo")]
#[test]
fn the_demo_has_radios_of_its_own() {
    let dir = tempfile::tempdir().unwrap();
    let world = std::path::Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../demo/world.json"
    ));
    let library = crate::Library::demo(world, dir.path()).unwrap();
    let mut yes = crate::Settings::default();
    yes.radio_browser = true;

    let directory = library.radio_directory(&yes).unwrap();
    assert_eq!(directory.stations.len(), crate::demo::radios().len());
    assert!(
        directory
            .stations
            .iter()
            .all(|s| s.url.starts_with("http://radio.invalid/"))
    );
}

#[test]
fn a_failed_renewal_waits_a_day() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join(RADIOS_FILE);
    radios(&file, Ok(list("a"))).0.records().unwrap();
    age(&file);

    let (down, asked) = radios(&file, Err(Fetched::Unreachable));
    for _ in 0..5 {
        assert_eq!(down.records().unwrap(), list("a"));
    }
    assert_eq!(asked.load(Ordering::SeqCst), 1);
    // Nor after a restart.
    let (again, asked) = radios(&file, Ok(list("b")));
    assert_eq!(again.records().unwrap(), list("a"));
    assert_eq!(asked.load(Ordering::SeqCst), 0);
}

#[test]
fn a_list_that_cannot_be_kept_is_not_asked_for_again() {
    let dir = tempfile::tempdir().unwrap();
    let nowhere = dir
        .path()
        .join("no-such-folder")
        .join("x")
        .join(RADIOS_FILE);
    std::fs::write(dir.path().join("no-such-folder"), "a file, not a folder").unwrap();
    let (radios, asked) = radios(&nowhere, Ok(list("a")));

    assert_eq!(radios.records().unwrap(), list("a"));
    assert_eq!(radios.records().unwrap(), list("a"));
    assert_eq!(asked.load(Ordering::SeqCst), 1);
}

#[test]
fn a_tiny_answer_does_not_replace_the_list() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join(RADIOS_FILE);
    let full: Vec<Record> = ["a", "b", "c", "d"]
        .iter()
        .flat_map(|id| list(id))
        .collect();
    radios(&file, Ok(full.clone())).0.records().unwrap();
    age(&file);

    assert_eq!(radios(&file, Ok(list("z"))).0.records().unwrap(), full);
}
