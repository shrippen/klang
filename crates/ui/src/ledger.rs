//! What a window that attaches is told first: of each kind of state the last message.
//!
//! ```text
//!   every update ──▶ note ──▶ [state, oldest first] + a trouble nobody saw
//!   a new window ◀── replay: connection, haptik, ready, the rest, then the trouble
//! ```

use klang_wire::{Live, Page, Property, Update};

/// Whether a window is told the update too.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Audience {
    Window,
    Nobody,
}

/// What of two updates only the newer says how things are.
#[derive(Clone, Copy, PartialEq)]
enum State {
    Set(Property),
    Haptik,
    Ready,
}

/// None: no state, nothing to tell again (what loads brought, reports, covers, levels).
fn state(update: &Update) -> Option<State> {
    match update {
        Update::Set { property, .. } => match property {
            Property::Player(_) | Property::Page(Page::LaterIds) => Some(State::Set(*property)),
            _ => None,
        },
        Update::Haptik(_) => Some(State::Haptik),
        Update::Ready { .. } => Some(State::Ready),
        _ => None,
    }
}

const CONNECTION: State = State::Set(Property::Player(Live::Connection));

/// The connection first: the haptik answer is a part of it.
fn rank(update: &Update) -> u8 {
    match state(update) {
        Some(CONNECTION) => 0,
        Some(State::Haptik) => 1,
        Some(State::Ready) => 2,
        _ => 3,
    }
}

#[derive(Default)]
pub(crate) struct Ledger {
    /// The oldest told first.
    told: Vec<Update>,
    /// The last trouble, if nobody was there to see it.
    unseen: Option<String>,
}

impl Ledger {
    pub(crate) fn note(&mut self, update: &Update, to: Audience) {
        if let Update::Trouble(why) = update {
            if to == Audience::Nobody {
                // Empty: all is well again.
                self.unseen = Some(why.clone()).filter(|why| !why.is_empty());
            }
            return;
        }

        let Some(new) = state(update) else {
            return;
        };
        // A new connection has no haptik answer yet.
        self.told.retain(|old| {
            let old = state(old);
            old != Some(new) && !(new == CONNECTION && old == Some(State::Haptik))
        });
        self.told.push(update.clone());
    }

    /// What a new window is told; the trouble nobody saw only this once.
    pub(crate) fn replay(&mut self) -> Vec<Update> {
        let mut updates = self.told.clone();
        updates.sort_by_key(rank);
        updates.extend(self.unseen.take().map(Update::Trouble));
        updates
    }
}

#[cfg(test)]
mod tests;
