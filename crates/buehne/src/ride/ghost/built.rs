//! What people left in the ghost forest: gravestones, an iron fence, lanterns, the house
//! with one light.

use std::f32::consts::{FRAC_PI_4, PI, TAU};

use glam::{Vec2, Vec3, vec2, vec3};

use super::{HOUSE, KIND, YARDS, height, path};
use crate::light::{Lamp, kelvin, smoothstep};
use crate::mesh::{self, Mesh, hash};
use crate::props::{Layer, Props, Thing};
use crate::ride::build::{Look, Looks, along, at, turned};
use crate::ride::world::{Here, PERIOD};
use crate::shape;

const STONE: Vec3 = vec3(0.17, 0.19, 0.18);
/// Where the fence runs, before the graves.
const FENCE: f32 = -11.5;
/// From one lantern to the next, within the graveyards.
const LANTERNS: f32 = 21.0;

/// Whose foot is at the origin: a slab with a round head, a cross, an obelisk, a broad
/// stone with a gable.
fn stones() -> [Mesh; 4] {
    let mut head: Vec<Vec2> = vec![vec2(-0.34, -0.2), vec2(0.34, -0.2)];
    head.extend((0..=10).map(|i| {
        let a = i as f32 / 10.0 * PI;
        vec2(0.34 * a.cos(), 0.75 + 0.34 * a.sin())
    }));
    let mut slab = shape::push(&head, 0.16);
    slab.join(
        &mesh::block(0.2),
        at(vec3(0.0, 0.02, 0.08), vec3(0.85, 0.18, 0.3)),
        Vec3::splat(0.8),
    );

    let bar = mesh::block(0.12);
    let mut cross = Mesh::default();
    cross
        .join(&bar, at(vec3(0.0, 0.55, 0.0), vec3(0.18, 1.4, 0.14)), Vec3::ONE)
        .join(&bar, at(vec3(0.0, 0.88, 0.0), vec3(0.72, 0.17, 0.13)), Vec3::ONE)
        .join(&bar, at(vec3(0.0, 0.0, 0.0), vec3(0.55, 0.22, 0.4)), Vec3::splat(0.8));

    let mut obelisk = Mesh::default();
    let shaft = turned(vec3(0.0, 1.05, 0.0), vec3(0.55, 1.6, 0.55), Vec3::Y * FRAC_PI_4);
    let tip = turned(vec3(0.0, 2.02, 0.0), vec3(0.36, 0.34, 0.36), Vec3::Y * FRAC_PI_4);
    obelisk
        .join(&mesh::tube(0.33, 4), shaft, Vec3::ONE)
        .join(&mesh::tube(0.0, 4), tip, Vec3::ONE)
        .join(&bar, at(vec3(0.0, 0.1, 0.0), vec3(0.7, 0.4, 0.7)), Vec3::splat(0.8));

    let gable = [
        vec2(-0.55, -0.2),
        vec2(0.55, -0.2),
        vec2(0.55, 0.6),
        vec2(0.42, 0.7),
        vec2(0.0, 0.98),
        vec2(-0.42, 0.7),
        vec2(-0.55, 0.6),
    ];
    let broad = shape::push(&gable, 0.22);
    [slab, cross, obelisk, broad]
}

/// Rows of graves in the two yards, none straight.
pub(super) fn graves(props: &mut Props) {
    let mut things: [Vec<Thing>; 4] = Default::default();
    for (yard, [from, to]) in YARDS.into_iter().enumerate() {
        let columns = ((to - from) / 2.3) as u32;
        for (column, row) in (0..columns).flat_map(|c| (0..6).map(move |r| (c, r))) {
            let n = (yard as u32 * 997 + column * 13 + row) as f32 * 1.91;
            if hash(n) < 0.34 {
                continue;
            }
            let x = from + column as f32 * 2.3 + (hash(n + 1.0) - 0.5) * 1.5;
            let z = -13.2 - row as f32 * 3.4 - (hash(n + 2.0) - 0.5) * 1.8;
            if (z - path(x)).abs() < 1.4 {
                continue;
            }
            let size = 0.7 + 0.55 * hash(n + 3.0);
            let sunk = hash(n + 7.0) * 0.25;
            let by = turned(
                vec3(x, height(x, z) - sunk, z),
                Vec3::splat(size),
                vec3(
                    (hash(n + 4.0) - 0.5) * 0.3,
                    (hash(n + 5.0) - 0.5) * 0.7,
                    (hash(n + 6.0) - 0.5) * 0.36,
                ),
            );
            let tint = STONE * (0.6 + 0.7 * hash(n + 8.0));
            let which = [0, 0, 0, 1, 1, 2, 3][(hash(n + 9.0) * 6.99) as usize];
            things[which].push(along(KIND, by, tint, [0.0, hash(n + 10.0)]).rough(0.8).look(Look::Stone));
        }
    }
    for (mesh, things) in stones().into_iter().zip(things) {
        props.add(KIND.part(), Layer::Solid, mesh, things);
    }
}

/// A bay of iron fence with its post.
fn bay() -> Mesh {
    const WIDE: f32 = 2.2;
    let mut bay = Mesh::default();
    let bar = mesh::block(0.1);
    let rod = mesh::tube(0.5, 5);
    let spear = mesh::tube(0.0, 4);
    for i in 0..9 {
        let x = i as f32 * WIDE / 9.0;
        let tall = if i == 0 { 1.55 } else { 1.15 };
        let thick = if i == 0 { 0.11 } else { 0.035 };
        bay.join(&rod, at(vec3(x, tall / 2.0 - 0.1, 0.0), vec3(thick, tall, thick)), Vec3::ONE)
            .join(&spear, at(vec3(x, tall - 0.02, 0.0), vec3(thick * 2.4, 0.16, thick * 2.4)), Vec3::ONE);
    }
    for y in [0.2, 0.86] {
        bay.join(&bar, at(vec3(WIDE / 2.0, y, 0.0), vec3(WIDE, 0.045, 0.03)), Vec3::ONE);
    }
    bay
}

pub(super) fn fence(props: &mut Props) {
    let bays = YARDS.into_iter().flat_map(|[from, to]| {
        let count = ((to - from) / 2.2) as u32;
        (0..count).filter_map(move |i| {
            let x = from + i as f32 * 2.2;
            // Fallen in places.
            if hash(x * 3.0) < 0.12 {
                return None;
            }
            let by = turned(
                vec3(x, height(x, FENCE) - 0.05, FENCE),
                Vec3::ONE,
                vec3((hash(x) - 0.5) * 0.18, 0.0, (hash(x + 1.0) - 0.5) * 0.06),
            );
            Some(along(KIND, by, vec3(0.03, 0.035, 0.038), [0.0; 2]).rough(0.45).metal(0.8))
        })
    });
    let bays: Vec<Thing> = bays.collect();
    props.add(KIND.part(), Layer::Solid, bay(), bays);
}

/// Where the lanterns stand: along the track and depth.
fn lantern_places() -> impl Iterator<Item = [f32; 2]> {
    (0..(PERIOD / LANTERNS) as u32).filter_map(|i| {
        let x = (i as f32 + 0.5) * LANTERNS;
        let z = path(x) - 1.6;
        super::in_yard(x).then_some([x, z])
    })
}

pub(super) fn lanterns(props: &mut Props) {
    let mut post = Mesh::default();
    let bar = mesh::block(0.1);
    post.join(&mesh::tube(0.3, 6), at(vec3(0.0, 1.0, 0.0), vec3(0.14, 2.2, 0.14)), Vec3::ONE)
        .join(&bar, at(vec3(0.0, 2.12, 0.0), vec3(0.34, 0.05, 0.34)), Vec3::ONE)
        .join(&mesh::tube(0.0, 4), turned(vec3(0.0, 2.66, 0.0), vec3(0.5, 0.26, 0.5), Vec3::Y * FRAC_PI_4), Vec3::ONE);
    for (x, z) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
        post.join(&bar, at(vec3(x * 0.13, 2.33, z * 0.13), vec3(0.025, 0.42, 0.025)), Vec3::ONE);
    }
    let foot = |[x, z]: [f32; 2]| vec3(x, height(x, z) - 0.05, z);
    let posts = lantern_places().map(|p| {
        along(KIND, at(foot(p), Vec3::ONE), vec3(0.04, 0.045, 0.045), [0.0; 2])
            .rough(0.4)
            .metal(0.8)
    });
    props.add(KIND.part(), Layer::Solid, post, posts.collect());
    let flames = lantern_places().map(|p| {
        let by = at(foot(p) + Vec3::Y * 2.33, vec3(0.2, 0.34, 0.2));
        along(KIND, by, vec3(1.0, 0.5, 0.14), [0.0; 2])
            .glow(5.0)
            .seed(hash(p[0]))
            .look(Look::Flame)
    });
    props.add(KIND.part(), Layer::Bare, mesh::block(0.3), flames.collect());
}

/// The house's lit window, from its foot.
const LIT: Vec3 = vec3(1.45, 4.35, 3.2);

fn house_foot() -> Vec3 {
    let [x, z] = HOUSE;
    vec3(x, height(x, z) - 0.3, z)
}

fn roof() -> Mesh {
    shape::push(&[vec2(-0.57, 0.0), vec2(0.57, 0.0), vec2(0.0, 0.62)], 1.0)
}

/// Body, wing, tower, porch and chimneys: (middle, size) from the foot.
fn walls() -> [(Vec3, Vec3); 9] {
    [
        (vec3(0.0, 2.8, 0.0), vec3(6.4, 5.6, 6.0)),
        (vec3(-4.6, 1.9, 0.4), vec3(3.4, 3.8, 4.6)),
        (vec3(4.3, 4.4, 0.6), vec3(2.6, 8.8, 2.8)),
        // Chimneys.
        (vec3(-2.0, 8.6, -0.6), vec3(0.6, 2.6, 0.6)),
        (vec3(-5.4, 5.5, 0.0), vec3(0.5, 2.2, 0.5)),
        // The porch's posts and roof, the steps.
        (vec3(-2.7, 1.3, 4.1), vec3(0.16, 2.6, 0.16)),
        (vec3(0.5, 1.3, 4.1), vec3(0.16, 2.6, 0.16)),
        (vec3(-1.1, 2.7, 3.6), vec3(3.9, 0.18, 1.7)),
        (vec3(-1.1, 0.3, 3.9), vec3(3.6, 0.4, 2.0)),
    ]
}

/// Dark windows on the front faces.
fn windows() -> [Vec3; 8] {
    [
        vec3(-1.6, 4.35, 3.03),
        vec3(-1.9, 1.5, 3.03),
        vec3(1.6, 1.5, 3.03),
        vec3(-5.4, 2.1, 2.73),
        vec3(-3.9, 2.1, 2.73),
        vec3(4.3, 2.4, 2.03),
        vec3(4.3, 4.8, 2.03),
        vec3(4.3, 7.3, 2.03),
    ]
}

/// The house on its knoll: crooked, dark but for one window upstairs.
pub(super) fn house(props: &mut Props) {
    let foot = house_foot();
    let timber = vec3(0.07, 0.065, 0.08);
    let part = |place: Vec3, size: Vec3, tint: Vec3| {
        along(KIND, at(foot + place, size), tint, [0.0; 2]).rough(0.85).look(Look::Manor)
    };
    let walls = walls().map(|(place, size)| part(place, size, timber));
    props.add(KIND.part(), Layer::Solid, mesh::block(0.004), walls.to_vec());

    let slate = vec3(0.045, 0.05, 0.07);
    let gables = [
        (vec3(0.0, 5.55, -3.4), vec3(6.6, 5.4, 6.8)),
        (vec3(-4.6, 3.75, -2.2), vec3(3.5, 3.0, 5.2)),
    ];
    let roofs = gables.map(|(place, size)| part(place, size, slate));
    props.add(KIND.part(), Layer::Solid, roof(), roofs.to_vec());
    let spire = turned(foot + vec3(4.3, 10.6, 0.6), vec3(4.1, 3.8, 4.1), Vec3::Y * FRAC_PI_4);
    let spire = along(KIND, spire, slate, [0.0; 2]).rough(0.7).look(Look::Manor);
    props.add(KIND.part(), Layer::Solid, mesh::tube(0.0, 4), vec![spire]);

    let dark = windows().map(|place| part(place, vec3(0.8, 1.25, 0.06), vec3(0.01, 0.012, 0.018)).rough(0.15));
    props.add(KIND.part(), Layer::Bare, mesh::block(0.02), dark.to_vec());
    let lit = along(KIND, at(foot + LIT, vec3(0.85, 1.25, 0.08)), vec3(1.0, 0.55, 0.16), [0.0; 2])
        .glow(4.5)
        .look(Look::Flame);
    let door = along(KIND, at(foot + vec3(-1.1, 1.3, 3.03), vec3(1.0, 2.0, 0.05)), vec3(0.015, 0.01, 0.01), [0.0; 2]);
    props.add(KIND.part(), Layer::Bare, mesh::block(0.02), vec![lit, door]);
}

/// The light of the lanterns and of the window.
pub(super) fn lamps(here: &Here, weight: &dyn Fn(f32) -> f32, lamps: &mut Vec<Lamp>) {
    let warm = kelvin(1900.0);
    let window = house_foot() + LIT + vec3(0.0, 0.0, 0.7);
    let x = here.nearest(window.x);
    if x.abs() < 70.0 {
        let much = 16.0 * weight(x) * (1.0 - smoothstep(55.0, 70.0, x.abs()));
        lamps.push(Lamp::bulb(vec3(x, window.y, window.z), 9.0, warm * much).halo(0.35));
    }
    for [along, z] in lantern_places() {
        let x = here.nearest(along);
        let near = 1.0 - smoothstep(16.0, 26.0, x.abs());
        if near <= 0.0 {
            continue;
        }
        // A flame that wavers a little.
        let wavers = 1.0 + 0.08 * (here.time.rem_euclid(TAU) * 7.0 + along).sin();
        let place = vec3(x, height(along, z) + 2.3, z);
        lamps.push(Lamp::bulb(place, 8.0, warm * (9.0 * near * wavers * weight(x))).halo(0.2));
    }
}
