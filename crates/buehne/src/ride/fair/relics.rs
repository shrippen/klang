//! What was left lying: benches, barrels, fences, a fallen gondola, horses in the grass,
//! bumper cars, balloons still tied.

use std::f32::consts::{FRAC_PI_2, TAU};

use glam::{Vec2, Vec3, vec2, vec3};

use super::rides::{BLUE, CREAM, MUSTARD, RED, RUST, TEAL, gondola, horse};
use super::{KIND, height};
use crate::mesh::{self, Mesh, hash};
use crate::props::{Layer, Props, Thing};
use crate::ride::build::{Look, Looks, along, at, turned};
use crate::ride::world::PERIOD;

/// `home.z` of what the wind moves.
const STIRS: f32 = 5.0;
const PAINTS: [Vec3; 5] = [RED, TEAL, MUSTARD, BLUE, CREAM];

/// `count` places along the period between `near` and `far`, each with two numbers of chance.
fn spots(count: u32, [near, far]: [f32; 2], salt: f32) -> impl Iterator<Item = (Vec3, f32, f32)> {
    (0..count).map(move |i| {
        let n = i as f32 * 4.71 + salt;
        let x = (i as f32 + 0.8 * hash(n)) * PERIOD / count as f32;
        let z = near + (far - near) * hash(n + 1.0);
        (vec3(x, height(x, z), z), hash(n + 2.0), hash(n + 3.0))
    })
}

/// Thing in weathered paint, `size` times a mesh, turned by `way` (radians about x, y, z).
fn painted(place: Vec3, size: Vec3, way: Vec3, colour: Vec3) -> Thing {
    along(KIND, turned(place, size, way), colour, [0.0; 2])
        .rough(0.6)
        .seed(place.x * 0.37)
        .look(Look::Paint)
}

fn bench() -> Mesh {
    let bar = mesh::block(0.02);
    let mut bench = Mesh::default();
    for (y, z) in [(0.46, -0.14), (0.46, 0.02), (0.46, 0.18), (0.72, -0.3), (0.94, -0.34)] {
        bench.join(&bar, at(vec3(0.0, y, z), vec3(1.8, 0.05, 0.13)), Vec3::ONE);
    }
    for x in [-0.78, 0.78] {
        for z in [-0.24, 0.2] {
            bench.join(&bar, at(vec3(x, 0.22, z), vec3(0.08, 0.46, 0.08)), Vec3::splat(0.3));
        }
        bench.join(&bar, at(vec3(x, 0.72, -0.31), vec3(0.08, 0.6, 0.08)), Vec3::splat(0.3));
    }
    bench
}

fn barrel() -> Mesh {
    let points: Vec<Vec2> = [
        (0.0, 0.0),
        (0.34, 0.0),
        (0.39, 0.12),
        (0.38, 0.15),
        (0.44, 0.45),
        (0.38, 0.75),
        (0.39, 0.78),
        (0.34, 0.9),
        (0.3, 0.86),
        (0.0, 0.86),
    ]
    .map(|p| vec2(p.0, p.1))
    .to_vec();
    mesh::lathe(&points, 16)
}

/// A car of the autodrome: a fat bumper, a shell, a pole with its contact.
fn bumper() -> Mesh {
    let still = at(Vec3::ZERO, Vec3::ONE);
    let ring: Vec<Vec3> = (0..=24)
        .map(|i| {
            let a = i as f32 / 24.0 * TAU;
            vec3(a.cos() * 0.95, 0.28, a.sin() * 0.62)
        })
        .collect();
    let mut car = Mesh::default();
    car.join(&mesh::rod(&ring, 0.13, 8), still, Vec3::splat(0.12))
        .join(&mesh::ball(10), at(vec3(0.0, 0.33, 0.0), vec3(1.75, 0.55, 1.1)), Vec3::ONE)
        .join(&mesh::ball(8), at(vec3(0.45, 0.55, 0.0), vec3(0.8, 0.4, 0.75)), Vec3::ONE)
        .join(&mesh::rod(&[vec3(-0.65, 0.4, 0.0), vec3(-0.72, 2.1, 0.0)], 0.022, 5), still, Vec3::splat(0.6))
        .join(&mesh::ball(4), at(vec3(-0.72, 2.1, 0.0), Vec3::splat(0.12)), Vec3::splat(0.6));
    car
}

fn picket() -> Mesh {
    let bar = mesh::block(0.015);
    let mut fence = Mesh::default();
    for i in 0..9 {
        let n = i as f32 * 1.9;
        // Some are missing.
        if i == 5 {
            continue;
        }
        let x = i as f32 * 0.27;
        let high = 0.85 + 0.12 * hash(n);
        let lean = Vec3::Z * (hash(n + 1.0) - 0.5) * 0.22;
        fence.join(&bar, turned(vec3(x, high / 2.0, 0.0), vec3(0.11, high, 0.035), lean), Vec3::ONE);
        let tip = turned(vec3(x - lean.z * high / 2.0, high, 0.0), vec3(0.078, 0.078, 0.03), lean + Vec3::Z * 0.785);
        fence.join(&bar, tip, Vec3::ONE);
    }
    for y in [0.25, 0.65] {
        fence.join(&bar, at(vec3(1.08, y, -0.04), vec3(2.4, 0.08, 0.035)), Vec3::splat(0.6));
    }
    fence
}

fn furniture(props: &mut Props) {
    let benches = spots(19, [-9.0, -14.0], 3.0).map(|(place, a, b)| {
        let tipped = if b < 0.2 { -FRAC_PI_2 * 0.9 } else { 0.0 };
        let way = vec3(tipped, (a - 0.5) * 1.3, 0.0);
        painted(place - Vec3::Y * 0.04, Vec3::ONE, way, PAINTS[(a * 4.9) as usize] * 0.8)
    });
    props.add(KIND.part(), Layer::Solid, bench(), benches.collect());

    let barrels = spots(34, [-6.5, -24.0], 71.0).map(|(place, a, b)| {
        let lies = b < 0.4;
        let way = if lies { vec3(FRAC_PI_2, a * TAU, 0.0) } else { vec3(0.0, a * TAU, 0.0) };
        let lift = if lies { 0.36 } else { -0.05 };
        painted(place + Vec3::Y * lift, Vec3::splat(0.8 + 0.3 * a), way, PAINTS[(b * 4.9) as usize] * 0.8)
    });
    props.add(KIND.part(), Layer::Bare, barrel(), barrels.collect());

    let fences = spots(46, [-7.2, -8.6], 131.0).filter(|(_, _, b)| *b > 0.35).map(|(place, a, _)| {
        let way = vec3((a - 0.5) * 0.35, (a - 0.5) * 0.3, 0.0);
        painted(place - Vec3::Y * 0.08, Vec3::ONE, way, CREAM * 0.75)
    });
    props.add(KIND.part(), Layer::Bare, picket(), fences.collect());

    let crates = spots(52, [-8.0, -30.0], 211.0).map(|(place, a, b)| {
        let size = 0.35 + 0.4 * a;
        let way = vec3((b - 0.5) * 0.3, b * TAU, (a - 0.5) * 0.3);
        painted(place + Vec3::Y * size * 0.4, Vec3::splat(size), way, RUST * (1.0 + 1.5 * b))
    });
    props.add(KIND.part(), Layer::Bare, mesh::block(0.06), crates.collect());
}

fn lost_rides(props: &mut Props) {
    let cars = spots(11, [-8.5, -26.0], 307.0).map(|(place, a, b)| {
        let way = vec3((b - 0.5) * 0.25, a * TAU, (a - 0.5) * 0.2);
        painted(place - Vec3::Y * 0.06, Vec3::ONE, way, PAINTS[(b * 4.9) as usize])
    });
    props.add(KIND.part(), Layer::Bare, bumper(), cars.collect());

    // Gondolas that fell and lie on their sides.
    let fallen = spots(7, [-9.5, -18.0], 401.0).map(|(place, a, b)| {
        let way = vec3((a - 0.5) * 0.3, b * TAU, 1.3 + 0.4 * a);
        let aside = turned(Vec3::ZERO, Vec3::ONE, way).transform_point3(vec3(0.0, -1.3, 0.0));
        painted(place - vec3(aside.x, aside.y - 0.7, aside.z), Vec3::ONE, way, PAINTS[(b * 4.9) as usize])
    });
    props.add(KIND.part(), Layer::Solid, gondola(), fallen.collect());

    let horses = spots(9, [-7.0, -13.0], 503.0).map(|(place, a, b)| {
        let way = vec3(1.35 - 2.7 * f32::from(b > 0.5), a * TAU, 0.0);
        painted(place + Vec3::Y * 0.3, Vec3::ONE, way, PAINTS[(a * 4.9) as usize])
    });
    props.add(KIND.part(), Layer::Bare, horse(), horses.collect());
}

/// Bunches of balloons tied to what still stands, a few gone slack.
fn balloons(props: &mut Props) {
    let still = at(Vec3::ZERO, Vec3::ONE);
    let mut strings = Mesh::default();
    let mut skins = Vec::new();
    for (place, a, _) in spots(13, [-10.0, -20.0], 601.0) {
        strings = Mesh::default();
        for k in 0..6 {
            let n = a * 40.0 + k as f32;
            let head = vec3((hash(n) - 0.5) * 1.1, 1.7 + 0.8 * hash(n + 1.0), (hash(n + 2.0) - 0.5) * 0.8);
            strings.join(&mesh::rod(&[Vec3::ZERO, head * 0.5 + Vec3::X * 0.06, head], 0.006, 3), still, Vec3::ONE);
            let by = turned(place + head + Vec3::Y * 0.2, vec3(0.34, 0.43, 0.34), vec3(head.z * 0.4, 0.0, -head.x * 0.4));
            let skin = along(KIND, by, PAINTS[(hash(n + 3.0) * 3.99) as usize] * 1.6, [STIRS, a])
                .rough(0.18)
                .look(Look::Paint);
            skins.push(skin.seed(0.0));
        }
    }
    let ties = spots(13, [-10.0, -20.0], 601.0).map(|(place, _, _)| {
        along(KIND, at(place, Vec3::ONE), Vec3::splat(0.25), [0.0; 2]).rough(0.6)
    });
    props.add(KIND.part(), Layer::Bare, strings, ties.collect());
    props.add(KIND.part(), Layer::Solid, mesh::ball(8), skins);
}

pub(super) fn relics(props: &mut Props) {
    furniture(props);
    lost_rides(props);
    balloons(props);
}
