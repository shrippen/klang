//! Switches the camera on and says how the head is turned, until Ctrl+C:
//! `cargo run --release -p klang-head --example head [camera]`
#![allow(clippy::print_stdout)]

use std::time::Duration;

use klang_head::{Source, State, Tracker};

fn main() {
    let tracker = Tracker::start(Source::Webcam, std::env::args().nth(1), None, |_| {});
    loop {
        std::thread::sleep(Duration::from_millis(200));
        print!("{:?}  ", tracker.cameras());
        match tracker.state() {
            State::Seen(head) => println!(
                "yaw {:6.1}  pitch {:6.1}  roll {:6.1}",
                head.yaw.to_degrees(),
                head.pitch.to_degrees(),
                head.roll.to_degrees()
            ),
            other => println!("{other:?}"),
        }
    }
}
