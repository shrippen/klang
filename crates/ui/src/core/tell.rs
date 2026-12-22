//! What the core tells the window, in the wire's words.

use klang_wire::{Json, Levels, Live, Page, Property, Update};

use super::{Core, Outcome, Ticket};

/// `json`, finished text, for a property of the window.
pub(super) fn set(property: Property, json: String) -> Update {
    Update::Set {
        property,
        value: Json::new(json),
    }
}

pub(crate) fn live(property: Live, json: String) -> Update {
    set(Property::Player(property), json)
}

/// The one report a load makes when it ends.
pub(super) fn loaded(ticket: Ticket, outcome: Outcome) -> Update {
    Update::Loaded {
        id: ticket.id,
        kind: ticket.kind,
        outcome,
    }
}

/// `levels` with its beats as the running `total`: a level left out loses none.
pub(super) fn counted(total: &mut i32, mut levels: Levels) -> Update {
    *total = total.wrapping_add(levels.beats);
    levels.beats = *total;
    Update::Levels(levels)
}

impl Core {
    pub(crate) fn told_later_ids(&self) -> Update {
        set(Property::Page(Page::LaterIds), self.later_ids())
    }

    /// The ids put aside are read anew with their albums, and when the player opens.
    pub(super) fn with_later_ids(&self, told: Vec<Update>) -> Vec<Update> {
        let mut out = Vec::with_capacity(told.len());
        for update in told {
            let followed = matches!(
                update,
                Update::Ready { .. }
                    | Update::Set {
                        property: Property::Page(Page::Later),
                        ..
                    }
            );
            out.push(update);
            if followed {
                out.push(self.told_later_ids());
            }
        }
        out
    }
}

#[cfg(test)]
mod tests;
