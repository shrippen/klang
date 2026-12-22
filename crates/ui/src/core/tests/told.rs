//! Reading what the core told.

#[cfg(feature = "demo")]
use klang_wire::{Found, Live, Page};
use klang_wire::{Property, Update};

use super::{Kind, Outcome, Ticket};

#[cfg(feature = "demo")]
pub(super) const CATALOG: Property = Property::Library(Found::Catalog);
#[cfg(feature = "demo")]
pub(super) const QUEUE: Property = Property::Player(Live::Queue);
#[cfg(feature = "demo")]
pub(super) const BEGUN: Property = Property::Player(Live::Begun);

#[cfg(feature = "demo")]
pub(super) fn page(page: Page) -> Property {
    Property::Page(page)
}

/// The JSON `update` sets `wanted` to, if it does.
pub(super) fn value_of(update: &Update, wanted: Property) -> Option<&str> {
    match update {
        Update::Set { property, value } if *property == wanted => Some(value.text()),
        _ => None,
    }
}

/// The one report a load makes when it ends.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(super) struct Report {
    pub(super) ticket: Ticket,
    pub(super) outcome: Outcome,
}

/// What the loads in `updates` reported.
pub(super) fn reports(updates: &[Update]) -> Vec<Report> {
    updates
        .iter()
        .filter_map(|update| match update {
            Update::Loaded { id, kind, outcome } => Some(Report {
                ticket: Ticket {
                    id: *id,
                    kind: *kind,
                },
                outcome: outcome.clone(),
            }),
            _ => None,
        })
        .collect()
}

pub(super) fn report(id: i32, kind: Kind, outcome: Outcome) -> Report {
    Report {
        ticket: Ticket { id, kind },
        outcome,
    }
}
