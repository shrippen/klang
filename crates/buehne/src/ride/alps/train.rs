//! The train as seen from outside: an engine and its coaches on the rails behind it. The
//! passenger's window is in the first coach, whose room is built only for the view from
//! within (`carriage`).
//!
//! ```text
//!  ◄ ahead   [engine]  [coach]  [coach]  [coach]
//!                        ▲ here sits the eye
//! ```

use glam::{Affine3A, DVec3, Vec3, vec2, vec3};

use super::Surface;
use super::track::frame;
use super::way::Way;
use crate::light::kelvin;
use crate::mesh::{self, Mesh};
use crate::props::{Id, Layer, Props, Thing};

/// The part the train is of.
pub const PART: u32 = 22;
const CARS: usize = 4;
/// Metres from one car's middle to the next, and the car's own length.
pub const APART: f32 = 20.0;
const LONG: f32 = 19.0;
/// From a car's middle to each of its bogies.
const BOGIE: f32 = 6.5;
/// The engine's place ahead of the passenger's coach, in cars.
const ENGINE: f32 = 1.0;
const GREEN: Vec3 = vec3(0.028, 0.12, 0.075);
const RED: Vec3 = vec3(0.22, 0.03, 0.025);
const CREAM: Vec3 = vec3(0.62, 0.55, 0.4);
const ROOF: Vec3 = vec3(0.12, 0.125, 0.14);
const DARK: Vec3 = vec3(0.025, 0.025, 0.03);

/// One part of a car, as a box: its size and its middle in the car (x ahead, y over the
/// rails, z right).
#[derive(Clone, Copy)]
struct Piece {
    size: Vec3,
    at: Vec3,
    colour: Vec3,
    glow: f32,
    rough: f32,
}

const fn piece(size: Vec3, at: Vec3, colour: Vec3) -> Piece {
    Piece {
        size,
        at,
        colour,
        glow: 0.0,
        rough: 0.35,
    }
}

fn pieces(engine: bool) -> Vec<Piece> {
    let body = if engine { RED } else { GREEN };
    let mut out = vec![
        piece(vec3(LONG, 2.7, 2.9), vec3(0.0, 2.1, 0.0), body),
        piece(vec3(LONG * 0.98, 0.5, 2.6), vec3(0.0, 3.65, 0.0), ROOF),
        piece(vec3(LONG * 0.97, 0.14, 2.95), vec3(0.0, 1.5, 0.0), CREAM),
        piece(vec3(LONG * 0.94, 0.45, 2.3), vec3(0.0, 0.62, 0.0), DARK),
    ];
    for x in [-6.6, -5.0, 5.0, 6.6] {
        for z in [-0.75, 0.75] {
            let mut wheel = piece(vec3(0.9, 0.7, 0.12), vec3(x, 0.38, z), DARK);
            wheel.rough = 0.5;
            out.push(wheel);
        }
    }
    let panes: Vec<f32> = if engine {
        vec![LONG / 2.0 - 1.4, -LONG / 2.0 + 1.4]
    } else {
        (0..9).map(|i| (i as f32 - 4.0) * 1.9).collect()
    };
    for x in panes {
        for z in [-1.46, 1.46] {
            let mut pane = piece(vec3(1.25, 0.9, 0.03), vec3(x, 2.5, z), kelvin(2600.0));
            pane.glow = if engine { 0.35 } else { 0.9 };
            pane.rough = 0.08;
            out.push(pane);
        }
    }
    out
}

/// Where each car stands at `t` seconds, the engine first: x ahead, its origin on the rails
/// under its middle. It rests on two bogies, each on the way, so the cars stay coupled on
/// any curve, through the air too.
pub fn cars(way: &Way, t: f32, origin: DVec3) -> [Affine3A; CARS] {
    let here = way.arc(t);
    std::array::from_fn(|car| {
        let middle = here - f64::from((car as f32 - ENGINE) * APART);
        let bogie = f64::from(BOGIE);
        let (back, front) = (way.on(middle - bogie), way.on(middle + bogie));
        let along = (front.at - back.at).as_vec3();
        let pitch = along.y.atan2(vec2(along.x, along.z).length());
        frame(
            ((front.at + back.at) / 2.0 - origin).as_vec3(),
            along.z.atan2(along.x),
            pitch,
            (front.bank + back.bank) / 2.0,
        )
    })
}

pub struct Train {
    /// Things in the order of `pieces`, car by car.
    ids: Vec<(Id, Piece, usize)>,
}

fn thing(piece: Piece, by: Affine3A) -> Thing {
    let place =
        by * Affine3A::from_scale_rotation_translation(piece.size, glam::Quat::IDENTITY, piece.at);
    Thing::new(place, piece.colour)
        .rough(piece.rough)
        .glow(piece.glow)
        .kind(Surface::Paint as u32 as f32)
}

impl Train {
    pub fn new(props: &mut Props) -> Self {
        let all: Vec<(Piece, usize)> = (0..CARS)
            .flat_map(|car| pieces(car == 0).into_iter().map(move |p| (p, car)))
            .collect();
        let things = all
            .iter()
            .map(|&(p, _)| thing(p, Affine3A::IDENTITY))
            .collect();
        let bevelled: Mesh = mesh::block(0.06);
        let group = props.add(PART, Layer::Solid, bevelled, things);
        let ids = all
            .into_iter()
            .enumerate()
            .map(|(i, (p, car))| (Id::new(group, i), p, car))
            .collect();
        Self { ids }
    }

    /// Puts the cars on the rails: the passenger's coach is where the way is at `t`.
    pub fn place(&self, props: &mut Props, way: &Way, t: f32, origin: DVec3) {
        let cars = cars(way, t, origin);
        for &(id, piece, car) in &self.ids {
            props.set(id, thing(piece, cars[car]));
        }
    }
}
