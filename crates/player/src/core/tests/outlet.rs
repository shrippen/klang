//! The sound card goes away while music plays.

use klang_engine::{Format, Held, Loss, Opened, Sharing};

use super::*;
use crate::OutputSharing;
use crate::core::heard_on;
use crate::settings::Output;

fn lost(run: &mut Run) -> Vec<Outlet> {
    taken(run, Loss::Gone)
}

fn taken(run: &mut Run, cause: Loss) -> Vec<Outlet> {
    let why = "gone".into();
    let effects = run.engine(EngineEvent::DeviceLost { why, cause });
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

fn alone(device: Option<&str>) -> Output {
    Output {
        device: device.map(String::from),
        sharing: OutputSharing::Exclusive,
        ..Output::default()
    }
}

#[test]
fn only_the_chosen_card_is_asked_for_alone() {
    let usb = alone(Some("alsa:usb"));
    let chosen = (Some("alsa:usb".to_string()), Sharing::Exclusive);
    assert_eq!(Outlet::Chosen.wants(&usb), chosen);
    assert_eq!(Outlet::Default.wants(&usb), (None, Sharing::Shared));
    // No device chosen: the default is never taken alone.
    assert_eq!(Outlet::Chosen.wants(&alone(None)), (None, Sharing::Shared));
    let shared = Output {
        sharing: OutputSharing::Shared,
        ..usb
    };
    assert_eq!(Outlet::Chosen.wants(&shared).1, Sharing::Shared);
}

/// The card comes back alone after a loss; the default standing in does not.
#[test]
fn after_a_loss_the_chosen_card_is_asked_alone_again() {
    let usb = alone(Some("alsa:usb"));
    let mut run = Run::new();
    run.playing("a");
    let asked: Vec<Sharing> = [lost(&mut run), lost(&mut run)]
        .concat()
        .into_iter()
        .map(|outlet| outlet.wants(&usb).1)
        .collect();
    assert_eq!(asked, [Sharing::Exclusive, Sharing::Shared]);
}

/// Another program asked for the card: it is not snatched back.
#[test]
fn a_card_taken_back_is_left_to_the_other_program() {
    let mut run = Run::new();
    run.playing("a");
    assert_eq!(taken(&mut run, Loss::TakenBack), [Outlet::Default]);
    // The default lost right after: the card is still not asked for.
    assert_eq!(lost(&mut run), []);
}
