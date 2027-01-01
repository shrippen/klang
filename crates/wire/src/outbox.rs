//! Messages that wait to be read. State that was replaced before anyone read it is left out.

use std::collections::VecDeque;

use crate::{Property, ToWindow, Update};

/// What of two messages only the newer is kept.
#[derive(PartialEq, Eq)]
enum Slot {
    Levels,
    Wave,
    Head,
    Set(Property),
}

fn slot(message: &ToWindow) -> Option<Slot> {
    match message {
        ToWindow::Update(Update::Levels(_)) => Some(Slot::Levels),
        ToWindow::Update(Update::Wave(_)) => Some(Slot::Wave),
        ToWindow::Update(Update::Head { .. }) => Some(Slot::Head),
        ToWindow::Update(Update::Set { property, .. }) => Some(Slot::Set(*property)),
        _ => None,
    }
}

#[derive(Default)]
pub struct Outbox {
    waiting: VecDeque<ToWindow>,
}

impl Outbox {
    /// Appends `message`, dropping the older state it replaces. A property is not taken from
    /// in front of a `loaded`: the report must still find what its load brought. Replies,
    /// reports and covers are never dropped.
    ///
    /// ```text
    ///   Catalog¹ Loaded¹ Status¹ + Catalog² + Status²  ->  Catalog¹ Loaded¹ Catalog² Status²
    /// ```
    pub fn push(&mut self, message: ToWindow) {
        if let Some(new) = slot(&message) {
            self.drop_older(new);
        }
        self.waiting.push_back(message);
    }

    fn drop_older(&mut self, new: Slot) {
        for index in (0..self.waiting.len()).rev() {
            let old = &self.waiting[index];
            let report = matches!(old, ToWindow::Update(Update::Loaded { .. }));
            // Levels and samples belong to no load.
            if report && !matches!(new, Slot::Levels | Slot::Wave | Slot::Head) {
                return;
            }
            if slot(old).as_ref() == Some(&new) {
                self.waiting.remove(index);
                return;
            }
        }
    }

    pub fn pop(&mut self) -> Option<ToWindow> {
        self.waiting.pop_front()
    }
}

#[cfg(test)]
mod tests {
    use crate::{Found, Json, Kind, Live, Outcome};

    use super::*;

    const STATUS: Property = Property::Player(Live::Status);
    const QUEUE: Property = Property::Player(Live::Queue);
    const CATALOG: Property = Property::Library(Found::Catalog);

    fn set(property: Property, value: &str) -> ToWindow {
        ToWindow::Update(Update::Set {
            property,
            value: Json::new(value.into()),
        })
    }

    fn loaded(id: i32) -> ToWindow {
        ToWindow::Update(Update::Loaded {
            id,
            kind: Kind::Catalog,
            outcome: Outcome::Ok,
        })
    }

    fn all(mut outbox: Outbox) -> Vec<ToWindow> {
        std::iter::from_fn(|| outbox.pop()).collect()
    }

    fn of(messages: Vec<ToWindow>) -> Vec<ToWindow> {
        let mut outbox = Outbox::default();
        for message in messages {
            outbox.push(message);
        }
        all(outbox)
    }

    #[test]
    fn only_the_newest_state_waits() {
        let kept = of(vec![set(STATUS, "1"), set(QUEUE, "1"), set(STATUS, "2")]);
        assert_eq!(kept, [set(QUEUE, "1"), set(STATUS, "2")]);
    }

    /// The property of a load stays in front of its report, though a newer one follows.
    #[test]
    fn a_property_stays_in_front_of_its_loaded() {
        let messages = vec![set(CATALOG, "1"), loaded(1), set(CATALOG, "2"), loaded(2)];
        assert_eq!(of(messages.clone()), messages);
    }

    #[test]
    fn only_the_newest_samples_wait() {
        let wave = |sample| {
            ToWindow::Update(Update::Wave(crate::Wave {
                rate: 48_000,
                samples: vec![sample],
            }))
        };
        let kept = of(vec![wave(1), loaded(1), wave(2)]);
        assert_eq!(kept, [loaded(1), wave(2)]);
    }

    #[test]
    fn replies_and_reports_are_never_dropped() {
        let reply = ToWindow::Reply {
            id: 1,
            reply: crate::Reply::Id(1),
        };
        let messages = vec![reply.clone(), loaded(1), reply, loaded(1)];
        assert_eq!(of(messages.clone()), messages);
    }
}
