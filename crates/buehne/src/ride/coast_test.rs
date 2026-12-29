use std::thread::available_parallelism;
use std::time::Instant;

use super::*;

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
