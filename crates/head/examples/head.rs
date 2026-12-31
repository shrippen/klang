//! Switches the camera on and says how the head is turned, until Ctrl+C: what the camera
//! measures, beside what the music gets of it.
//! `cargo run --release -p klang-head --example head [camera]`
#![allow(clippy::print_stdout)]

use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use klang_head::{Source, State, Tracker};

fn main() {
    let heard = Arc::new(Mutex::new([0.0f32; 3]));
    let told = heard.clone();
    let turned = move |head: klang_dsp::Head| {
        let angles = [head.yaw, head.pitch, head.roll].map(f32::to_degrees);
        *told.lock().unwrap_or_else(PoisonError::into_inner) = angles;
    };
    let tracker = Tracker::start(Source::Webcam, std::env::args().nth(1), None, turned);
    loop {
        std::thread::sleep(Duration::from_millis(200));
        print!("{:?}  ", tracker.cameras());
        let state = match tracker.state() {
            State::Seen(_) => "seen".into(),
            other => format!("{other:?}"),
        };
        let measured = tracker.measured().map_or("    --".into(), |head| {
            format!("{:6.1}", head.yaw.to_degrees())
        });
        let [yaw, pitch, roll] = *heard.lock().unwrap_or_else(PoisonError::into_inner);
        println!(
            "measured yaw {measured}  music: yaw {yaw:6.1}  pitch {pitch:6.1}  roll {roll:6.1}  {state}"
        );
    }
}
