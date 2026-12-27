use klang_wire::{Json, Levels, Page, Property, ToWindow, Update};

use super::counted;
use crate::core::{Core, Scratch};
use klang_wire::Outbox;

/// Levels left out on the way lose no beat: each carries all beats so far.
#[test]
fn no_beat_is_lost() {
    let (mut total, mut outbox) = (0, Outbox::default());
    for beats in [1, 0, 2, 1] {
        let levels = Levels {
            level: f64::from(beats),
            low: 0.0,
            mid: 0.0,
            high: 0.0,
            beats,
            spectrum: Json::new("[]".into()),
        };
        outbox.push(ToWindow::Update(counted(&mut total, levels)));
    }

    let Some(ToWindow::Update(Update::Levels(levels))) = outbox.pop() else {
        panic!("no levels");
    };
    assert_eq!((levels.beats, levels.level), (4, 1.0));
    assert_eq!(levels.spectrum, Json::new("[]".into()));
    assert!(outbox.pop().is_none(), "older levels were kept");
}

/// The ids put aside come with the albums and when the player opens.
#[test]
fn the_ids_put_aside_follow_the_player() {
    let dir = tempfile::tempdir().unwrap();
    let core = Core::scratch(dir.path(), Scratch::Servers);
    let ready = Update::Ready {
        ready: true,
        muse: false,
    };
    let told = core.with_later_ids(vec![ready]);
    let ids = Update::Set {
        property: Property::Page(Page::LaterIds),
        value: Json::new("[]".into()),
    };
    assert_eq!(told.get(1), Some(&ids));
}
