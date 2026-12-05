use super::*;

use crate::follow::Follow;
use crate::testkit::{
    DEVICE, Heard, STROKER, STROKER_NAME, VIBRATOR, dead_port, serve, serve_with,
};
use std::sync::mpsc::Receiver;

const WINDOW_GAP: Duration = Duration::from_millis(23);
const PATIENCE: Duration = Duration::from_secs(5);

fn beating() -> Levels {
    Levels {
        level: 0.3,
        low: 0.3,
        beat: true,
        ..Levels::SILENT
    }
}

fn following_beats() -> Prefs {
    let mut prefs = Prefs::default();
    prefs.follow = Follow::Beat;
    prefs
}

fn url(port: u16) -> String {
    format!("ws://127.0.0.1:{port}")
}

/// Feeds beats until the server hears a message of `kind`; its body.
fn feed_until(haptik: &Haptik, rx: &Receiver<Heard>, kind: &str) -> Heard {
    let deadline = Instant::now() + PATIENCE;
    while Instant::now() < deadline {
        haptik.feed(&[beating()]);
        while let Ok(heard) = rx.recv_timeout(WINDOW_GAP) {
            if heard.0 == kind {
                return heard;
            }
        }
    }
    panic!("no {kind} within {PATIENCE:?}");
}

/// Waits until `check` holds for the devices.
fn wait_for(haptik: &Haptik, check: impl Fn(&[Device]) -> bool) -> Vec<Device> {
    let deadline = Instant::now() + PATIENCE;
    while Instant::now() < deadline {
        let devices = haptik.devices();
        if check(&devices) {
            return devices;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    panic!("the devices never matched: {:?}", haptik.devices());
}

#[test]
fn beats_become_a_vibrate_command_and_halt_stops() {
    let (port, rx) = serve();
    let mut prefs = following_beats();
    prefs.master = 0.5;
    let haptik = Haptik::start(&url(port), prefs).unwrap();

    let (_, body) = feed_until(&haptik, &rx, "ScalarCmd");
    assert_eq!(body["DeviceIndex"], 0);
    assert_eq!(body["Scalars"][0]["ActuatorType"], "Vibrate");
    let scalar = body["Scalars"][0]["Scalar"].as_f64().unwrap();
    assert!(scalar > 0.0 && scalar <= 0.5, "{scalar}");
    assert_eq!(haptik.status(), Status::Connected);

    haptik.halt();
    feed_until_stop(&rx);
}

#[test]
fn levels_fed_after_halt_do_not_restart_the_devices() {
    // The player's last levels arrive after a pause: the device must stay still.
    let (port, rx) = serve();
    let haptik = Haptik::start(&url(port), following_beats()).unwrap();
    feed_until(&haptik, &rx, "ScalarCmd");
    haptik.halt();
    feed_until_stop(&rx);

    let deadline = Instant::now() + Duration::from_millis(500);
    while Instant::now() < deadline {
        haptik.feed(&[beating()]);
        if let Ok((kind, body)) = rx.recv_timeout(WINDOW_GAP) {
            let moving = kind == "ScalarCmd" && body["Scalars"][0]["Scalar"].as_f64() != Some(0.0);
            assert!(!moving, "driven after halt: {body}");
        }
    }

    haptik.go();
    feed_until(&haptik, &rx, "ScalarCmd");
}

/// The server hears a StopAllDevices, whatever else came before.
fn feed_until_stop(rx: &Receiver<Heard>) {
    while let Ok((kind, _)) = rx.recv_timeout(PATIENCE) {
        if kind == "StopAllDevices" {
            return;
        }
    }
    panic!("no StopAllDevices");
}

#[test]
fn dropping_stops_the_devices_and_joins() {
    let (port, rx) = serve();
    let haptik = Haptik::start(&url(port), following_beats()).unwrap();
    feed_until(&haptik, &rx, "ScalarCmd");

    drop(haptik);
    feed_until_stop(&rx);
}

#[test]
fn a_bad_address_is_refused() {
    for url in ["", "http://127.0.0.1:12345", "ws://", "ws://host:nope"] {
        assert!(Haptik::start(url, Prefs::default()).is_err(), "{url}");
    }
}

#[test]
fn an_unreachable_server_shows_why_and_when_it_retries() {
    let haptik = Haptik::start(&url(dead_port()), Prefs::default()).unwrap();
    let deadline = Instant::now() + PATIENCE;
    while Instant::now() < deadline {
        if let Status::Disconnected { why, retry_in } = haptik.status() {
            assert!(!why.is_empty());
            assert!(retry_in > Duration::ZERO);
            assert!(haptik.devices().is_empty());
            return;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    panic!("still {:?}", haptik.status());
}

#[test]
fn devices_list_their_abilities_prefs_and_step() {
    let (port, rx) = serve_with(&[DEVICE, STROKER]);
    let haptik = Haptik::start(&url(port), following_beats()).unwrap();

    let devices = wait_for(&haptik, |devices| devices.len() == 2);
    assert_eq!(devices[0].name, VIBRATOR);
    assert_eq!(devices[0].abilities, [Ability::Vibrate, Ability::Oscillate]);
    assert_eq!(devices[0].prefs, DevicePrefs::default());
    assert_eq!(devices[1].name, STROKER_NAME);
    assert_eq!(devices[1].abilities, [Ability::Linear]);

    feed_until(&haptik, &rx, "ScalarCmd");
    wait_for(&haptik, |devices| devices[0].now > 0.0);
}

#[test]
fn feeding_never_holds_more_than_the_cap() {
    let haptik = Haptik::start(&url(dead_port()), Prefs::default()).unwrap();
    let windows = vec![beating(); MAX_PENDING * 2];
    haptik.feed(&windows);
    assert!(lock(&haptik.shared).pending.len() <= MAX_PENDING);
}

#[test]
fn new_prefs_reach_the_running_connection_held_to_range() {
    let (port, _rx) = serve();
    let haptik = Haptik::start(&url(port), Prefs::default()).unwrap();
    let mut prefs = following_beats();
    prefs.master = 7.0;

    haptik.set_prefs(prefs);

    assert_eq!(haptik.prefs().master, 1.0);
    assert_eq!(haptik.prefs().follow, following_beats().follow);
}
