//! Ghost forest (draft): bare gnarled trees in layers over ground mist, an old graveyard,
//! a house with one light, will-o'-wisps, eyes in the dark, ravens and, rarely, a shade.
//!
//! ```text
//!   seen along the track
//!        eye o      near trees   graves    house on its knoll     far trees      moon
//!       -----\         Y  Y     + n +          /^\                 yyyy       (sky)
//!             \___.__._|__|_____|_|__.________/___\______________._||||_._
//!                  mist ~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~
//! ```
//!
//! Where the wisps are is told twice: here for their light, in `ghost.wgsl` for their glow.

mod beasts;
mod built;
mod flora;

use std::f32::consts::TAU;

use glam::{Vec3, vec3};

use super::TURN;
use super::world::{Here, Kind, Mood, PERIOD, World};
use crate::light::{Fog, Lamp, smoothstep};
use crate::mesh;
use crate::props::Props;

pub struct Ghost;

const KIND: Kind = Kind::Ghost;
/// The forest's floor below the train.
pub const FLOOR: f32 = -3.9;
/// The ground by the track.
const LEDGE: f32 = -2.05;
/// Towards the moon.
const MOON: Vec3 = vec3(-0.27, 0.215, -0.94);
/// Where the house stands along the track, and how far off.
const HOUSE: [f32; 2] = [150.0, -52.0];
/// The graveyards along the track: from, to.
const YARDS: [[f32; 2]; 2] = [[8.0, 112.0], [236.0, 318.0]];
/// Will-o'-wisps in one `PERIOD`.
const WISPS: u32 = 56;
/// Metres to the shorter side round the period.
fn apart(a: f32, b: f32) -> f32 {
    (a - b + PERIOD / 2.0).rem_euclid(PERIOD) - PERIOD / 2.0
}

/// Noise that repeats with the period.
fn rugged(x: f32, z: f32, long: f32) -> f32 {
    let turn = x * TAU / PERIOD;
    let radius = PERIOD / TAU / long;
    mesh::fbm(vec3(turn.cos() * radius, turn.sin() * radius, z / long))
}

/// The path that winds between the graves.
fn path(x: f32) -> f32 {
    let turn = x * TAU / PERIOD;
    -15.5 + 3.5 * (5.0 * turn).sin() + 1.5 * (13.0 * turn + 1.0).sin()
}

/// How high the ground lies: an embankment by the track, mounds, a knoll under the house,
/// rising to the far woods.
fn height(x: f32, z: f32) -> f32 {
    let mounds = (rugged(x, z, 9.0) - 0.5) * 3.2 + (rugged(x, z, 3.0) - 0.5) * 0.7;
    let rise = smoothstep(55.0, 170.0, -z) * (3.0 + 7.0 * (rugged(x, z, 34.0) - 0.4));
    let [hx, hz] = HOUSE;
    let knoll = 3.1 * (-(apart(x, hx) / 17.0).powi(2) - ((z - hz) / 13.0).powi(2)).exp();
    let ground = FLOOR + mounds * smoothstep(6.0, 16.0, -z) + rise + knoll;
    ground + (LEDGE - ground) * (1.0 - smoothstep(3.5, 8.0, -z))
}

fn in_yard(x: f32) -> bool {
    let x = x.rem_euclid(PERIOD);
    YARDS.iter().any(|[from, to]| x > *from && x < *to)
}

/// Where wisp `i` hovers: place along the track, height, depth. `wispat` of `ghost.wgsl`
/// is the same.
fn wisp(i: u32, time: f32, mid: f32) -> Vec3 {
    let n = i as f32;
    // As `swing` of `round.wgsl`: whole swings in TURN.
    let swing = |pace: f32| {
        let rounds = (pace / TAU * TURN).round() / TURN;
        (time * rounds).fract() * TAU
    };
    let part = |k: f32| (n * k).rem_euclid(1.0);
    let x = (n + 0.7 * part(0.754_877_7)) * PERIOD / WISPS as f32
        + 1.6 * (swing(0.31) + n * 2.4).sin();
    let y = -2.5 + 1.3 * part(0.414_213_6) + (swing(0.9) + n * 1.7).sin() * (0.15 + 0.5 * mid) + mid;
    let z = -(10.0 + 30.0 * part(0.618_034)) + 1.4 * (swing(0.23) + n).cos();
    vec3(x, y, z)
}

impl World for Ghost {
    fn props(&self, props: &mut Props) {
        flora::ground(props);
        flora::trees(props);
        flora::undergrowth(props);
        flora::litter(props);
        built::graves(props);
        built::fence(props);
        built::house(props);
        built::lanterns(props);
        beasts::ravens(props);
        beasts::eyes(props);
        beasts::shades(props);
    }

    fn mood(&self, here: &Here) -> Mood {
        let low = here.sound.low;
        Mood {
            sun: vec3(0.34, 0.47, 0.62),
            way: MOON,
            beams: 0.09,
            sky: vec3(0.035, 0.06, 0.082),
            ground: vec3(0.016, 0.022, 0.02),
            fog: Fog {
                colour: vec3(0.028, 0.050, 0.063) * (0.92 + 0.16 * low + 0.5 * here.glory),
                density: 0.0062,
                height: 24.0,
            },
            glow: vec3(0.07, 0.15, 0.17),
            spill: 0.05,
        }
    }

    fn lamps(&self, here: &Here, weight: &dyn Fn(f32) -> f32, lamps: &mut Vec<Lamp>) {
        let mid = here.sound.mid;
        // The wisps nearest the window light the ground and the trunks around them.
        for i in 0..WISPS {
            let at = wisp(i, here.time, mid);
            let x = here.nearest(at.x);
            // Fades before it is left out.
            let near = (1.0 - smoothstep(14.0, 22.0, x.abs())) * smoothstep(-34.0, -26.0, at.z);
            if near <= 0.0 {
                continue;
            }
            let colour = vec3(0.2, 0.95, 0.72) * (2.4 + 4.0 * mid) * near * weight(x);
            lamps.push(Lamp::bulb(vec3(x, at.y, at.z), 7.0, colour).halo(0.05));
        }
        built::lamps(here, weight, lamps);
    }
}

/// What `ghost.wgsl` shares with this file.
pub(super) fn measures() -> String {
    let count = WISPS as f32;
    format!(
        "const GHOST_FLOOR = {FLOOR:?};
const MOON_WAY = vec3f({:?}, {:?}, {:?});
const WISPS = {count:?};
",
        MOON.x, MOON.y, MOON.z
    )
}
