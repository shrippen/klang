//! Draft only: four styles of the same five models (house, tree, rock, figure, lantern),
//! side by side on a neutral ground, or set into the fair's meadow.
//!
//! `KLANG_STYLE`: fein, diorama, facette, papier. `KLANG_STYLE_AT=rummel` sets them into
//! the fair.
//!
//! ```text
//!   one set, every SPACING metres     house      tree    rock  figure  lantern
//!   along the track                    /^\        /\
//!                                     |#_#|       ||     _/\_    o       !
//! ```

mod diorama;
mod facet;
mod fine;
mod kit;
mod paper;

use glam::{Vec3, vec3};

pub use kit::Style;
use kit::{Mat, Model};

use super::build::{Look, Looks, along, at};
use super::world::{Here, Kind, Mood, PERIOD, World};
use crate::light::{Fog, Lamp, kelvin};
use crate::mesh;
use crate::props::{Layer, Props, Thing};

pub struct Studio;

/// The studio's floor and how far off the models stand.
const GROUND: f32 = -3.3;
const LINE: f32 = -10.2;
const SETS: u32 = 20;
const SPACING: f32 = PERIOD / SETS as f32;
/// Where the five stand within a set.
const HOUSE_X: f32 = -5.6;
const TREE_X: f32 = -0.4;
const ROCK_X: f32 = 3.0;
const FIGURE_X: f32 = 5.0;
const LANTERN_X: f32 = 6.9;

/// The style asked for.
pub(super) fn chosen() -> Option<Style> {
    match std::env::var("KLANG_STYLE").as_deref() {
        Ok("fein") => Some(Style::Fine),
        Ok("diorama") => Some(Style::Diorama),
        Ok("facette") => Some(Style::Facet),
        Ok("papier") => Some(Style::Paper),
        _ => None,
    }
}

/// Whether the sets also stand in the fair.
pub(super) fn in_the_fair() -> bool {
    std::env::var("KLANG_STYLE_AT").is_ok_and(|w| w == "rummel")
}

fn models(style: Style) -> [(f32, Model); 5] {
    let [house, tree, rock, figure, lantern] = match style {
        Style::Fine => fine::models(),
        Style::Diorama => diorama::models(),
        Style::Facet => facet::models(),
        Style::Paper => paper::models(),
    };
    [
        (HOUSE_X, house),
        (TREE_X, tree),
        (ROCK_X, rock),
        (FIGURE_X, figure),
        (LANTERN_X, lantern),
    ]
}

/// The figure that waits on the platform in this style, its feet at the origin.
pub(super) fn waiting(style: Style) -> Model {
    let [_, _, _, (_, figure), _] = models(style);
    figure
}

/// A piece of a model as a thing of `kind`; `home.w` tells the shader material and style.
pub(super) fn thing(kind: Kind, style: Style, mat: Mat, place: Vec3) -> Thing {
    let code = mat as u32 + 16 * style as u32;
    let paint = style.colour(mat);
    along(kind, at(place, Vec3::ONE), paint, [-2.0, code as f32])
        .rough(style.rough(mat))
        .metal(if mat == Mat::Metal { 0.6 } else { 0.0 })
        .glow(if mat == Mat::Glass { 5.0 } else { 0.0 })
        .look(Look::Model)
}

/// The sets into the world `kind`, on the ground `height` tells.
pub(super) fn sets(
    props: &mut Props,
    kind: Kind,
    style: Style,
    line: f32,
    height: fn(f32, f32) -> f32,
) {
    for (x, model) in models(style) {
        for (mat, piece) in model.pieces() {
            let things = (0..SETS).map(|i| {
                let along = i as f32 * SPACING + x;
                thing(kind, style, mat, vec3(along, height(along, line), line))
            });
            props.add(kind.part(), Layer::Solid, piece, things.collect());
        }
    }
}

pub(super) fn set_lamps(
    here: &Here,
    weight: &dyn Fn(f32) -> f32,
    line: f32,
    height: fn(f32, f32) -> f32,
    lamps: &mut Vec<Lamp>,
) {
    for x in here.every(LANTERN_X, SPACING, 3) {
        let y = height(here.along(x), line) + 2.7;
        let light = kelvin(2300.0) * (14.0 * weight(x));
        lamps.push(Lamp::bulb(vec3(x, y, line + 0.4), 7.0, light).halo(0.08));
    }
}

fn floor(_: f32, _: f32) -> f32 {
    GROUND
}

impl World for Studio {
    fn props(&self, props: &mut Props) {
        const PIECE: f32 = 30.0;
        let slabs = (0..(PERIOD / PIECE) as u32).map(|i| {
            let place = vec3(i as f32 * PIECE, GROUND - 0.5, -50.0);
            let by = at(place, vec3(PIECE, 1.0, 94.0));
            along(Kind::Studio, by, vec3(0.15, 0.12, 0.065), [-2.0, 255.0])
                .rough(0.95)
                .look(Look::Model)
        });
        props.add(Kind::Studio.part(), Layer::Bare, mesh::block(0.0), slabs.collect());
        if let Some(style) = chosen() {
            sets(props, Kind::Studio, style, LINE, floor);
        }
    }

    fn mood(&self, _: &Here) -> Mood {
        Mood {
            sun: vec3(2.3, 1.75, 1.25),
            way: vec3(-0.55, 0.55, 0.63),
            beams: 0.02,
            sky: vec3(0.24, 0.3, 0.42),
            ground: vec3(0.12, 0.09, 0.07),
            fog: Fog {
                colour: vec3(0.3, 0.3, 0.34),
                density: 0.003,
                height: 30.0,
            },
            glow: vec3(0.2, 0.18, 0.16),
            spill: 0.06,
        }
    }

    fn lamps(&self, here: &Here, weight: &dyn Fn(f32) -> f32, lamps: &mut Vec<Lamp>) {
        set_lamps(here, weight, LINE, floor, lamps);
    }
}
