//! A computer without a sound device. In a process of its own: ALSA reads its configuration
//! from the environment, and an empty one names no device, so the sound card is never touched.

use std::time::{Duration, Instant};

use klang_engine::{Config, Engine, Event};

#[test]
fn the_engine_starts_without_a_device_and_says_so() {
    // Sound: the only test of this binary, set before any thread reads the environment.
    unsafe { std::env::set_var("ALSA_CONFIG_PATH", "/dev/null") };

    let engine = Engine::start(Config::default()).expect("starts without a device");

    let told = engine.events().recv_timeout(Duration::from_secs(5));
    assert!(matches!(told, Ok(Event::DeviceLost { .. })), "{told:?}");
    assert_eq!(engine.status().output, None);

    // Asked anew, as "Open again" does: it says so again and goes on.
    engine.set_output(
        None,
        Default::default(),
        Default::default(),
        Default::default(),
    );
    let limit = Instant::now() + Duration::from_secs(5);
    let again = engine.events().recv_deadline(limit);
    assert!(matches!(again, Ok(Event::DeviceLost { .. })), "{again:?}");
}
