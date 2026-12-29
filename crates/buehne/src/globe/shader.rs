//! The globe's WGSL: the numbers it shares with Rust, written here, then `globe.wgsl`.

use std::fmt::Write;

use super::{AREA_SIZE, CLOSE_BY, FAR_OFF, NAME_TALL, RADIUS, build, map};

pub(super) fn source() -> String {
    let [base, grow, far, near] = AREA_SIZE;
    // `{:?}` writes the shortest digits that are this f32 again.
    let mut code = format!(
        "const R = {RADIUS:?};
const REACH = {:?};
const TALL = {NAME_TALL:?};
const AREA_BASE = {base:?};
const AREA_GROW = {grow:?};
const AREA_FAR = {far:?};
const AREA_NEAR = {near:?};
const FAR_OFF = {FAR_OFF:?};
const CLOSE_BY = {CLOSE_BY:?};
",
        map::REACH
    );
    for (name, kind) in build::KINDS {
        let _ = writeln!(code, "const {name} = {kind:?};");
    }
    code.push_str(include_str!("../../shaders/globe.wgsl"));
    code
}
