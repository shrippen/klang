//! Hearts and stars from QML: what (song, album, artist) and id in, the core's marks out.

use std::pin::Pin;

use cxx_qt_lib::QString;
use klang_player::Mark;

use super::{qobject, s};

impl qobject::KlangApp {
    pub(super) fn star(self: Pin<&mut Self>, what: &QString, id: &QString) {
        self.core().mark(&s(what), &s(id), Mark::Starred);
    }

    pub(super) fn unstar(self: Pin<&mut Self>, what: &QString, id: &QString) {
        self.core().mark(&s(what), &s(id), Mark::Unstarred);
    }

    pub(super) fn rate(self: Pin<&mut Self>, what: &QString, id: &QString, stars: i32) {
        let stars = u8::try_from(stars.max(0)).unwrap_or(u8::MAX);
        self.core().mark(&s(what), &s(id), Mark::Rated(stars));
    }
}
