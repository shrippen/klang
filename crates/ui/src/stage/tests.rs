//! The engine's making and loss, on a device of its own: no window. Needs a card, so it runs
//! only when asked for: `cargo test -p klang-ui -- --ignored card`.

use std::sync::{Arc, Mutex};

use super::*;

const DEVICE: u64 = 1;
const PATIENCE: Duration = Duration::from_secs(60);

fn begin() -> Made {
    let gpu = Gpu::own().expect("a card");
    Made::make(DEVICE, gpu, |gpu| Core::new(DEVICE, gpu, 60.0))
}

/// Waits until the engine is made or cannot be.
fn made(slot: &mut Option<Made>) -> &mut Made {
    let start = Instant::now();
    while matches!(Made::of(slot, DEVICE, begin), Made::Making(_)) {
        assert!(start.elapsed() < PATIENCE, "never made");
        std::thread::sleep(Duration::from_millis(20));
    }
    slot.as_mut().unwrap()
}

/// Loses the card to a core that lived for `lived`.
fn lose(slot: &mut Option<Made>, lived: Duration) {
    let Made::Ready(core) = made(slot) else {
        panic!("no engine");
    };
    core.gpu.device.destroy();
    core.gpu.finish();
    assert!(core.gpu.lost());
    core.made = Instant::now().checked_sub(lived).expect("a longer uptime");
}

#[test]
#[ignore = "needs a card"]
fn a_lost_card_begins_anew_once() {
    let mut slot = None;
    lose(&mut slot, LIVES);
    let Made::Ready(core) = made(&mut slot) else {
        panic!("not made again");
    };
    assert!(!core.gpu.lost());
    assert!(core.draw(&mut Journey::default(), [64, 64]).image != 0);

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
    let gone = Arc::new(Mutex::new(None));
    let goes = Goes(gone.clone());
    let gpu = Gpu::own().expect("a card");
    gpu.device
        .on_uncaptured_error(Arc::new(move |_| drop(goes.0.lock())));

    let mut slot = Some(Made::make(DEVICE, gpu, |_| Err("on purpose".into())));
    assert!(matches!(made(&mut slot), Made::Never(DEVICE)));
    let here = std::thread::current().name().map(String::from);
    assert_eq!(*gone.lock().unwrap(), here);
}
