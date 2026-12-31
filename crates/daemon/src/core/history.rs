//! What was heard: the history, the look back at a span of time, and day by day.

use std::sync::atomic::Ordering;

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

    /// The same for each of `spans`: what was heard on this day of earlier years.
    pub(crate) fn load_on_day(&mut self, spans: Vec<(i64, i64)>, named: usize) -> i32 {
        self.spawn(Kind::OnDay, move |library| {
            library.on_days(&spans, named).map(Brought::on_day)
        })
    }

    /// What was heard on each of the days `spans`, newest first.
    pub(crate) fn load_diary(&mut self, spans: Vec<(i64, i64)>) -> i32 {
        let yes = self.settings.get().navidrome.plain_login;
        let waited = self.book.diarying();
        self.spawn(Kind::Diary, move |library| {
            library.allow_plain_login(&yes);
            let wanted = || waited.load(Ordering::Relaxed);
            library.diary(&spans, &wanted).map(Brought::diary)
        })
    }
}
