//! A file of its own: what it asks for is built once a process.

use std::time::{Duration, Instant};

use klang_buehne::ride;

/// Building the ride takes a second and more: whoever draws a window asks, and goes on.
#[test]
fn asking_for_the_ride_does_not_wait_for_it() {
    assert!(!ride::ready(), "built while the asker waited");

    let limit = Instant::now() + Duration::from_secs(120);
    while !ride::ready() {
        assert!(Instant::now() < limit, "never built");
        std::thread::sleep(Duration::from_millis(5));
    }
}
