//! One card at a time in a test program: NVIDIA's driver deadlocks when tests open and
//! destroy devices side by side (`vkDestroyDevice`). The unit tests use this file,
//! `tests/common` includes it, and so does the stage of `crates/ui`.

use std::cell::OnceCell;
use std::sync::{Mutex, MutexGuard, PoisonError};

/// Waits until no other test has a card. Call before opening one. The turn is the test's
/// until its thread ends, after all it made is gone; asking twice costs nothing.
pub fn wait() {
    static CARD: Mutex<()> = Mutex::new(());
    thread_local! {
        static MINE: OnceCell<MutexGuard<'static, ()>> = const { OnceCell::new() };
    }

    MINE.with(|mine| {
        // Should a test have died holding it, the card is free all the same.
        mine.get_or_init(|| CARD.lock().unwrap_or_else(PoisonError::into_inner));
    });
}
