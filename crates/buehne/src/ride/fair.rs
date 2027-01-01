//! Abandoned fairground (draft): a ferris wheel, carousels, a roller coaster on its trestles,
//! tents and booths gone crooked and overgrown, strings of bulbs, at dusk.
//!
//! ```text
//!   one PERIOD along x                                             z
//!   ..... far coaster ........        .......... far wheel ....   -120
//!        _/\__                  O            /\/\_ coaster        -60
//!    tent    carousel        wheel    tents          carousel      -30
//!    o~o~o~o~o booth ~o~o~o~o~o~o~o booth ~o~o~o~o~o~o~o~o~o       -12  strings
//!   ================================train=======================     0
//! ```
//!
//! What turns is placed at its axle; `fair.wgsl` turns it by `own[FAIR].x`, which grows the
//! faster the louder the song is (`Ride::step`).

mod green;
mod relics;
mod rides;
mod stalls;

use std::f32::consts::TAU;

use glam::vec3;

use super::studio;
use super::world::{Here, Kind, Mood, PERIOD, World};
use crate::light::{Fog, Lamp, kelvin, smoothstep};
use crate::mesh;
use crate::props::Props;

pub struct Fair;

const KIND: Kind = Kind::Fair;
/// Draft: how far off the styles' models stand here.
const STYLE_LINE: f32 = -14.0;
/// The meadow below the train.
pub const FLOOR: f32 = -4.2;
/// The ground by the track.
const LEDGE: f32 = -2.05;
/// The slot of `own` that tells how far the wheels have turned.
pub const OWN_SPIN: usize = 17;
/// Radians a second a wheel turns in silence, and how much more in a full song.
const IDLE_PACE: f32 = 0.025;
const FULL_PACE: f32 = 0.22;
/// Carousels: along the track, how far off, their radius.
const CAROUSELS: [[f32; 3]; 2] = [[62.0, -25.0, 5.2], [298.0, -33.0, 4.4]];

/// How far the wheels have turned after `seconds` more of a song `swell` full.
pub fn spun(spin: f32, swell: f32, seconds: f32) -> f32 {
    (spin + seconds * (IDLE_PACE + FULL_PACE * swell * swell)).rem_euclid(TAU)
}

/// Noise that repeats with the period.
fn rugged(x: f32, z: f32, long: f32) -> f32 {
    let turn = x * TAU / PERIOD;
    let radius = PERIOD / TAU / long;
    mesh::fbm(vec3(turn.cos() * radius, turn.sin() * radius, z / long))
}

/// How high the meadow lies: an embankment by the track, gentle mounds, wooded rises far off.
fn height(x: f32, z: f32) -> f32 {
    let mounds = (rugged(x, z, 14.0) - 0.5) * 1.6 + (rugged(x, z, 4.0) - 0.5) * 0.35;
    let rise = smoothstep(90.0, 200.0, -z) * (4.0 + 12.0 * (rugged(x, z, 40.0) - 0.35));
    let ground = FLOOR + mounds * smoothstep(7.0, 16.0, -z) + rise;
    ground + (LEDGE - ground) * (1.0 - smoothstep(3.5, 8.5, -z))
}

impl World for Fair {
    fn props(&self, props: &mut Props) {
        green::ground(props);
        green::growth(props);
        // Draft: the styles' models in place of what lies about.
        match studio::chosen().filter(|_| studio::in_the_fair()) {
            Some(style) => studio::sets(props, KIND, style, STYLE_LINE, height),
            None => relics::relics(props),
        }
        rides::wheels(props);
        rides::carousels(props);
        rides::coasters(props);
        stalls::tents(props);
        stalls::booths(props);
        stalls::strings(props);
    }

    fn mood(&self, here: &Here) -> Mood {
        let low = here.sound.low;
        Mood {
            // The sun is down; what is left of it comes low from the side.
            sun: vec3(1.25, 0.5, 0.3),
            way: vec3(0.78, 0.13, -0.61),
            beams: 0.05,
            sky: vec3(0.2, 0.17, 0.34),
            ground: vec3(0.105, 0.075, 0.066),
            fog: Fog {
                colour: vec3(0.19, 0.11, 0.17) * (0.95 + 0.1 * low + 0.3 * here.glory),
                density: 0.0036,
                height: 26.0,
            },
            glow: vec3(0.22, 0.12, 0.2),
            spill: 0.08,
        }
    }

    fn lamps(&self, here: &Here, weight: &dyn Fn(f32) -> f32, lamps: &mut Vec<Lamp>) {
        let warm = kelvin(2400.0);
        let breath = 0.85 + 0.25 * here.sound.low;
        // The strings light the grass below them.
        for x in here.every(stalls::SPAN / 2.0, stalls::SPAN * 2.0, 3) {
            let place = vec3(x, height(here.along(x), -12.0) + 2.6, -12.0);
            lamps.push(Lamp::bulb(place, 9.0, warm * (7.0 * breath * weight(x))));
        }
        for [along, z, radius] in CAROUSELS {
            let x = here.nearest(along);
            if x.abs() < 45.0 {
                let much = 34.0 * breath * weight(x) * (1.0 - smoothstep(32.0, 45.0, x.abs()));
                let place = vec3(x, height(along, z) + 3.4, z + radius * 0.7);
                lamps.push(Lamp::bulb(place, 12.0, warm * much).halo(0.14));
            }
        }
        stalls::lamps(here, weight, lamps);
        if studio::in_the_fair() {
            studio::set_lamps(here, weight, STYLE_LINE, height, lamps);
        }
    }
}

/// What `fair.wgsl` shares with this file.
pub(super) fn measures() -> String {
    format!("const FAIR_SPIN = {OWN_SPIN}u;\n")
}
