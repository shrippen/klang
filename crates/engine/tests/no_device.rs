//! A computer without a sound device. In a process of its own: ALSA reads its configuration
//! from the environment, and a file of our own names the devices there are, none or the
//! silent one, so the sound card is never touched.

use std::time::{Duration, Instant};

use klang_engine::{Config, Engine, Error, Event};

/// The window words this reason itself (`troubles.js`).
const WINDOW: &str = include_str!("../../ui/qml/troubles.js");

#[test]
fn the_engine_starts_without_a_device_and_takes_one_that_comes() {
    let alsa = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("no-device.conf");
    std::fs::write(&alsa, "").unwrap();
    // Sound: the only test of this binary, set before any thread reads the environment.
    unsafe { std::env::set_var("ALSA_CONFIG_PATH", &alsa) };

    let engine = Engine::start(Config::default()).expect("starts without a device");

    let told = engine.events().recv_timeout(Duration::from_secs(5));
    let Ok(Event::DeviceLost { why, .. }) = told else {
        panic!("{told:?}");
    };
    assert_eq!(why, Error::NoDevice.to_string());
    assert!(
        WINDOW.contains(&format!("\"audio device: {why}\"")),
        "{why}"
    );
    assert_eq!(engine.status().output, None);

    // A device comes, and is asked for as "Open again" does.
    std::fs::write(
        &alsa,
        "pcm.!default { type null }\npcm.null { type null }\n",
    )
    .unwrap();
    engine.set_output(
        None,
        Default::default(),
        Default::default(),
        Default::default(),
    );

    let limit = Instant::now() + Duration::from_secs(5);
    while engine.status().output.is_none() {
        assert!(
            Instant::now() < limit,
            "the device that came is not played on"
        );
        std::thread::sleep(Duration::from_millis(10));
    }
}
