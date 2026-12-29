use std::thread::available_parallelism;
use std::time::Instant;

use super::*;
use crate::props::Thing;

/// The land is the largest part of what the coast adds to the ride's start: its pieces are
/// made side by side, not one after the other.
#[test]
#[cfg_attr(debug_assertions, ignore = "times a release build")]
fn the_land_is_built_on_all_cores() {
    if available_parallelism().map_or(1, usize::from) < 4 {
        return;
    }
    let start = Instant::now();
    std::hint::black_box(land_piece(0.0));
    let one = start.elapsed();

    let start = Instant::now();
    land(&mut Props::default());
    let all = start.elapsed();

    let pieces = (PERIOD / PIECE) as u32;
    assert!(
        all < one * pieces / 2,
        "{all:?} for {pieces} pieces of {one:?}"
    );
}

/// `bend` moves each `hub` by itself: of several, a gull would come apart at a border.
#[test]
fn a_gull_has_one_hub() {
    let bird = gull();
    let hub = bird.corners[0].hub;
    assert!(
        bird.corners.iter().all(|c| c.hub == hub),
        "parts of their own"
    );
}

/// A window sinks with its house: what `bend` takes for its place is the middle of one.
#[test]
fn a_window_takes_its_houses_place() {
    let mut props = Props::default();
    village(&mut props);
    let [walls, _, panes] = props.groups() else {
        panic!("walls, roofs and panes");
    };
    let place = |thing: &Thing| thing.place().translation.x;
    for pane in panes.things() {
        let taken = place(pane) - pane.told().w;
        assert!(
            walls
                .things()
                .iter()
                .any(|w| (place(w) - taken).abs() < 1e-3),
            "no house at {taken}"
        );
    }
}
