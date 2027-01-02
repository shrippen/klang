//! The engine's making and loss, on a device of its own: no window. Needs a card, so it runs
//! only when asked for: `cargo test -p klang-ui -- --ignored card`.

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use klang_buehne::gpu::Gpu;

use super::made::{Engine, LIVES, Made};
use super::theatre::Theatre;
use crate::journey::Journey;

const DEVICE: u64 = 1;
const PATIENCE: Duration = Duration::from_secs(60);

type Ride = Theatre<Journey>;

fn begin() -> Made<Ride> {
    crate::stage::turn::wait();
    let gpu = Gpu::own().expect("a card");
    Made::make(DEVICE, gpu, |gpu| Ride::prepare(gpu, 60.0))
}

/// Waits until the engine is made or cannot be.
fn made(slot: &mut Option<Made<Ride>>) -> &mut Made<Ride> {
    let start = Instant::now();
    while matches!(Made::of(slot, DEVICE, begin), Made::Making(_)) {
        assert!(start.elapsed() < PATIENCE, "never made");
        std::thread::sleep(Duration::from_millis(20));
    }
    slot.as_mut().unwrap()
}

/// Loses the card to an engine that lived for `lived`.
fn lose(slot: &mut Option<Made<Ride>>, lived: Duration) {
    let Made::Ready(ready) = made(slot) else {
        panic!("no engine");
    };
    let gpu = &ready.engine.gpu;
    gpu.device.destroy();
    gpu.finish();
    assert!(gpu.lost());
    ready.made = Instant::now().checked_sub(lived).expect("a longer uptime");
}

#[test]
#[ignore = "needs a card"]
fn a_lost_card_begins_anew_once() {
    let mut slot = None;
    lose(&mut slot, LIVES);
    let Made::Ready(ready) = made(&mut slot) else {
        panic!("not made again");
    };
    assert!(!ready.engine.lost());
    let drawn = ready.engine.draw(&mut Journey::default(), [64, 64], 60.0);
    assert!(drawn.image != 0);

    // Lost again at once: the drawn compartment stays.
    lose(&mut slot, Duration::ZERO);
    assert!(matches!(made(&mut slot), Made::Never(DEVICE)));
}

/// Tells on which thread it goes.
struct Goes(Arc<Mutex<Option<String>>>);

impl Drop for Goes {
    fn drop(&mut self) {
        let name = std::thread::current().name().map(String::from);
        *self.0.lock().unwrap() = name;
    }
}

/// Where the engine cannot be made, the queue still goes on the thread that shares it with Qt.
#[test]
#[ignore = "needs a card"]
fn the_cards_queue_goes_on_this_thread() {
    crate::stage::turn::wait();
    let gone = Arc::new(Mutex::new(None));
    let goes = Goes(gone.clone());
    let gpu = Gpu::own().expect("a card");
    gpu.device
        .on_uncaptured_error(Arc::new(move |_| drop(goes.0.lock())));

    let mut slot = Some(Made::<Ride>::make(
        DEVICE,
        gpu,
        |_| Err("on purpose".into()),
    ));
    assert!(matches!(made(&mut slot), Made::Never(DEVICE)));
    let here = std::thread::current().name().map(String::from);
    assert_eq!(*gone.lock().unwrap(), here);
}
