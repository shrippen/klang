//! The ghost forest's ground, its bare trees, roots, bushes and dead grass.

use std::f32::consts::TAU;

use glam::{Affine3A, Quat, Vec3, vec2, vec3};

use super::{HOUSE, KIND, apart, height, in_yard, path, rugged};
use crate::light::smoothstep;
use crate::mesh::{self, Mesh, hash};
use crate::props::{Layer, Props, Thing};
use crate::ride::build::{Look, Looks, along, at, turned};
use crate::ride::world::PERIOD;

/// `home.z` of what lies on the ground: it sinks with it, place by place.
const GROUNDED: f32 = -1.0;
const FARTHEST: f32 = 190.0;

/// The ground in pieces that move with the track.
pub(super) fn ground(props: &mut Props) {
    const PIECE: f32 = 30.0;
    const STEP: f32 = 1.5;
    let wide = (PIECE / STEP) as u32;
    let mut deep = vec![2.0_f32];
    while *deep.last().unwrap_or(&0.0) > -FARTHEST {
        let z = *deep.last().unwrap_or(&0.0);
        deep.push(z - (1.0 + (-z).max(0.0) * 0.045));
    }
    for i in 0..(PERIOD / PIECE) as u32 {
        let from = i as f32 * PIECE;
        let mut piece = Mesh::default();
        for &z in deep.iter().rev() {
            for c in 0..=wide {
                let x = from + c as f32 * STEP;
                let across = vec3(1.4, height(x + 0.7, z) - height(x - 0.7, z), 0.0);
                let back = vec3(0.0, height(x, z - 0.7) - height(x, z + 0.7), -1.4);
                let normal = across.cross(back).normalize_or(Vec3::Y);
                piece.corner(vec3(x, height(x, z), z), normal, vec2(x, z - path(x)));
            }
        }
        mesh::grid(&mut piece, 0, wide + 1, deep.len() as u32);
        for corner in &mut piece.corners {
            corner.hub = vec3(from + PIECE / 2.0, 0.0, 0.0);
        }
        let first = [0, 1, 2].map(|i| piece.corners[piece.order[i] as usize].at);
        if (first[1] - first[0]).cross(first[2] - first[0]).y < 0.0 {
            piece.order.chunks_mut(3).for_each(|t| t.swap(1, 2));
        }
        let thing = along(KIND, at(Vec3::ZERO, Vec3::ONE), Vec3::ONE, [GROUNDED, 0.0])
            .rough(0.95)
            .look(Look::Soil);
        props.add(KIND.part(), Layer::Bare, piece, vec![thing]);
    }
}

/// Chance for a tree as it grows: the same tree for the same seed.
struct Chance(f32);

impl Chance {
    fn next(&mut self) -> f32 {
        self.0 += 1.618_034;
        hash(self.0)
    }

    fn any(&mut self) -> Vec3 {
        let turn = self.next() * TAU;
        let up = self.next() * 2.0 - 1.0;
        let out = (1.0 - up * up).sqrt();
        vec3(turn.cos() * out, up, turn.sin() * out)
    }
}

/// A limb along `line` (places and thickness), with rings of `sides`.
fn limb(tree: &mut Mesh, line: &[(Vec3, f32)], sides: u32) {
    let first = tree.corners.len() as u32;
    let last = line.len() - 1;
    let mut side = (line[1].0 - line[0].0).normalize_or(Vec3::Y).any_orthonormal_vector();
    let mut long = 0.0;
    for (i, &(place, wide)) in line.iter().enumerate() {
        let way = (line[(i + 1).min(last)].0 - line[i.saturating_sub(1)].0).normalize_or(Vec3::Y);
        side = side.reject_from(way).normalize_or(side);
        let up = way.cross(side);
        long += line[i.saturating_sub(1)].0.distance(place);
        for s in 0..=sides {
            let (sin, cos) = (s as f32 / sides as f32 * TAU).sin_cos();
            let out = side * cos + up * sin;
            tree.corner(place + out * wide, out, vec2(s as f32 / sides as f32, long));
        }
    }
    for ring in 0..last as u32 {
        for s in 0..sides {
            let a = first + ring * (sides + 1) + s;
            let b = a + sides + 1;
            tree.order.extend([a, a + 1, b + 1, a, b + 1, b]);
        }
    }
}

/// A branch being grown.
struct Shoot {
    from: Vec3,
    way: Vec3,
    long: f32,
    wide: f32,
    depth: u32,
    /// No twig is thinner: a far one would flicker.
    least: f32,
}

/// Grows `shoot` and what forks off it, down to depth 0. `perches`: where a bird may sit.
fn branch(tree: &mut Mesh, chance: &mut Chance, shoot: Shoot, perches: &mut Vec<Vec3>) {
    let Shoot {
        from,
        way,
        long,
        wide,
        depth,
        least,
    } = shoot;
    let joints = 2 + depth.min(3);
    let mut line = vec![(from, wide)];
    let (mut place, mut heading) = (from, way);
    for i in 1..=joints {
        // Kinked like old wood, and reaching up again.
        heading = (heading + chance.any() * 0.5 + Vec3::Y * 0.12).normalize_or(way);
        place += heading * long / joints as f32;
        line.push((place, (wide * (1.0 - 0.62 * i as f32 / joints as f32)).max(least)));
    }
    limb(tree, &line, [3, 3, 4, 6, 8][depth.min(4) as usize]);
    if depth == 3 {
        perches.push(line[line.len() / 2].0);
    }
    if depth == 0 {
        return;
    }
    let forks = 3;
    for f in 0..forks {
        let along = 1 + ((f as f32 + chance.next()) / forks as f32 * joints as f32) as usize;
        let (start, thick) = line[along.min(line.len() - 1)];
        let aside = way.cross(chance.any()).normalize_or(Vec3::X);
        let child = (way * 0.45 + aside * (0.6 + 0.6 * chance.next()) + Vec3::Y * 0.2).normalize();
        let child = Shoot {
            from: start,
            way: child,
            long: long * (0.5 + 0.28 * chance.next()),
            wide: thick * 0.68,
            depth: depth - 1,
            least,
        };
        branch(tree, chance, child, perches);
    }
}

/// A bare tree about seven metres high, its foot at the origin; `depth` how far it forks.
fn tree(seed: f32, depth: u32, perches: &mut Vec<Vec3>) -> Mesh {
    // By how far off the forks of this depth stand.
    let least = [0.06, 0.06, 0.045, 0.022, 0.006][depth.min(4) as usize];
    let mut chance = Chance(seed * 17.3);
    let mut tree = Mesh::default();
    // Some squat and crooked, some tall and thin.
    let slim = chance.next();
    let lean = vec3(chance.next() - 0.5, 1.1 + 2.2 * slim, (chance.next() - 0.5) * 0.6).normalize();
    let trunk = Shoot {
        from: vec3(0.0, -0.3, 0.0),
        way: lean,
        long: 3.6 + 3.4 * slim,
        wide: 0.54 - 0.2 * slim,
        depth,
        least,
    };
    branch(&mut tree, &mut chance, trunk, perches);
    // Roots that grip the ground.
    for i in 0..5 {
        let turn = (i as f32 + chance.next() * 0.7) / 5.0 * TAU;
        let out = vec3(turn.cos(), 0.0, turn.sin());
        let reach = 0.8 + 0.8 * chance.next();
        let line = [
            (vec3(0.0, 0.55, 0.0) + out * 0.12, 0.2),
            (out * reach * 0.5 + Vec3::Y * 0.1, 0.12),
            (out * reach - Vec3::Y * 0.3, 0.03),
        ];
        limb(&mut tree, &line, 4);
    }
    tree
}

/// Thins woods out in places: clearings, the graveyards, the house's knoll.
fn wooded(x: f32, z: f32) -> bool {
    let [hx, hz] = HOUSE;
    if (apart(x, hx) / 15.0).powi(2) + ((z - hz) / 22.0).powi(2) < 1.0 {
        return false;
    }
    // Sight of the house from the line.
    if apart(x, hx).abs() < 8.0 && z > hz {
        return false;
    }
    let dense = rugged(x, z, 13.0);
    let needed = if in_yard(x) && z > -34.0 { 0.6 } else { 0.43 };
    dense > needed
}

/// Where trees stand: `count` tries from `near` to `far`, `size` times as high.
fn stand_of(count: u32, [near, far]: [f32; 2], size: [f32; 2], salt: f32) -> Vec<Thing> {
    let place = |i: u32| {
        let n = i as f32 * 3.17 + salt;
        let x = (i as f32 + hash(n)) * PERIOD / count as f32;
        let z = near + (far - near) * (i as f32 * 0.618_034 + hash(n + 1.0) * 0.2).rem_euclid(1.0);
        if !wooded(x, z) || (z - path(x)).abs() < 2.2 {
            return None;
        }
        let big = size[0] + size[1] * hash(n + 2.0).powi(2);
        let lean = (hash(n + 4.0) - 0.5) * 0.16;
        let by = turned(
            vec3(x, height(x, z) - 0.1, z),
            vec3(big, big * (0.85 + 0.35 * hash(n + 5.0)), big),
            vec3(0.0, hash(n + 3.0) * TAU, lean),
        );
        let tint = vec3(0.07, 0.062, 0.056).lerp(vec3(0.11, 0.11, 0.095), hash(n + 6.0));
        Some(along(KIND, by, tint, [0.0, hash(n + 7.0)]).rough(0.9).look(Look::Bark))
    };
    (0..count).filter_map(place).collect()
}

pub(super) fn trees(props: &mut Props) {
    let mut perches = Vec::new();
    // Near: every fork. Farther: fewer. Far: trunk and boughs.
    for variant in 0..4 {
        let salt = variant as f32 * 113.0;
        let near = stand_of(44, [-10.0, -34.0], [0.65, 0.65], salt);
        props.add(KIND.part(), Layer::Bare, tree(variant as f32, 4, &mut perches), near);
        let middle = stand_of(70, [-34.0, -80.0], [0.85, 0.6], salt + 31.0);
        props.add(KIND.part(), Layer::Bare, tree(variant as f32 + 7.0, 3, &mut perches), middle);
        let far = stand_of(120, [-80.0, -185.0], [1.0, 0.8], salt + 67.0);
        props.add(KIND.part(), Layer::Bare, tree(variant as f32 + 13.0, 2, &mut perches), far);
    }
    // Now and then an old one close by the line.
    let old = (0..5).map(|i| {
        let n = i as f32;
        let x = 27.0 + n * PERIOD / 5.0 + hash(n * 9.0) * 24.0;
        let z = -10.0 - 2.5 * hash(n * 7.0);
        let by = turned(
            vec3(x, height(x, z) - 0.2, z),
            vec3(1.55, 1.1, 1.55),
            vec3(0.0, hash(n * 5.0) * TAU, (hash(n * 11.0) - 0.5) * 0.25),
        );
        along(KIND, by, vec3(0.08, 0.07, 0.06), [0.0, hash(n * 13.0)])
            .rough(0.9)
            .look(Look::Bark)
    });
    props.add(KIND.part(), Layer::Solid, tree(42.0, 3, &mut perches), old.collect());
}

/// A tuft of dead grass.
fn tuft() -> Mesh {
    let mut tuft = Mesh::default();
    for blade in 0..9 {
        let n = blade as f32 * 3.7;
        let way = hash(n) * TAU;
        let out = vec3(way.cos(), 0.0, way.sin());
        let side = vec3(-out.z, 0.0, out.x);
        let foot = out * hash(n + 1.0) * 0.14;
        let tall = 0.3 + 0.4 * hash(n + 2.0);
        let bend = 0.15 + 0.3 * hash(n + 3.0);
        let first = tuft.corners.len() as u32;
        for joint in 0..=2 {
            let up = joint as f32 / 2.0;
            let place = foot + out * bend * up * up + Vec3::Y * tall * up * (1.0 - 0.25 * up);
            let half = side * 0.012 * (1.0 - up * 0.9);
            let normal = (out + Vec3::Y).normalize();
            tuft.corner(place - half, normal, vec2(0.0, up));
            tuft.corner(place + half, normal, vec2(1.0, up));
        }
        for joint in 0..2 {
            let a = first + joint * 2;
            tuft.order.extend([a, a + 1, a + 3, a, a + 3, a + 2]);
            tuft.order.extend([a, a + 3, a + 1, a, a + 2, a + 3]);
        }
    }
    tuft
}

/// A thicket of twigs.
fn bush() -> Mesh {
    let mut bush = Mesh::default();
    let mut chance = Chance(5.0);
    let mut none = Vec::new();
    for i in 0..5 {
        let turn = i as f32 / 5.0 * TAU;
        let way = vec3(turn.cos() * 0.8, 0.8, turn.sin() * 0.8).normalize();
        let twig = Shoot {
            from: Vec3::ZERO,
            way,
            long: 0.9,
            wide: 0.04,
            depth: 2,
            least: 0.008,
        };
        branch(&mut bush, &mut chance, twig, &mut none);
    }
    bush
}

pub(super) fn undergrowth(props: &mut Props) {
    let tufts = (0..5500).filter_map(|i| {
        let n = i as f32 * 1.37;
        let x = hash(n) * PERIOD;
        let z = -4.5 - hash(n + 1.0).powf(1.7) * 42.0;
        // In clumps, and none on the path.
        if rugged(x, z, 3.5) < 0.47 || (z - path(x)).abs() < 1.3 {
            return None;
        }
        let size = 0.5 + 0.9 * hash(n + 2.0) * smoothstep(0.47, 0.65, rugged(x, z, 3.5));
        let by = turned(
            vec3(x, height(x, z) - 0.03, z),
            Vec3::splat(size),
            Vec3::Y * hash(n + 3.0) * TAU,
        );
        let tint = vec3(0.10, 0.12, 0.075).lerp(vec3(0.2, 0.17, 0.11), hash(n + 4.0));
        Some(along(KIND, by, tint, [1.0, hash(n + 5.0)]).look(Look::Bark))
    });
    let tufts: Vec<Thing> = tufts.collect();
    props.add(KIND.part(), Layer::Bare, tuft(), tufts);
    let bushes = (0..150).filter_map(|i| {
        let n = i as f32 * 2.71;
        let x = (i as f32 + hash(n)) * PERIOD / 150.0;
        let z = -9.0 - hash(n + 1.0) * 38.0;
        if (z - path(x)).abs() < 2.0 {
            return None;
        }
        let size = 0.5 + 1.1 * hash(n + 2.0);
        let by: Affine3A = Affine3A::from_scale_rotation_translation(
            vec3(size, size * 0.85, size),
            Quat::from_rotation_y(hash(n + 3.0) * TAU),
            vec3(x, height(x, z) - 0.1, z),
        );
        let tint = vec3(0.05, 0.045, 0.04);
        Some(along(KIND, by, tint, [0.0; 2]).rough(0.9).look(Look::Bark))
    });
    let bushes: Vec<Thing> = bushes.collect();
    props.add(KIND.part(), Layer::Bare, bush(), bushes);
}

/// A tree that fell: its trunk on the ground, a few broken boughs.
fn fallen() -> Mesh {
    let mut log = Mesh::default();
    let trunk = [
        (vec3(-1.8, 0.2, 0.0), 0.3),
        (vec3(-0.5, 0.27, 0.12), 0.27),
        (vec3(0.8, 0.22, -0.05), 0.22),
        (vec3(2.0, 0.12, 0.1), 0.13),
    ];
    limb(&mut log, &trunk, 7);
    for (from, to) in [
        (vec3(-0.7, 0.3, 0.1), vec3(-1.0, 1.15, 0.5)),
        (vec3(0.6, 0.3, 0.0), vec3(1.2, 0.95, -0.3)),
        (vec3(1.3, 0.2, 0.0), vec3(1.5, 0.5, 0.8)),
    ] {
        let knee = from.lerp(to, 0.5) + Vec3::Y * 0.12;
        limb(&mut log, &[(from, 0.1), (knee, 0.07), (to, 0.015)], 4);
    }
    log
}

/// What lies and stands about close by: fallen trunks, stumps, mossy rocks, a fence of
/// split wood outside the graveyards.
pub(super) fn litter(props: &mut Props) {
    let spot = |i: u32, count: u32, [near, far]: [f32; 2], salt: f32| {
        let n = i as f32 * 4.13 + salt;
        let x = (i as f32 + hash(n)) * PERIOD / count as f32;
        let z = near + (far - near) * hash(n + 1.0);
        let clear = (z - path(x)).abs() > 1.8 && apart(x, HOUSE[0]).abs() > 9.0;
        clear.then_some((vec3(x, height(x, z), z), hash(n + 2.0), hash(n + 3.0)))
    };
    let logs = (0..34).filter_map(|i| spot(i, 34, [-10.0, -30.0], 7.0)).map(|(at, a, b)| {
        let by = turned(at - Vec3::Y * 0.05, Vec3::splat(0.6 + 0.5 * a), vec3(0.0, (b - 0.5) * 2.4, 0.0));
        along(KIND, by, vec3(0.085, 0.07, 0.055), [0.0, a]).rough(0.9).look(Look::Bark)
    });
    let logs: Vec<Thing> = logs.collect();
    props.add(KIND.part(), Layer::Solid, fallen(), logs);

    let mut stump = Mesh::default();
    let trunk = [(vec3(0.0, -0.2, 0.0), 0.52), (vec3(0.0, 0.25, 0.0), 0.3), (vec3(0.05, 0.8, 0.02), 0.26)];
    limb(&mut stump, &trunk, 8);
    // Splinters where it broke.
    for (x, z, high) in [(0.14, 0.05, 1.3), (-0.12, 0.1, 1.05), (-0.02, -0.14, 1.15)] {
        limb(&mut stump, &[(vec3(x, 0.7, z), 0.11), (vec3(x * 1.3, high, z * 1.3), 0.008)], 4);
    }
    let stumps = (0..50).filter_map(|i| spot(i, 50, [-9.5, -34.0], 91.0)).map(|(at, a, b)| {
        let by = turned(at, Vec3::splat(0.55 + 0.7 * a), vec3(0.0, b * TAU, (a - 0.5) * 0.2));
        along(KIND, by, vec3(0.085, 0.07, 0.058), [0.0, a]).rough(0.9).look(Look::Bark)
    });
    let stumps: Vec<Thing> = stumps.collect();
    props.add(KIND.part(), Layer::Bare, stump, stumps);

    let rocks = (0..150).filter_map(|i| spot(i, 150, [-6.5, -36.0], 233.0)).map(|(at, a, b)| {
        let size = 0.25 + 1.5 * a.powi(3);
        let by = turned(at + Vec3::Y * size * 0.12, vec3(size, size * 0.65, size * 0.8), vec3(0.0, b * TAU, a - 0.5));
        along(KIND, by, vec3(0.1, 0.11, 0.105), [0.0, b]).rough(0.85).look(Look::Stone)
    });
    let rocks: Vec<Thing> = rocks.collect();
    props.add(KIND.part(), Layer::Bare, mesh::boulder(8.0, 7), rocks);

    rail_fence(props);
}

/// Posts and two split rails, askew, where no iron fence stands.
fn rail_fence(props: &mut Props) {
    const STEP: f32 = 2.6;
    const LINE: f32 = -9.6;
    let mut bay = Mesh::default();
    limb(&mut bay, &[(vec3(0.0, -0.3, 0.0), 0.085), (vec3(0.04, 0.95, 0.0), 0.065)], 6);
    for (y, sag) in [(0.72, -0.08), (0.36, -0.05)] {
        let line = [
            (vec3(0.0, y, 0.05), 0.04),
            (vec3(STEP * 0.5, y + sag, 0.02), 0.035),
            (vec3(STEP, y + 0.03, 0.05), 0.04),
        ];
        limb(&mut bay, &line, 5);
    }
    let bays = (0..(PERIOD / STEP) as u32).filter_map(|i| {
        let x = i as f32 * STEP;
        // Gaps where it rotted away.
        if in_yard(x) || in_yard(x + STEP) || rugged(x, 3.0, 9.0) < 0.42 {
            return None;
        }
        let rise = height(x + STEP, LINE) - height(x, LINE);
        let by = turned(
            vec3(x, height(x, LINE) - 0.05, LINE),
            Vec3::ONE,
            vec3((hash(x) - 0.5) * 0.2, 0.0, rise.atan2(STEP) + (hash(x + 2.0) - 0.5) * 0.04),
        );
        Some(along(KIND, by, vec3(0.1, 0.085, 0.065), [0.0, hash(x)]).rough(0.9).look(Look::Bark))
    });
    let bays: Vec<Thing> = bays.collect();
    props.add(KIND.part(), Layer::Solid, bay, bays);
}
