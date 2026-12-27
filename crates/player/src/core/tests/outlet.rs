//! The sound card goes away while music plays.

use klang_engine::{Format, Held, Opened, Sharing};

use super::*;
use crate::core::heard_on;

fn lost(run: &mut Run) -> Vec<Outlet> {
    let why = "gone".into();
    let effects = run.engine(EngineEvent::DeviceLost { why });
    effects
        .into_iter()
        .filter_map(|effect| match effect {
            Effect::Output(outlet) => Some(outlet),
            _ => None,
        })
        .collect()
}

#[test]
fn a_lost_card_is_opened_again_then_the_default() {
    let mut run = Run::new();
    run.playing("a");

    // The chosen one is opened anew: gone from the list, that is the default already.
    assert_eq!(lost(&mut run), [Outlet::Chosen]);
    assert_eq!(lost(&mut run), [Outlet::Default]);
    assert_eq!(lost(&mut run), [], "without end");

    run.now += LOST_AGAIN * 2;
    assert_eq!(lost(&mut run), [Outlet::Chosen], "later it counts anew");
}

/// The device that did not come back stays the chosen one: what plays is the fallback.
#[test]
fn the_default_after_a_loss_is_not_the_chosen_one() {
    let held = |id: &str, chosen, outlet| {
        let open = Opened {
            id: id.into(),
            held: Held::Asked,
            sharing: Sharing::Shared,
            rate: 48_000,
            format: Format::F32,
        };
        heard_on(open, chosen, outlet).held
    };
    let usb = Some("alsa:usb");

    assert_eq!(held("alsa:default", usb, Outlet::Default), Held::Fallback);
    // The default is the chosen one itself.
    assert_eq!(held("alsa:usb", usb, Outlet::Default), Held::Asked);
    assert_eq!(held("alsa:default", None, Outlet::Default), Held::Asked);
    // A choice the engine has not opened yet is not missed.
    assert_eq!(held("alsa:default", usb, Outlet::Chosen), Held::Asked);
}
