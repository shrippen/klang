//! What was heard: the history and the look back at a span of time.

use super::{Brought, Core, Kind};

impl Core {
    pub(crate) fn load_history(&mut self) -> i32 {
        self.spawn(Kind::History, |library| {
            library.heard().map(Brought::history)
        })
    }

    /// What was heard from `from` up to `to`, Unix seconds.
    pub(crate) fn load_heard(&mut self, from: i64, to: i64, named: usize) -> i32 {
        self.spawn(Kind::Heard, move |library| {
            library.look_back(from, to, named).map(Brought::heard)
        })
    }
}
