//! The rides: ferris wheels, carousels, roller coasters.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use glam::{Vec2, Vec3, vec2, vec3};

use super::{CAROUSELS, KIND, height};
use crate::mesh::{self, Mesh, hash};
use crate::props::{Layer, Props, Thing};
use crate::ride::build::{Look, Looks, along, at, turned};

/// `home.z` of what turns: a wheel about its axle, a gondola hung on its rim, a carousel
/// about its pole, a horse on it.
const WHEEL: f32 = 1.0;
const GONDOLA: f32 = 2.0;
const DECK: f32 = 3.0;
const HORSE: f32 = 4.0;

pub(super) const CREAM: Vec3 = vec3(0.55, 0.47, 0.32);
pub(super) const RED: Vec3 = vec3(0.4, 0.045, 0.035);
pub(super) const TEAL: Vec3 = vec3(0.035, 0.2, 0.2);
pub(super) const MUSTARD: Vec3 = vec3(0.52, 0.29, 0.035);
pub(super) const BLUE: Vec3 = vec3(0.06, 0.1, 0.3);
pub(super) const RUST: Vec3 = vec3(0.17, 0.065, 0.03);

/// Ferris wheels: along the track, how far off, radius, the axle above the ground.
const WHEELS: [[f32; 4]; 2] = [[152.0, -68.0, 12.5, 14.5], [352.0, -135.0, 16.0, 18.0]];
const SPOKES: u32 = 16;

fn rotated(angle: f32, radius: f32) -> Vec3 {
    vec3(angle.cos() * radius, angle.sin() * radius, 0.0)
}

/// Two rims, spokes and the ties between them, the hub: around the origin, in x and y.
fn wheel_mesh(radius: f32) -> Mesh {
    let mut wheel = Mesh::default();
    let step = TAU / (SPOKES * 3) as f32;
    for side in [-0.9, 0.9] {
        for rim in [radius, radius * 0.8] {
            let circle: Vec<Vec3> = (0..=SPOKES * 3)
                .map(|i| rotated(i as f32 * step, rim) + Vec3::Z * side)
                .collect();
            wheel.join(&mesh::rod(&circle, 0.09, 5), at(Vec3::ZERO, Vec3::ONE), Vec3::ONE);
        }
        for i in 0..SPOKES {
            let angle = i as f32 / SPOKES as f32 * TAU;
            let spoke = [Vec3::Z * side * 0.3, rotated(angle, radius) + Vec3::Z * side];
            wheel.join(&mesh::rod(&spoke, 0.055, 4), at(Vec3::ZERO, Vec3::ONE), Vec3::ONE);
            // Zigzag between the rims.
            let half = angle + PI / SPOKES as f32;
            let brace = [
                rotated(angle, radius * 0.8) + Vec3::Z * side,
                rotated(half, radius) + Vec3::Z * side,
                rotated(angle + TAU / SPOKES as f32, radius * 0.8) + Vec3::Z * side,
            ];
            wheel.join(&mesh::rod(&brace, 0.035, 3), at(Vec3::ZERO, Vec3::ONE), Vec3::ONE);
        }
    }
    for i in 0..SPOKES {
        let angle = i as f32 / SPOKES as f32 * TAU;
        let axle = [rotated(angle, radius) - Vec3::Z * 0.9, rotated(angle, radius) + Vec3::Z * 0.9];
        wheel.join(&mesh::rod(&axle, 0.06, 4), at(Vec3::ZERO, Vec3::ONE), Vec3::ONE);
    }
    let hub = turned(Vec3::ZERO, vec3(1.6, 2.6, 1.6), Vec3::X * PI / 2.0);
    wheel.join(&mesh::tube(0.5, 14), hub, Vec3::splat(0.5));
    wheel
}

/// A gondola below its pivot at the origin: a tub, its posts and a round roof.
pub(super) fn gondola() -> Mesh {
    let ring = |points: &[(f32, f32)]| {
        let points: Vec<Vec2> = points.iter().map(|p| vec2(p.0, p.1)).collect();
        mesh::lathe(&points, 12)
    };
    let mut car = Mesh::default();
    let still = at(Vec3::ZERO, Vec3::ONE);
    let tub = ring(&[(0.0, -2.2), (0.75, -2.2), (0.95, -1.55), (0.95, -1.4), (0.86, -1.4), (0.8, -1.55), (0.0, -1.55)]);
    let roof = ring(&[(0.0, -0.28), (1.08, -0.5), (1.08, -0.42), (0.0, 0.02)]);
    car.join(&tub, still, Vec3::ONE).join(&roof, still, Vec3::splat(0.7));
    for i in 0..4 {
        let turn = i as f32 / 4.0 * TAU + PI / 4.0;
        let foot = vec3(turn.cos() * 0.86, -1.45, turn.sin() * 0.86);
        let post = [foot, vec3(foot.x, -0.42, foot.z)];
        car.join(&mesh::rod(&post, 0.035, 4), still, Vec3::splat(0.35));
    }
    car
}

/// The A-shaped legs under an axle `high` above the ground.
fn legs(high: f32, wide: f32) -> Mesh {
    let mut legs = Mesh::default();
    let still = at(Vec3::ZERO, Vec3::ONE);
    for z in [-1.7, 1.7] {
        for x in [-wide, wide] {
            let leg = [vec3(x, -high - 0.4, z * 1.6), vec3(0.0, 0.0, z)];
            legs.join(&mesh::rod(&leg, 0.22, 6), still, Vec3::ONE);
        }
        let tie = [vec3(-wide * 0.5, -high * 0.5, z * 1.3), vec3(wide * 0.5, -high * 0.5, z * 1.3)];
        legs.join(&mesh::rod(&tie, 0.1, 4), still, Vec3::ONE);
    }
    let axle = [vec3(0.0, 0.0, -1.9), vec3(0.0, 0.0, 1.9)];
    legs.join(&mesh::rod(&axle, 0.3, 8), still, Vec3::splat(0.5));
    legs
}

fn wheel(props: &mut Props, [x, z, radius, up]: [f32; 4]) {
    let axle = vec3(x, height(x, z) + up, z);
    let steel = along(KIND, at(axle, Vec3::ONE), CREAM * 0.55, [WHEEL, 0.0])
        .rough(0.6)
        .metal(0.3)
        .look(Look::Paint);
    props.add(KIND.part(), Layer::Solid, wheel_mesh(radius), vec![steel]);
    let stand = along(KIND, at(axle, Vec3::ONE), RUST * 1.3, [0.0; 2])
        .rough(0.7)
        .metal(0.4)
        .look(Look::Paint);
    props.add(KIND.part(), Layer::Solid, legs(up, radius * 0.55), vec![stand]);

    let paints = [RED, TEAL, MUSTARD, CREAM, BLUE];
    // One is gone.
    let cars = (0..SPOKES).filter(|i| *i != 6).map(|i| {
        let angle = i as f32 / SPOKES as f32 * TAU;
        let thing = at(axle, Vec3::splat(radius / 12.0));
        along(KIND, thing, paints[i as usize % paints.len()], [GONDOLA, angle])
            .rough(0.55)
            .seed(radius)
            .look(Look::Paint)
    });
    props.add(KIND.part(), Layer::Solid, gondola(), cars.collect());

    // Bulbs along both rims' front.
    let bulbs = (0..SPOKES * 6).map(|i| {
        let angle = i as f32 / (SPOKES * 6) as f32 * TAU;
        let size = Vec3::splat(0.26 + 0.1 * (radius - 12.0).max(0.0) / 4.0);
        let thing = at(axle, size);
        bulb(thing, [WHEEL, angle], i, radius).look(Look::Bulb)
    });
    props.add(KIND.part(), Layer::Bare, mesh::ball(4), bulbs.collect());
}

/// A bulb of a ride: `more` for the shader, `number` its place in the chain, `radius`
/// (as `seed`) how far out it turns.
fn bulb(by: glam::Affine3A, more: [f32; 2], number: u32, radius: f32) -> Thing {
    let colour = [vec3(1.0, 0.55, 0.14), vec3(1.0, 0.16, 0.08), vec3(1.0, 0.8, 0.42)];
    let mut thing = along(KIND, by, colour[number as usize % 3], more).glow(6.0);
    thing = thing.seed(radius + (number % 3) as f32 * 0.01);
    // Every ninth is dead.
    if hash(number as f32 * 7.7 + radius) < 0.13 {
        thing = thing.glow(0.0);
    }
    thing.metal(number as f32)
}

pub(super) fn wheels(props: &mut Props) {
    for one in WHEELS {
        wheel(props, one);
    }
}

/// A wooden horse, its head along +x, its belly at the origin.
pub(super) fn horse() -> Mesh {
    let still = at(Vec3::ZERO, Vec3::ONE);
    let mut horse = Mesh::default();
    horse
        .join(&mesh::ball(8), at(vec3(0.0, 0.0, 0.0), vec3(1.15, 0.5, 0.38)), Vec3::ONE)
        .join(&mesh::rod(&mesh::curve(&[vec3(0.4, 0.05, 0.0), vec3(0.62, 0.34, 0.0), vec3(0.72, 0.6, 0.0)], 4), 0.13, 7), still, Vec3::ONE)
        .join(&mesh::ball(6), turned(vec3(0.87, 0.62, 0.0), vec3(0.46, 0.23, 0.2), Vec3::Z * -0.55), Vec3::ONE)
        // Mane and tail in another colour.
        .join(&mesh::rod(&mesh::curve(&[vec3(0.72, 0.8, 0.0), vec3(0.52, 0.58, 0.0), vec3(0.3, 0.24, 0.0)], 4), 0.07, 5), still, Vec3::splat(0.25))
        .join(&mesh::rod(&mesh::curve(&[vec3(-0.52, 0.12, 0.0), vec3(-0.8, 0.1, 0.0), vec3(-0.88, -0.28, 0.0)], 4), 0.085, 5), still, Vec3::splat(0.25));
    for z in [-0.07, 0.07] {
        let ear = turned(vec3(0.74, 0.83, z), vec3(0.07, 0.17, 0.07), Vec3::Z * 0.2);
        horse.join(&mesh::tube(0.0, 5), ear, Vec3::ONE);
    }
    // Leaping: forelegs drawn up, hind legs stretched.
    for z in [-0.13, 0.13] {
        let fore = [vec3(0.36, -0.1, z), vec3(0.7, -0.3 + z, z), vec3(0.55, -0.62 + z, z)];
        let hind = [vec3(-0.36, -0.08, z), vec3(-0.62, -0.42, z), vec3(-0.6, -0.78 - z, z)];
        horse.join(&mesh::rod(&fore, 0.055, 5), still, Vec3::ONE);
        horse.join(&mesh::rod(&hind, 0.062, 5), still, Vec3::ONE);
    }
    horse
}

/// Deck, mast, tented roof with its scalloped skirt and crest, around the origin.
fn roof_of(radius: f32) -> [Mesh; 2] {
    let ring = |points: &[(f32, f32)], sides: u32| {
        let points: Vec<Vec2> = points.iter().map(|p| vec2(p.0, p.1)).collect();
        mesh::lathe(&points, sides)
    };
    let r = radius;
    let tent = ring(
        &[(r * 1.06, 3.65), (r * 1.08, 4.0), (r * 0.66, 4.55), (r * 0.3, 5.3), (0.12, 6.2)],
        32,
    );
    let mut wood = Mesh::default();
    let still = at(Vec3::ZERO, Vec3::ONE);
    let deck = ring(&[(0.0, 0.0), (r, 0.0), (r, 0.45), (0.0, 0.45)], 32);
    let mast = ring(&[(0.0, 0.4), (0.55, 0.4), (0.45, 4.2), (0.0, 4.2)], 16);
    let crest = ring(&[(0.0, 6.1), (0.25, 6.3), (0.05, 6.65), (0.0, 7.1)], 8);
    wood.join(&deck, still, Vec3::splat(0.55))
        .join(&mast, still, Vec3::ONE)
        .join(&crest, still, Vec3::ONE);
    for i in 0..10 {
        let turn = i as f32 / 10.0 * TAU;
        let foot = vec3(turn.cos() * r * 0.74, 0.4, turn.sin() * r * 0.74);
        let pole = [foot, foot + Vec3::Y * 3.9];
        wood.join(&mesh::rod(&pole, 0.05, 6), still, Vec3::new(1.2, 0.95, 0.5));
    }
    [tent, wood]
}

pub(super) fn carousels(props: &mut Props) {
    let mut horses = Vec::new();
    let mut bulbs = Vec::new();
    for (c, [x, z, radius]) in CAROUSELS.into_iter().enumerate() {
        let foot = vec3(x, height(x, z) - 0.1, z);
        let [tent, wood] = roof_of(radius);
        let cloth = along(KIND, at(foot, Vec3::ONE), RED, [DECK, 0.0])
            .rough(0.8)
            .seed(16.0)
            .look(Look::Canvas);
        props.add(KIND.part(), Layer::Solid, tent, vec![cloth]);
        let frame = along(KIND, at(foot, Vec3::ONE), CREAM, [DECK, 0.0])
            .rough(0.55)
            .look(Look::Paint);
        props.add(KIND.part(), Layer::Solid, wood, vec![frame]);
        for i in 0..10_u32 {
            let angle = i as f32 / 10.0 * TAU;
            let paint = [CREAM, BLUE, RED, TEAL, MUSTARD][(i as usize + c * 2) % 5];
            let thing = at(foot + Vec3::Y * 1.65, Vec3::ONE);
            horses.push(
                along(KIND, thing, paint, [HORSE, angle])
                    .rough(0.35)
                    .seed(radius * 0.74)
                    .look(Look::Paint),
            );
        }
        for i in 0..48_u32 {
            let angle = i as f32 / 48.0 * TAU;
            let thing = at(foot + Vec3::Y * 3.62, Vec3::splat(0.14));
            bulbs.push(bulb(thing, [DECK, angle], i, radius * 1.09).look(Look::Bulb));
        }
    }
    props.add(KIND.part(), Layer::Solid, horse(), horses);
    props.add(KIND.part(), Layer::Bare, mesh::ball(4), bulbs);
}

/// A coaster's rails: from and to along the track, how far off, how high its hills are.
const COASTERS: [[f32; 4]; 3] = [
    [176.0, 282.0, -46.0, 11.0],
    [-12.0, 112.0, -105.0, 17.0],
    [222.0, 318.0, -150.0, 20.0],
];

/// How high the rails run `share` of the way along.
fn hills(share: f32, high: f32) -> f32 {
    let ends = (share * PI).sin().max(0.0).powf(0.35);
    let waves = 0.55 + 0.45 * (share * TAU * 2.5 - 1.2).sin() * (1.0 - 0.4 * share);
    1.0 + ends * waves * high
}

/// Two posts below `top`, crosses between them and on to `next`.
fn trestle(top: Vec3, next: Vec3, foot: f32) -> Mesh {
    let still = at(Vec3::ZERO, Vec3::ONE);
    let mut wood = Mesh::default();
    let low = foot - 0.5 - top.y;
    for side in [-0.75, 0.75] {
        let post = [top + vec3(0.0, low, side * 1.5), top + Vec3::Z * side];
        wood.join(&mesh::rod(&post, 0.09, 4), still, Vec3::ONE);
    }
    for level in 0..((top.y - foot) / 3.5) as u32 {
        let y = foot + level as f32 * 3.5;
        let brace = [vec3(top.x, y, 0.75), vec3(next.x, (y + 3.5).min(next.y), 0.75)];
        wood.join(&mesh::rod(&brace, 0.045, 3), still, Vec3::splat(0.8));
        if y + 3.5 < next.y.min(top.y) {
            let bar = [vec3(top.x, y + 3.5, 0.75), vec3(next.x, y + 3.5, 0.75)];
            wood.join(&mesh::rod(&bar, 0.05, 3), still, Vec3::splat(0.8));
        }
    }
    wood
}

pub(super) fn coasters(props: &mut Props) {
    let still = at(Vec3::ZERO, Vec3::ONE);
    for (n, [from, to, z, high]) in COASTERS.into_iter().enumerate() {
        const PIECE: f32 = 12.0;
        let long = to - from;
        let count = (long / PIECE).ceil() as u32;
        // Each piece by itself, placed at its middle: one mesh would not wrap round.
        for piece in 0..count {
            let a = from + piece as f32 * long / count as f32;
            let wide = long / count as f32;
            let middle = a + wide / 2.0;
            let foot = height(middle, z);
            let up = |x: f32| foot + hills((x - from) / long, high);
            let line: Vec<Vec3> = (0..=8)
                .map(|i| {
                    let x = a + wide * i as f32 / 8.0;
                    vec3(x - middle, up(x), 0.0)
                })
                .collect();
            let mut track = Mesh::default();
            let mut wood = Mesh::default();
            for side in [-0.65, 0.65] {
                let rail: Vec<Vec3> = line.iter().map(|p| *p + Vec3::Z * side).collect();
                track.join(&mesh::rod(&rail, 0.11, 5), still, Vec3::ONE);
            }
            for p in line.iter().skip(1) {
                let tie = [*p - Vec3::Z * 0.8, *p + Vec3::Z * 0.8];
                track.join(&mesh::rod(&tie, 0.06, 3), still, Vec3::splat(0.6));
            }
            for i in [0, 4] {
                wood.join(&trestle(line[i], line[i + 4], foot), still, Vec3::ONE);
            }
            let layer = if n == 0 { Layer::Solid } else { Layer::Bare };
            let by = at(vec3(middle, 0.0, z), Vec3::ONE);
            let steel = along(KIND, by, RED * 0.8, [0.0; 2]).rough(0.5).metal(0.5).look(Look::Paint);
            props.add(KIND.part(), layer, track, vec![steel]);
            let timber = along(KIND, by, CREAM * 0.6, [0.0; 2]).rough(0.8).look(Look::Paint);
            props.add(KIND.part(), layer, wood, vec![timber]);
        }
    }
    stuck_train(props);
}

/// Three cars that stopped on the first hill of the near coaster.
fn stuck_train(props: &mut Props) {
    let [from, to, z, high] = COASTERS[0];
    let cars = (0..3).map(|i| {
        let x = from + (to - from) * 0.24 + i as f32 * 2.3;
        let share = (x - from) / (to - from);
        let middle = from + (to - from) * 0.24;
        let y = height(middle, z) + hills(share, high);
        let slope = (hills(share + 0.005, high) - hills(share - 0.005, high)) / (0.01 * (to - from));
        let by = turned(vec3(x, y + 0.15, z), Vec3::ONE, Vec3::Z * slope.atan());
        let paint = [MUSTARD, TEAL, RED][i];
        along(KIND, by, paint, [0.0; 2]).rough(0.35).seed(x).look(Look::Paint)
    });
    props.add(KIND.part(), Layer::Solid, coaster_car(), cars.collect());
}

fn coaster_car() -> Mesh {
    let still = at(Vec3::ZERO, Vec3::ONE);
    let bar = mesh::block(0.15);
    let mut car = Mesh::default();
    car.join(&bar, at(vec3(0.0, 0.42, 0.0), vec3(1.9, 0.5, 1.25)), Vec3::ONE)
        .join(&mesh::ball(8), at(vec3(0.85, 0.5, 0.0), vec3(0.85, 0.7, 1.2)), Vec3::ONE);
    for x in [-0.8, 0.05] {
        car.join(&bar, at(vec3(x, 0.8, 0.0), vec3(0.2, 0.36, 1.15)), Vec3::splat(0.7));
    }
    for x in [-0.65, 0.65] {
        for z in [-0.68, 0.68] {
            let wheel = turned(vec3(x, 0.14, z), vec3(0.36, 0.14, 0.36), Vec3::X * FRAC_PI_2);
            car.join(&mesh::tube(1.0, 10), wheel, Vec3::splat(0.12));
        }
    }
    let grip = [vec3(0.55, 0.65, -0.6), vec3(0.45, 0.95, -0.5), vec3(0.45, 0.95, 0.5), vec3(0.55, 0.65, 0.6)];
    car.join(&mesh::rod(&grip, 0.04, 5), still, Vec3::splat(0.4));
    car
}
