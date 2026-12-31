//! What was heard: the history, the look back at a span of time, and day by day.

use std::sync::atomic::Ordering;

use super::{Brought, Core, Kind};

impl Core {
    pub(crate) fn load_history(&mut self) -> i32 {
        let yes = self.settings.get().navidrome.plain_yes();
        let waited = self.book.waiting_for(Kind::History);
        self.spawn(Kind::History, move |library| {
            library.allow_plain_login(&yes);
            let wanted = || waited.load(Ordering::Relaxed);
            library.heard(&wanted).map(Brought::history)
        })
    }

    /// The mode that asked for the history `id` closed.
    pub(crate) fn drop_history(&mut self, id: i32) {
        self.book.drop_history(id);
    }

    /// What was heard from `from` up to `to`, Unix seconds.
    pub(crate) fn load_heard(&mut self, from: i64, to: i64, named: usize) -> i32 {
        let yes = self.settings.get().navidrome.plain_yes();
        let waited = self.book.waiting_for(Kind::Heard);
        self.spawn(Kind::Heard, move |library| {
            library.allow_plain_login(&yes);
            let wanted = || waited.load(Ordering::Relaxed);
            let back = library.look_back(from, to, named, &wanted);
            back.map(Brought::heard)
        })
    }

    /// The same for each of `spans`: what was heard on this day of earlier years.
    pub(crate) fn load_on_day(&mut self, spans: Vec<(i64, i64)>, named: usize) -> i32 {
        let yes = self.settings.get().navidrome.plain_yes();
        let waited = self.book.waiting_for(Kind::OnDay);
        self.spawn(Kind::OnDay, move |library| {
            library.allow_plain_login(&yes);
            let wanted = || waited.load(Ordering::Relaxed);
            let days = library.on_days(&spans, named, &wanted);
            days.map(Brought::on_day)
        })
    }

    /// What was heard on each of the days `spans`, newest first.
    pub(crate) fn load_diary(&mut self, spans: Vec<(i64, i64)>) -> i32 {
        let yes = self.settings.get().navidrome.plain_yes();
        let waited = self.book.waiting_for(Kind::Diary);
        self.spawn(Kind::Diary, move |library| {
            library.allow_plain_login(&yes);
            let wanted = || waited.load(Ordering::Relaxed);
            library.diary(&spans, &wanted).map(Brought::diary)
        })
    }
}
