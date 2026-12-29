//! What a test's own thread was warned of.

use std::cell::RefCell;

thread_local! {
    static WARNED: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

struct Capture;

impl log::Log for Capture {
    fn enabled(&self, _: &log::Metadata) -> bool {
        true
    }

    fn log(&self, record: &log::Record) {
        let line = record.args().to_string();
        WARNED.with_borrow_mut(|warned| warned.push(line));
    }

    fn flush(&self) {}
}

/// From now on warnings are kept.
pub(crate) fn listen() {
    // The first test sets it for all.
    let _ = log::set_logger(&Capture);
    log::set_max_level(log::LevelFilter::Warn);
}

pub(crate) fn warnings() -> Vec<String> {
    WARNED.with_borrow(Clone::clone)
}
