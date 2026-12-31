use std::fs::File;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, SystemTime};

use klang_opra::Headphone;

use super::super::renewed::Refused;
use super::*;

const YES: fn() -> bool = || true;
const MONTH_AND_MORE: Duration = Duration::from_secs(32 * 24 * 60 * 60);
const KEPT: &str = "headphones-1.yaml";

fn list(names: &[(&str, &str)]) -> Vec<Headphone> {
    let one = |(vendor, model): &(&str, &str)| Headphone {
        id: format!("{vendor}::{model}"),
        vendor: vendor.to_string(),
        model: model.to_string(),
        profiles: Vec::new(),
    };

    names.iter().map(one).collect()
}

fn made_up() -> Vec<Headphone> {
    list(&[
        ("Example Audio", "Studio 400"),
        ("Nordklang", "Fjord HD 70"),
        ("Nordklang", "WH-900"),
    ])
}

/// Over `file`, answering `answer`, and how often it was asked.
fn headphones(
    file: &std::path::Path,
    answer: Result<Vec<Headphone>, Refused>,
) -> (Headphones, Arc<AtomicUsize>) {
    let asked = Arc::new(AtomicUsize::new(0));
    let count = asked.clone();
    let fetch = move |_: &dyn Fn() -> bool| {
        count.fetch_add(1, Ordering::SeqCst);
        answer.clone()
    };

    (Headphones::new(Box::new(fetch), file.to_path_buf()), asked)
}

fn models(found: Result<Vec<Headphone>, Error>) -> Vec<String> {
    found.unwrap().into_iter().map(|one| one.model).collect()
}

fn age(file: &std::path::Path) {
    let file = File::options().write(true).open(file).unwrap();
    file.set_modified(SystemTime::now() - MONTH_AND_MORE)
        .unwrap();
}

#[test]
fn a_search_fits_vendor_and_model_with_typos_and_half_words() {
    let dir = tempfile::tempdir().unwrap();
    let (list, asked) = headphones(&dir.path().join(KEPT), Ok(made_up()));
    let find = |text| models(list.find(text, 10, &YES));

    assert_eq!(find("studio"), ["Studio 400"]);
    assert_eq!(find("nordklang fjrod"), ["Fjord HD 70"]);
    assert_eq!(find("hd70"), ["Fjord HD 70"]);
    assert_eq!(find("wh900"), ["WH-900"]);
    assert_eq!(find("nordklang").len(), 2);
    assert_eq!(list.find("nordklang", 1, &YES).unwrap().len(), 1);
    assert!(find("zebra").is_empty());
    assert!(find("").is_empty());
    // Once, however much is typed.
    assert_eq!(asked.load(Ordering::SeqCst), 1);
}

#[test]
fn without_the_yes_nothing_is_asked_or_found() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join(KEPT);
    let (list, asked) = headphones(&file, Ok(made_up()));

    let answer = list.find("studio", 10, &|| false);
    assert_eq!(answer, Err(Error::HeadphonesNotAllowed));
    assert_eq!(asked.load(Ordering::SeqCst), 0);
    assert!(!file.exists());
}

#[test]
fn a_young_list_is_not_loaded_again_and_an_old_one_is_renewed() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join(KEPT);
    headphones(&file, Ok(made_up()))
        .0
        .find("", 1, &YES)
        .unwrap();

    let new = list(&[("Example Audio", "Studio 500"), ("Example Audio", "Buds")]);
    let (young, asked) = headphones(&file, Ok(new.clone()));
    assert_eq!(models(young.find("studio", 10, &YES)), ["Studio 400"]);
    assert_eq!(asked.load(Ordering::SeqCst), 0);

    age(&file);
    let (old, asked) = headphones(&file, Ok(new));
    assert_eq!(models(old.find("studio", 10, &YES)), ["Studio 500"]);
    assert_eq!(asked.load(Ordering::SeqCst), 1);
}

#[test]
fn without_the_network_the_old_list_stands() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join(KEPT);
    headphones(&file, Ok(made_up()))
        .0
        .find("", 1, &YES)
        .unwrap();
    age(&file);

    let down = Err(Refused::Why("OPRA did not answer".into()));
    let (list, _) = headphones(&file, down.clone());
    assert_eq!(models(list.find("studio", 10, &YES)), ["Studio 400"]);

    let other = tempfile::tempdir().unwrap();
    let (none, _) = headphones(&other.path().join(KEPT), down);
    let answer = none.find("studio", 10, &YES);
    assert_eq!(answer, Err(Error::Headphones("OPRA did not answer".into())));
}

#[test]
fn the_no_removes_the_list_from_the_disk_and_from_memory() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join(KEPT);
    let (list, asked) = headphones(&file, Ok(made_up()));
    list.find("", 1, &YES).unwrap();
    assert!(file.exists());

    list.forget();
    assert!(!file.exists());
    list.find("", 1, &YES).unwrap();
    assert_eq!(asked.load(Ordering::SeqCst), 2);
}

/// The yes may be taken back while the list is on its way.
#[test]
fn a_list_that_arrives_after_the_no_is_not_kept() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join(KEPT);
    let yes = Arc::new(std::sync::atomic::AtomicBool::new(true));
    let held = yes.clone();
    let fetch = move |_: &dyn Fn() -> bool| {
        held.store(false, Ordering::SeqCst);
        Ok(made_up())
    };
    let list = Headphones::new(Box::new(fetch), file.clone());

    let answer = list.find("studio", 10, &|| yes.load(Ordering::SeqCst));
    assert_eq!(answer, Err(Error::HeadphonesNotAllowed));
    assert!(!file.exists());
}

/// Every pause in the typing asks: who waited for a request that failed asks no second time.
#[test]
fn who_waited_for_a_failed_search_does_not_ask_again() {
    let dir = tempfile::tempdir().unwrap();
    let asked = Arc::new(AtomicUsize::new(0));
    let (answer, held) = std::sync::mpsc::channel::<()>();
    let (count, held) = (asked.clone(), std::sync::Mutex::new(held));
    let fetch = move |_: &dyn Fn() -> bool| {
        count.fetch_add(1, Ordering::SeqCst);
        let _ = held.lock().unwrap().recv();
        Err(Refused::Why("OPRA did not answer".into()))
    };
    let list = Headphones::new(Box::new(fetch), dir.path().join(KEPT));

    std::thread::scope(|scope| {
        let all = [(); 3].map(|()| {
            let ask = scope.spawn(|| list.find("studio", 10, &YES));
            // Time to reach the request, or the wait behind it.
            std::thread::sleep(Duration::from_millis(300));
            ask
        });
        drop(answer);
        for ask in all {
            assert!(matches!(ask.join().unwrap(), Err(Error::Headphones(_))));
        }
    });
    assert_eq!(asked.load(Ordering::SeqCst), 1);
}
