//! Changes to the queue from QML: keys and ids in, the core's edits out.

use std::pin::Pin;

use cxx_qt_lib::QString;
use klang_player::Edit;

use super::{qobject, s};

impl qobject::KlangApp {
    pub(super) fn queue_add(self: Pin<&mut Self>, ids: &QString, spot: &QString) {
        let ids: Vec<String> = serde_json::from_str(&s(ids)).unwrap_or_default();
        self.core().queue_add(&ids, &s(spot));
    }

    pub(super) fn queue_move(self: Pin<&mut Self>, key: i32, before: i32) {
        let before = u32::try_from(before).ok();
        self.core().edit(Edit::Move {
            key: key as u32,
            before,
        });
    }

    pub(super) fn queue_remove(self: Pin<&mut Self>, key: i32) {
        self.core().edit(Edit::Remove { key: key as u32 });
    }

    pub(super) fn queue_clear(self: Pin<&mut Self>) {
        self.core().edit(Edit::Clear);
    }
}
