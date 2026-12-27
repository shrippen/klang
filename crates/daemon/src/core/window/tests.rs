use std::net::TcpListener;
use std::path::PathBuf;
use std::time::Duration;
#[cfg(feature = "demo")]
use std::time::Instant;

use klang_wire::Feed;
#[cfg(feature = "demo")]
use klang_wire::{Kind, What};

#[cfg(feature = "demo")]
use super::Reach;
use crate::core::{Core, Scratch};

#[cfg(feature = "demo")]
mod haptics;

/// Generous: a loaded machine.
const TIMEOUT: Duration = Duration::from_secs(60);

fn scratch(name: &str, library: Scratch) -> (Core, PathBuf) {
    let dir = std::env::temp_dir().join(format!("klang-window-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    (Core::scratch(&dir, library), dir)
}

/// A window that opens while the servers are still asked does not ask them again; the
/// settings page's button does.
#[test]
fn a_start_during_a_check_waits_for_it() {
    let hangs = TcpListener::bind("127.0.0.1:0").unwrap();
    let (mut core, dir) = scratch("checking", Scratch::Servers);
    let mut settings = core.settings.get();
    settings.navidrome.url = format!("http://{}", hangs.local_addr().unwrap());
    core.settings.set(settings);

    core.start();
    core.start();
    let after_two_starts = core.checks;
    core.connect();
    let _ = std::fs::remove_dir_all(dir);

    assert_eq!(after_two_starts, 1);
    assert_eq!(core.checks, 2);
}

/// Without a Navidrome there is nothing to keep: the next window asks again.
#[test]
fn a_start_asks_again_after_a_check_that_failed() {
    let (mut core, dir) = scratch("failed", Scratch::Servers);
    core.start();
    let checked = core.loads.1.recv_timeout(TIMEOUT).unwrap();
    core.take(checked);
    core.start();
    let _ = std::fs::remove_dir_all(dir);
    assert_eq!(core.checks, 2);
}

/// Polls until `done` says so.
#[cfg(feature = "demo")]
fn poll_until(core: &mut Core, mut done: impl FnMut(&Core, &[crate::core::Update]) -> bool) {
    let start = Instant::now();
    while start.elapsed() < TIMEOUT {
        let updates = core.poll();
        if done(core, &updates) {
            return;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    panic!("never");
}

#[cfg(feature = "demo")]
fn heard(core: &Core) -> Option<String> {
    let status = core.player.as_ref()?.status();
    status.song.map(|song| song.id)
}

/// Loads under way when the window leaves end without a word, also one that failed; what
/// they do is done all the same.
#[cfg(feature = "demo")]
#[test]
fn a_running_load_of_a_window_that_left_is_silent() {
    let (mut core, dir) = scratch("running", Scratch::Demo);
    core.start();
    core.poll();
    core.load_history();
    core.load_artist("no-such-artist");
    core.radio(What::Album, "harbour-lights");
    core.window_left();

    let mut told = Vec::new();
    for _ in 0..3 {
        let loaded = core.loads.1.recv_timeout(TIMEOUT).unwrap();
        told.extend(core.take(loaded));
    }
    poll_until(&mut core, |core, _| heard(core).is_some());
    let _ = std::fs::remove_dir_all(dir);
    assert_eq!(told, []);
}

/// What still waits for a server goes with its window: no music begins hours later, when one
/// answers.
#[cfg(feature = "demo")]
#[test]
fn a_radio_that_waits_is_forgotten_with_its_window() {
    let (mut core, dir) = scratch("waiting", Scratch::Demo);
    core.radio(What::Album, "harbour-lights");
    core.load_history();
    core.window_left();
    let waiting = core.book.take_waiting();
    let _ = std::fs::remove_dir_all(dir);
    assert!(waiting.is_empty(), "{} still wait", waiting.len());
}

/// The person must hear that a change to a playlist was lost, though its window is gone.
#[cfg(feature = "demo")]
#[test]
fn a_playlist_write_that_failed_is_told_without_its_window() {
    let (mut core, dir) = scratch("write", Scratch::Demo);
    let ticket = core.book.ticket(Kind::ToPlaylist);
    core.window_left();
    let told = core.take(crate::core::Arrived::Load(ticket, Err("full".into())));
    let _ = std::fs::remove_dir_all(dir);
    assert_eq!(told, [crate::core::Update::Trouble("full".into())]);
}

/// The next window may ask again for a picture that failed, and hears how it went.
#[cfg(feature = "demo")]
#[test]
fn a_failed_cover_is_asked_again_by_the_next_window() {
    use crate::core::Update;

    let (mut core, dir) = scratch("cover", Scratch::Demo);
    core.start();
    let report =
        |_: &Core, updates: &[Update]| updates.iter().any(|u| matches!(u, Update::Cover { .. }));
    core.cover("no-such-album", 64);
    // It fails after its window is gone, so nobody asked for it since.
    core.window_left();
    poll_until(&mut core, report);
    core.window_came();
    core.cover("no-such-album", 64);
    poll_until(&mut core, report);
    let _ = std::fs::remove_dir_all(dir);
}

/// What plays is not dropped for a connect, whatever the last check said.
#[cfg(feature = "demo")]
#[test]
fn a_start_leaves_a_song_heard_alone() {
    let (mut core, dir) = scratch("heard", Scratch::Demo);
    core.start();
    core.load_history();
    core.radio(What::Album, "harbour-lights");
    poll_until(&mut core, |core, _| heard(core).is_some());
    core.window_left();
    // As if the last check had found no Navidrome.
    core.reach = Reach::No;
    core.book.give_up("Navidrome is away");
    core.start();
    let told = core.poll();
    let _ = std::fs::remove_dir_all(dir);
    assert_eq!(core.checks, 1);
    let why = crate::core::Update::Trouble("Navidrome is away".into());
    assert!(told.contains(&why), "the new window is not told: {told:?}");
}

/// A display asks for the samples; its window takes that with it.
#[test]
fn samples_end_with_their_window() {
    let (mut core, dir) = scratch("samples", Scratch::Servers);
    core.send_wave(Feed::On);
    core.window_left();
    let left = core.wave;
    core.send_wave(Feed::On);
    core.window_came();
    let came = core.wave;
    let _ = std::fs::remove_dir_all(dir);
    assert_eq!((left, came), (Feed::Off, Feed::Off));
}
