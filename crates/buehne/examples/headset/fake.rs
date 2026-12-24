//! A made-up headset: its lenses, a head that looks about and two hands. Shared by
//! `headset.rs` and `tests/xr.rs`.

use klang_buehne::glam::{Quat, Vec2, Vec3, vec2, vec3};
use klang_buehne::view::{Lens, View};

/// Metres between the eyes.
pub const APART: f32 = 0.064;
/// Segments of the hidden rim around a lens.
const RIM: u32 = 32;
/// Share of the picture's half width and height the lens shows.
const SHOWN: f32 = 1.05;
/// Far enough out that the rim's outer edge lies beyond every corner.
const BEYOND: f32 = 2.0;

/// Lopsided, as real ones are: each sees farther outwards than towards the nose.
pub fn lenses() -> [Lens; 2] {
    let tan = |degrees: f32| degrees.to_radians().tan();
    let left = Lens {
        left: -tan(52.0),
        right: tan(43.0),
        up: tan(46.0),
        down: -tan(50.0),
    };
    let right = Lens {
        left: -left.right,
        right: -left.left,
        ..left
    };
    [left, right]
}

/// What the eyes see with the head `at` and `turned` as the runtime tells it, on the seat
/// `seat`.
pub fn eyes(seat: &View, at: Vec3, turned: Quat) -> [View; 2] {
    let lenses = lenses();
    [0, 1].map(|i| {
        let side = i as f32 - 0.5;
        seat.carry(&View {
            at: at + turned * Vec3::X * (side * APART),
            turned,
            lens: lenses[i],
        })
    })
}

/// Where the head is `time` seconds in: it looks left and right, nods and leans aside.
pub fn head(time: f32) -> (Vec3, Quat) {
    let turned = Quat::from_rotation_y(0.5 * (time * 0.7).sin())
        * Quat::from_rotation_x(-0.25 + 0.2 * (time * 1.1).sin());
    let at = vec3(0.12 * (time * 0.5).sin(), 0.02 * (time * 1.3).sin(), 0.0);
    (at, turned)
}

/// Triangles over what lies outside the lens' round, in tangents (OpenXR's visibility mask).
pub fn hidden(lens: Lens) -> Vec<Vec2> {
    let middle = vec2(lens.left + lens.right, lens.up + lens.down) * 0.5;
    let half = vec2(lens.right - lens.left, lens.up - lens.down) * 0.5;
    let at = |step: u32, far: f32| {
        let turn = step as f32 / RIM as f32 * std::f32::consts::TAU;
        middle + half * far * vec2(turn.cos(), turn.sin())
    };
    (0..RIM)
        .flat_map(|i| {
            let [a, b] = [at(i, SHOWN), at(i + 1, SHOWN)];
            let [c, d] = [at(i, BEYOND), at(i + 1, BEYOND)];
            [a, c, b, b, c, d]
        })
        .collect()
}
