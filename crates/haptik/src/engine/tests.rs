use super::*;

use crate::prefs::DevicePrefs;
use crate::testkit::{
    DEVICE, Heard, STROKER, STROKER_NAME, Scripted, StdConnect, Tap, VIBRATOR, dead_port, kinds,
    serve, serve_with,
};
use std::sync::mpsc::Receiver;

/// An engine following `follow` at `master` strength.
fn engine_for(port: u16, follow: Follow, master: f32) -> Engine<StdConnect> {
    let endpoint = Endpoint::parse(&format!("ws://127.0.0.1:{port}")).unwrap();
    let mut engine = Engine::new(StdConnect, endpoint);
    engine.prefs.master = master;
    engine.prefs.follow = follow;
    engine
}

/// Sets one device's values, as a player does.
fn set_device<C: Connect>(engine: &mut Engine<C>, key: &str, edit: impl FnOnce(&mut DevicePrefs)) {
    let mut device = engine.prefs.device(key);
    edit(&mut device);
    engine.prefs.set_device(key, device);
}

fn loud() -> [Sample; 1] {
    [Sample {
        level: 0.5,
        low: 0.5,
        beat: false,
    }]
}

fn beat() -> [Sample; 1] {
    [Sample {
        level: 0.0,
        low: 0.0,
        beat: true,
    }]
}

fn next(rx: &Receiver<Heard>) -> Heard {
    rx.recv_timeout(Duration::from_secs(5)).expect("a message")
}

#[test]
fn the_client_shakes_hands_follows_the_music_and_stops() {
    let (port, rx) = serve();
    let mut engine = engine_for(port, Follow::Level, 0.5);

    engine.audio(&loud());
    assert_eq!(next(&rx).0, "RequestServerInfo");
    assert_eq!(next(&rx).0, "StartScanning");
    assert_eq!(next(&rx).0, "RequestDeviceList");

    // The device list is read on a later call; then the command goes out.
    let mut command = None;
    for _ in 0..200 {
        engine.audio(&loud());
        if let Ok((kind, body)) = rx.recv_timeout(Duration::from_millis(20)) {
            command = Some((kind, body));
            break;
        }
    }
    let (kind, body) = command.expect("a ScalarCmd");
    assert_eq!(kind, "ScalarCmd");
    assert_eq!(body["DeviceIndex"], 0);
    let scalars = body["Scalars"].as_array().unwrap();
    assert_eq!(scalars.len(), 2, "one command for both motors");
    assert_eq!(scalars[0]["ActuatorType"], "Vibrate");
    assert_eq!(scalars[1]["ActuatorType"], "Oscillate");
    assert_eq!(scalars[0]["Scalar"], scalars[1]["Scalar"]);
    let scalar = scalars[0]["Scalar"].as_f64().unwrap();
    assert!(
        scalar > 0.0 && scalar <= 0.5,
        "capped at the strength: {scalar}"
    );

    // Once the envelope has settled, the same step sends nothing.
    for _ in 0..30 {
        engine.audio(&loud());
        std::thread::sleep(Duration::from_millis(10));
    }
    while rx.recv_timeout(Duration::from_millis(50)).is_ok() {}
    for _ in 0..5 {
        engine.audio(&loud());
    }
    assert!(rx.recv_timeout(Duration::from_millis(100)).is_err());

    engine.stop();
    assert_eq!(next(&rx).0, "StopAllDevices");
}

#[test]
fn dropping_the_engine_stops_the_devices() {
    let (port, rx) = serve();
    let mut engine = engine_for(port, Follow::Beat, 1.0);
    engine.audio(&loud());
    drop(engine);

    let kinds: Vec<String> = std::iter::from_fn(|| rx.recv_timeout(Duration::from_secs(2)).ok())
        .map(|(kind, _)| kind)
        .take(4)
        .collect();
    assert_eq!(
        kinds.last().map(String::as_str),
        Some("StopAllDevices"),
        "{kinds:?}"
    );
}

#[test]
fn an_unreachable_server_backs_off_and_says_why() {
    let port = dead_port();
    let mut engine = engine_for(port, Follow::Level, 0.5);
    assert_eq!(engine.status(), Status::Connecting);

    engine.audio(&loud());
    assert_eq!(engine.wait, BACKOFF_MIN);
    let Status::Disconnected { why, retry_in } = engine.status() else {
        panic!("{:?}", engine.status());
    };
    assert!(!why.is_empty());
    assert_eq!(retry_in, CALL * BACKOFF_MIN);

    engine.audio(&loud());
    assert_eq!(engine.wait, BACKOFF_MIN - 1);
}

/// Calls `audio` until `devices` devices are listed.
fn listed(engine: &mut Engine<StdConnect>, devices: usize) {
    for _ in 0..500 {
        engine.audio(&[]);
        let count = engine.state().map_or(0, |state| state.devices.len());
        if count == devices {
            return;
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    panic!("no {devices} devices listed");
}

/// Everything the server heard within a short wait.
fn heard(rx: &Receiver<Heard>) -> Vec<Heard> {
    std::iter::from_fn(|| rx.recv_timeout(Duration::from_millis(100)).ok()).collect()
}

/// Calls `audio` until a ScalarCmd arrives; its first scalar.
fn first_scalar(engine: &mut Engine<StdConnect>, rx: &Receiver<Heard>) -> f64 {
    for _ in 0..200 {
        engine.audio(&loud());
        while let Ok((kind, body)) = rx.recv_timeout(Duration::from_millis(20)) {
            if kind == "ScalarCmd" {
                return body["Scalars"][0]["Scalar"].as_f64().unwrap();
            }
        }
    }
    panic!("no ScalarCmd");
}

/// Whether `audio` sends a ScalarCmd within a number of calls.
fn drives(engine: &mut Engine<StdConnect>, rx: &Receiver<Heard>) -> bool {
    for _ in 0..40 {
        engine.audio(&loud());
        if heard_scalar(rx) {
            return true;
        }
    }
    false
}

fn heard_scalar(rx: &Receiver<Heard>) -> bool {
    std::iter::from_fn(|| rx.recv_timeout(Duration::from_millis(5)).ok())
        .any(|(kind, _)| kind == "ScalarCmd")
}

#[test]
fn the_devices_are_listed_by_name_and_nothing_is_driven() {
    let (port, rx) = serve_with(&[DEVICE, STROKER]);
    let mut engine = engine_for(port, Follow::Level, 0.5);

    listed(&mut engine, 2);
    assert_eq!(engine.status(), Status::Connected);
    let keys: Vec<String> = engine.state().unwrap().keys().into_values().collect();
    assert_eq!(keys, [VIBRATOR, STROKER_NAME]);

    let sent = heard(&rx);
    assert_eq!(
        kinds(&sent),
        ["RequestServerInfo", "StartScanning", "RequestDeviceList"]
    );
}

#[test]
fn the_master_strength_caps_what_is_sent() {
    let (port, rx) = serve();
    let mut engine = engine_for(port, Follow::Level, 0.2);

    let scalar = first_scalar(&mut engine, &rx);
    assert!(scalar > 0.0 && scalar <= 0.2, "{scalar}");
}

#[test]
fn a_device_strength_applies_on_top_of_the_master() {
    let (port, rx) = serve();
    let mut engine = engine_for(port, Follow::Level, 1.0);
    set_device(&mut engine, VIBRATOR, |device| device.device_cap = 0.4);

    let scalar = first_scalar(&mut engine, &rx);
    assert!(scalar > 0.0 && scalar <= 0.4, "{scalar}");
}

#[test]
fn a_setting_made_before_the_device_appears_applies_to_it() {
    let (port, rx) = serve();
    let mut engine = engine_for(port, Follow::Level, 1.0);

    // As a player replays them: no connection, no devices yet.
    set_device(&mut engine, VIBRATOR, |device| {
        device.device_cap = 0.2;
        device.follow = Some(Follow::Low);
    });
    assert!(heard(&rx).is_empty());

    let scalar = first_scalar(&mut engine, &rx);
    assert!(scalar > 0.0 && scalar <= 0.2, "{scalar}");
}

#[test]
fn a_device_follows_its_own_source() {
    let (port, rx) = serve();
    let mut engine = engine_for(port, Follow::Level, 1.0);

    // A beat never comes in `loud`, so a device following it stays still.
    set_device(&mut engine, VIBRATOR, |device| {
        device.follow = Some(Follow::Beat)
    });
    assert!(!drives(&mut engine, &rx));

    set_device(&mut engine, VIBRATOR, |device| device.follow = None);
    assert!(drives(&mut engine, &rx));
}

#[test]
fn a_device_switched_off_is_stopped_and_skipped() {
    let (port, rx) = serve_with(&[DEVICE, STROKER]);
    let mut engine = engine_for(port, Follow::Level, 1.0);
    listed(&mut engine, 2);
    heard(&rx);

    set_device(&mut engine, VIBRATOR, |device| device.on = false);
    engine.stop_device(VIBRATOR);
    let sent = heard(&rx);
    assert_eq!(kinds(&sent), ["StopDeviceCmd"]);
    assert_eq!(sent[0].1["DeviceIndex"], 0);

    assert!(!drives(&mut engine, &rx));
    set_device(&mut engine, VIBRATOR, |device| device.on = true);
    assert!(drives(&mut engine, &rx));
}

#[test]
fn switching_active_off_drives_nothing_until_on_again() {
    let (port, rx) = serve();
    let mut engine = engine_for(port, Follow::Level, 1.0);
    first_scalar(&mut engine, &rx);

    engine.prefs.active = false;
    engine.stop();
    assert_eq!(kinds(&heard(&rx)), ["StopAllDevices"]);
    assert!(!drives(&mut engine, &rx));

    engine.prefs.active = true;
    assert!(drives(&mut engine, &rx));
}

#[test]
fn the_test_drives_one_device_and_stops_just_it() {
    let (port, rx) = serve_with(&[DEVICE, STROKER]);
    let mut engine = engine_for(port, Follow::Level, 0.5);
    listed(&mut engine, 2);
    heard(&rx);

    set_device(&mut engine, VIBRATOR, |device| device.device_cap = 0.5);
    engine.test(VIBRATOR).unwrap();
    let sent = heard(&rx);
    assert_eq!(kinds(&sent), ["ScalarCmd", "StopDeviceCmd"]);
    assert_eq!(sent[0].1["DeviceIndex"], 0);
    assert_eq!(sent[0].1["Scalars"][0]["Scalar"], 0.25);
    assert_eq!(sent[1].1["DeviceIndex"], 0);
}

#[test]
fn the_test_strokes_for_half_the_hold_each_way() {
    let (port, rx) = serve_with(&[STROKER]);
    let mut engine = engine_for(port, Follow::Level, 0.5);
    listed(&mut engine, 1);
    heard(&rx);

    engine.test(STROKER_NAME).unwrap();
    let sent = heard(&rx);
    let half = TEST_HOLD.as_millis() as u64 / 2;
    assert_eq!(kinds(&sent), ["LinearCmd", "LinearCmd", "StopDeviceCmd"]);
    assert_eq!(sent[0].1["Vectors"][0]["Duration"], half);
    assert_eq!(sent[1].1["Vectors"][0]["Duration"], half);
}

#[test]
fn the_test_and_a_scan_need_a_reachable_server() {
    let port = dead_port();
    let mut engine = engine_for(port, Follow::Level, 0.5);
    assert!(engine.test(VIBRATOR).is_err());
    assert!(engine.scan(Scan::Start).is_err());
}

#[test]
fn the_test_refuses_a_device_that_is_off() {
    let port = dead_port();
    let mut engine = engine_for(port, Follow::Level, 0.5);
    set_device(&mut engine, VIBRATOR, |device| device.on = false);
    assert_eq!(engine.test(VIBRATOR), Err(NOT_DRIVEN.to_string()));

    set_device(&mut engine, VIBRATOR, |device| device.on = true);
    engine.prefs.active = false;
    assert_eq!(engine.test(VIBRATOR), Err(NOT_DRIVEN.to_string()));
}

#[test]
fn a_failed_send_by_the_test_drops_the_connection() {
    let tap = Tap::default();
    let endpoint = Endpoint::parse("ws://127.0.0.1:1").unwrap();
    let mut engine = Engine::new(Scripted { tap: tap.clone() }, endpoint);
    for _ in 0..100 {
        engine.audio(&[]);
        if engine
            .state()
            .is_some_and(|state| !state.devices.is_empty())
        {
            break;
        }
    }
    assert!(engine.state().is_some_and(|state| state.devices.len() == 1));

    tap.break_writes();
    assert!(engine.test(VIBRATOR).is_err());
    assert!(engine.session.is_none(), "the broken connection is kept");
    assert!(engine.wait > 0, "no backoff after the failure");
}

#[test]
fn scanning_connects_and_asks_for_it() {
    let (port, rx) = serve();
    let mut engine = engine_for(port, Follow::Level, 0.5);

    engine.scan(Scan::Start).unwrap();
    engine.scan(Scan::Stop).unwrap();
    let sent = heard(&rx);
    assert_eq!(
        kinds(&sent),
        [
            "RequestServerInfo",
            "StartScanning",
            "RequestDeviceList",
            "StartScanning",
            "StopScanning"
        ]
    );
}

#[test]
fn the_strength_scales_what_a_device_follows() {
    let mut prefs = Prefs::default();
    prefs.master = 0.25;
    prefs.follow = Follow::Beat;
    let levels = Followers::default().feed(&beat());

    let drive = drive_for(&prefs, &levels, "Toy").unwrap();
    assert_eq!(drive.value, 0.25);
    assert_eq!(drive.strength, 0.25);
}

/// A connected engine with the stroker listed and the handshake heard.
fn stroker_engine(follow: Follow, master: f32) -> (Engine<StdConnect>, Receiver<Heard>) {
    let (port, rx) = serve_with(&[STROKER]);
    let mut engine = engine_for(port, follow, master);
    listed(&mut engine, 1);
    heard(&rx);
    (engine, rx)
}

#[test]
fn a_stroker_is_skipped_when_off_and_stopped_by_halt() {
    let (mut engine, rx) = stroker_engine(Follow::Beat, 1.0);

    set_device(&mut engine, STROKER_NAME, |device| device.on = false);
    engine.stop_device(STROKER_NAME);
    let sent = heard(&rx);
    assert_eq!(kinds(&sent), ["StopDeviceCmd"]);
    assert_eq!(sent[0].1["DeviceIndex"], 1);
    engine.audio(&beat());
    assert!(heard(&rx).is_empty());

    set_device(&mut engine, STROKER_NAME, |device| device.on = true);
    engine.audio(&beat());
    assert_eq!(kinds(&heard(&rx)), ["LinearCmd"]);

    engine.stop();
    assert_eq!(kinds(&heard(&rx)), ["StopAllDevices"]);
}
