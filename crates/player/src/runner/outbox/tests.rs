//! The outbox against a slow server, a closed player and a folder that takes no writes.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::sleep;
use std::time::Duration;

use super::*;
use crate::library::report_tests::{Replies, fake};
use crate::pool::Lane;
use crate::settings::Settings;

const OK: &str = r#"{"subsonic-response":{"status":"ok"}}"#;
/// Another play in the list, so that a missing one counts as proof.
const OTHER: &str = r#"[{"mediaFileId":"b","submissionTime":50}]"#;
/// Longer than closing and opening a player takes.
const SLOW: Duration = Duration::from_millis(600);
const SOON: Duration = Duration::from_millis(100);
const READ_ONLY: u32 = 0o500;
const WRITABLE: u32 = 0o700;

const OWN: &str = r#"[{"mediaFileId":"a","submissionTime":100}]"#;

/// A server that takes `SLOW` to count a play, which its list shows only then.
fn slow() -> Replies {
    let counted = Arc::new(AtomicBool::new(false));
    Arc::new(move |path: &str| {
        if path.starts_with("/auth/") {
            return (200, r#"{"token":"t"}"#);
        }
        if path.starts_with("/api/scrobble") {
            let has = counted.load(Ordering::SeqCst);
            return (200, if has { OWN } else { OTHER });
        }
        if path.ends_with("/scrobble") {
            sleep(SLOW);
            counted.store(true, Ordering::SeqCst);
        }
        (200, OK)
    })
}

fn settings(url: &str) -> SettingsCell {
    let mut settings = Settings::default();
    settings.navidrome.plain_login_plays = url.to_string();

    SettingsCell::new(settings)
}

fn sends(asked: &std::sync::Mutex<Vec<String>>) -> usize {
    let asked = asked.lock().unwrap();
    asked.iter().filter(|p| p.ends_with("/scrobble")).count()
}

fn run(mail: &mut Mail, pool: &Pool, settings: &SettingsCell) {
    for _ in 0..10 {
        mail.tick(pool, settings);
        sleep(SOON);
    }
}

#[test]
fn a_player_opened_anew_does_not_overtake_the_one_closed() {
    let (library, asked, url, _dir) = fake(slow());
    let settings = settings(&url);
    let (old_pool, new_pool) = (Pool::new(Lane::Downloads), Pool::new(Lane::Downloads));
    let mut old = Mail::new(library.clone());
    old.counted("a".into(), 100);
    old.tick(&old_pool, &settings);
    sleep(SOON);
    drop(old);

    let mut new = Mail::new(library);
    run(&mut new, &new_pool, &settings);

    assert_eq!(sends(&asked), 1);
}

#[test]
fn a_job_of_a_closed_player_sends_nothing() {
    let (library, asked, url, _dir) = fake(slow());
    let settings = settings(&url);
    let pool = Pool::new(Lane::Downloads);
    let (release, hold) = crossbeam_channel::unbounded::<()>();
    for _ in 0..Lane::Downloads.threads() {
        let hold = hold.clone();
        pool.run(move || {
            let _ = hold.recv();
        });
    }
    let mut old = Mail::new(library);
    old.counted("a".into(), 100);
    old.tick(&pool, &settings);
    drop(old);

    drop(release);
    sleep(SLOW * 2);

    assert_eq!(sends(&asked), 0);
}

/// Sent but not struck off, it would be sent again at each start. A song just heard goes out
/// all the same, once.
#[test]
fn what_cannot_be_written_down_is_not_sent_again() {
    let (library, asked, url, dir) = fake(slow());
    let settings = settings(&url);
    let pool = Pool::new(Lane::Downloads);
    Mail::new(library.clone()).counted("old".into(), 100);
    let mode = |mode| fs::set_permissions(dir.path(), fs::Permissions::from_mode(mode)).unwrap();
    mode(READ_ONLY);

    let mut mail = Mail::new(library.clone());
    run(&mut mail, &pool, &settings);
    let of_old = sends(&asked);
    mail.counted("new".into(), 200);
    run(&mut mail, &pool, &settings);
    drop(mail);
    run(&mut Mail::new(library), &pool, &settings);
    let all = sends(&asked);
    mode(WRITABLE);

    assert_eq!((of_old, all), (0, 1));
}

/// Without an answer the outbox would wait for this try for good.
#[test]
fn a_try_that_panics_is_reported_all_the_same() {
    let pool = Pool::new(Lane::Downloads);
    let (news, heard) = crossbeam_channel::unbounded();

    pool.run(move || report(&news, || panic!("in the middle of sending")));

    let told = heard.recv_timeout(SLOW);
    assert!(matches!(told, Ok(News::Tried(Outcome::Away))));
}
