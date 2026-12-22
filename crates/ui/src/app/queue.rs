//! Changes to the queue from QML: keys and ids in, the service's edits out.

use std::pin::Pin;

use cxx_qt_lib::QString;
use klang_wire::{Change, Command, Spot};

use super::{list, qobject, s};

impl qobject::KlangApp {
    pub(super) fn queue_add(self: Pin<&mut Self>, ids: &QString, spot: &QString) {
        self.tell(Command::Queue(Change::Add {
            ids: list(ids),
            spot: Spot::parse(&s(spot)),
        }));
    }

    pub(super) fn queue_move(self: Pin<&mut Self>, key: i32, before: i32) {
        self.tell(Command::Queue(Change::Move {
            key: key as u32,
            before: u32::try_from(before).ok(),
        }));
    }

    pub(super) fn queue_remove(self: Pin<&mut Self>, key: i32) {
        self.tell(Command::Queue(Change::Remove { key: key as u32 }));
    }

    pub(super) fn queue_clear(self: Pin<&mut Self>) {
        self.tell(Command::Queue(Change::Clear));
    }
}
