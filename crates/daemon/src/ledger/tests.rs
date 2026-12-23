use klang_wire::{Found, Json, Kind, Live, Outcome, Page, Property, Show, Update};

use super::{Audience, Ledger};

fn set(property: Property, value: &str) -> Update {
    Update::Set {
        property,
        value: Json::new(value.into()),
    }
}

fn live(property: Live, value: &str) -> Update {
    set(Property::Player(property), value)
}

fn haptik(value: &str) -> Update {
    Update::Haptik(Json::new(value.into()))
}

const READY: Update = Update::Ready {
    ready: true,
    muse: false,
};

fn ledger(updates: &[Update], to: Audience) -> Ledger {
    let mut ledger = Ledger::default();
    for update in updates {
        ledger.note(update, to);
    }
    ledger
}

#[test]
fn the_last_of_each_state_is_told_again() {
    let ids = set(Property::Page(Page::LaterIds), "[]");
    let updates = [
        live(Live::Status, "1"),
        live(Live::Queue, "1"),
        ids.clone(),
        live(Live::Status, "2"),
    ];
    let mut ledger = ledger(&updates, Audience::Window);
    let expected = [live(Live::Queue, "1"), ids, live(Live::Status, "2")];
    assert_eq!(ledger.replay(), expected);
    assert_eq!(ledger.replay(), expected, "state stays");
}

#[test]
fn connection_haptik_and_ready_come_first() {
    let updates = [
        live(Live::Status, "1"),
        live(Live::Connection, "1"),
        READY,
        haptik("1"),
    ];
    let expected = [
        live(Live::Connection, "1"),
        haptik("1"),
        READY,
        live(Live::Status, "1"),
    ];
    assert_eq!(ledger(&updates, Audience::Window).replay(), expected);
}

#[test]
fn a_new_connection_drops_the_haptik_answer() {
    let updates = [
        live(Live::Connection, "1"),
        haptik("1"),
        live(Live::Connection, "2"),
    ];
    let told = ledger(&updates, Audience::Window).replay();
    assert_eq!(told, [live(Live::Connection, "2")]);
}

#[test]
fn what_loads_and_moments_bring_is_not_told_again() {
    let updates = [
        set(Property::Library(Found::Catalog), "[]"),
        set(Property::Page(Page::Playlists), "[]"),
        Update::Loaded {
            id: 1,
            kind: Kind::Catalog,
            outcome: Outcome::Ok,
        },
        Update::Cover {
            id: "a".into(),
            size: 1,
            url: String::new(),
        },
        Update::Raise {
            token: None,
            show: Show::Window,
        },
        Update::Quit,
    ];
    assert_eq!(ledger(&updates, Audience::Nobody).replay(), []);
}

#[test]
fn a_trouble_nobody_saw_is_told_once() {
    let trouble = |why: &str| Update::Trouble(why.into());
    let mut unseen = ledger(&[trouble("a"), trouble("b")], Audience::Nobody);
    assert_eq!(unseen.replay(), [trouble("b")]);
    assert_eq!(unseen.replay(), []);

    let mut seen = ledger(&[trouble("a")], Audience::Window);
    assert_eq!(seen.replay(), []);

    let mut gone = ledger(&[trouble("a"), trouble("")], Audience::Nobody);
    assert_eq!(gone.replay(), []);
}
