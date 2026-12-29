//! The plants of the rain forest as meshes, one metre or one radius big. Every face is
//! there twice: a leaf is seen from either side.

use std::f32::consts::{PI, TAU};

use glam::{Vec2, Vec3, vec2, vec3};

use super::build::at;
use crate::mesh::{self, Mesh, hash};

/// Both faces of the triangle.
fn both(mesh: &mut Mesh, [a, b, c]: [u32; 3]) {
    mesh.order.extend([a, b, c, a, c, b]);
}

fn painted(mesh: &mut Mesh, at: Vec3, normal: Vec3, uv: Vec2, paint: f32) -> u32 {
    let n = mesh.corner(at, normal, uv);
    mesh.corners[n as usize].paint = Vec3::splat(paint);
    n
}

/// A head of leaves, one metre in radius: `leaves` pointed blades, thick at the rim, in
/// uneven sprigs so it reads as boughs and not as a ball of dots.
pub fn clump(seed: f32, leaves: u32, size: f32) -> Mesh {
    let mut head = Mesh::default();
    let sprigs = (leaves / 9).max(3);
    for leaf in 0..leaves {
        let n = seed * 97.0 + leaf as f32 * 1.91;
        let sprig = seed * 31.0 + (leaf % sprigs) as f32 * 5.3;
        let turn = hash(sprig) * TAU;
        let high = hash(sprig + 1.0) * 1.5 - 0.55;
        let ring = (1.0 - (high * 0.8).powi(2)).max(0.1).sqrt();
        let heart = vec3(turn.cos() * ring, high * 0.75, turn.sin() * ring)
            * (0.45 + 0.5 * hash(sprig + 2.0));
        let off = vec3(hash(n) - 0.5, hash(n + 1.0) - 0.5, hash(n + 2.0) - 0.5) * 0.66;
        let middle = heart + off;
        let out = middle.normalize_or(Vec3::Y);
        // Leaves hang out and down from their sprig.
        let way = (off.normalize_or(out) + out * 0.5 - Vec3::Y * 0.45).normalize();
        let side = way.any_orthonormal_vector();
        let long = size * (0.7 + 0.6 * hash(n + 3.0));
        let normal = (out + Vec3::Y * 0.6).normalize();
        // Dim inside and below.
        let paint = (0.35 + 0.75 * middle.length().min(1.0)) * (0.75 + 0.35 * out.y);
        let foot = painted(&mut head, middle - way * long * 0.5, normal, vec2(0.0, 0.0), paint * 0.8);
        let left = painted(&mut head, middle + side * long * 0.32, normal, vec2(0.0, 0.5), paint);
        let right = painted(&mut head, middle - side * long * 0.32, normal, vec2(1.0, 0.5), paint);
        let tip = painted(
            &mut head,
            middle + way * long * 0.6 - Vec3::Y * long * 0.12,
            normal,
            vec2(0.5, 1.0),
            paint * 1.15,
        );
        both(&mut head, [foot, left, tip]);
        both(&mut head, [foot, tip, right]);
    }
    head
}

/// One arching leaf from the ground: `long` outwards along `turn`, rising `rise`, `wide`
/// at its broadest, its edge notched `notch` (0..1).
fn blade(mesh: &mut Mesh, turn: f32, shape: [f32; 4], joints: u32) {
    let [long, rise, wide, notch] = shape;
    let out = vec3(turn.cos(), 0.0, turn.sin());
    let side = vec3(-out.z, 0.0, out.x);
    let first = mesh.corners.len() as u32;
    for i in 0..=joints {
        let t = i as f32 / joints as f32;
        let spine = out * long * t + Vec3::Y * rise * (1.9 * t - 1.35 * t * t);
        let cut = if i % 2 == 1 { 1.0 - notch } else { 1.0 };
        let half = wide * (PI * (0.08 + 0.92 * t)).sin().max(0.02) * cut;
        let slope = rise * (1.9 - 2.7 * t) / long;
        let normal = (Vec3::Y - out * slope).normalize();
        let paint = 0.55 + 0.6 * t;
        // The halves fold up from the midrib.
        let lift = Vec3::Y * half * 0.35;
        painted(mesh, spine - side * half + lift, normal, vec2(0.0, t), paint);
        painted(mesh, spine, normal, vec2(0.5, t), paint * 1.25);
        painted(mesh, spine + side * half + lift, normal, vec2(1.0, t), paint);
    }
    for i in 0..joints {
        let a = first + i * 3;
        for k in [0, 1] {
            both(mesh, [a + k, a + k + 1, a + k + 4]);
            both(mesh, [a + k, a + k + 4, a + k + 3]);
        }
    }
}

/// How finely a plant is cut: what stands far off needs less.
#[derive(Clone, Copy)]
pub enum Cut {
    Fine,
    Coarse,
}

/// A fern: fronds with deeply notched edges, about a metre long.
pub fn fern(seed: f32, cut: Cut) -> Mesh {
    let (fronds, joints, wide) = match cut {
        Cut::Fine => (9, 9, 0.15),
        Cut::Coarse => (7, 5, 0.19),
    };
    let mut fern = Mesh::default();
    for i in 0..fronds {
        let n = seed * 13.0 + i as f32 * 2.7;
        let turn = i as f32 * 2.4 + hash(n);
        let shape = [0.7 + 0.5 * hash(n + 1.0), 0.45 + 0.5 * hash(n + 2.0), wide, 0.7];
        blade(&mut fern, turn, shape, joints);
    }
    fern
}

/// A few broad leaves, as of a banana or an elephant's ear.
pub fn broad(seed: f32, cut: Cut) -> Mesh {
    let joints = match cut {
        Cut::Fine => 8,
        Cut::Coarse => 4,
    };
    let mut plant = Mesh::default();
    for i in 0..6 {
        let n = seed * 17.0 + i as f32 * 3.1;
        let turn = i as f32 * 2.4 + hash(n);
        let shape = [0.6 + 0.6 * hash(n + 1.0), 0.6 + 0.7 * hash(n + 2.0), 0.27, 0.08];
        blade(&mut plant, turn, shape, joints);
    }
    plant
}

/// The crown of a palm: long fronds that hang over, from its heart at the origin.
pub fn palm_crown() -> Mesh {
    let mut crown = Mesh::default();
    for i in 0..11 {
        let n = i as f32 * 4.3;
        let shape = [1.0, 0.35 + 0.4 * hash(n), 0.17, 0.75];
        blade(&mut crown, i as f32 * 2.39, shape, 9);
    }
    crown
}

/// A trunk of one metre at its foot and one high, crooked, with roots that brace it.
pub fn trunk(seed: f32) -> Mesh {
    let profile: Vec<Vec2> = [
        (1.0, 0.0),
        (0.62, 0.05),
        (0.5, 0.14),
        (0.44, 0.35),
        (0.4, 0.6),
        (0.36, 0.82),
        (0.3, 1.0),
    ]
    .iter()
    .map(|&(r, y)| vec2(r, y))
    .collect();
    let mut trunk = mesh::lathe(&profile, 18);
    for corner in &mut trunk.corners {
        let angle = corner.at.z.atan2(corner.at.x);
        let y = corner.at.y;
        // Flutes all the way, roots at the foot, and a lean that comes and goes.
        let flute = 1.0 + 0.12 * (angle * 7.0 + seed + y * 5.0).sin();
        let root = 1.0 + 1.3 * (angle * 2.5 + seed).cos().max(0.0).powi(6) * (1.0 - y * 9.0).max(0.0);
        corner.at.x *= flute * root;
        corner.at.z *= flute * root;
        corner.at.x += (y * 5.0 + seed).sin() * 0.16 * y;
        corner.at.z += (y * 3.7 + seed * 2.0).sin() * 0.1 * y;
    }
    trunk
}

/// A vine hanging one metre from the origin, with leaves along it.
pub fn vine(seed: f32) -> Mesh {
    let points: Vec<Vec3> = (0..=6)
        .map(|i| {
            let t = i as f32 / 6.0;
            let n = seed * 7.0 + i as f32;
            vec3(
                (hash(n) - 0.5) * 0.12 * (PI * t).sin(),
                -t,
                (hash(n + 9.0) - 0.5) * 0.08,
            )
        })
        .collect();
    let mut vine = mesh::rod(&mesh::curve(&points, 3), 0.006, 5);
    let leaf = clump(seed, 9, 0.9);
    for i in 0..9 {
        let n = seed * 3.0 + i as f32 * 1.7;
        let t = 0.1 + 0.9 * hash(n);
        let p = points[(t * 6.0) as usize % 6];
        let by = at(vec3(p.x, -t, p.z), Vec3::splat(0.02 + 0.035 * hash(n + 1.0)));
        vine.join(&leaf, by, Vec3::ONE);
    }
    vine
}

/// A blossom of six petals, one metre across, its cup open upwards.
pub fn blossom() -> Mesh {
    let mut flower = Mesh::default();
    for i in 0..6 {
        let turn = i as f32 / 6.0 * TAU;
        let out = vec3(turn.cos(), 0.0, turn.sin());
        let side = vec3(-out.z, 0.0, out.x);
        let normal = (Vec3::Y - out * 0.4).normalize();
        let foot = painted(&mut flower, Vec3::ZERO, normal, vec2(0.0, 0.0), 1.6);
        let left = painted(&mut flower, out * 0.3 + side * 0.15 + Vec3::Y * 0.12, normal, vec2(0.0, 0.6), 1.0);
        let right = painted(&mut flower, out * 0.3 - side * 0.15 + Vec3::Y * 0.12, normal, vec2(1.0, 0.6), 1.0);
        let tip = painted(&mut flower, out * 0.55 + Vec3::Y * 0.26, normal, vec2(0.5, 1.0), 0.55);
        both(&mut flower, [foot, left, tip]);
        both(&mut flower, [foot, tip, right]);
    }
    flower
}

/// A toadstool, one metre high.
pub fn shroom() -> Mesh {
    let ring = |points: &[(f32, f32)]| {
        mesh::lathe(&points.iter().map(|p| vec2(p.0, p.1)).collect::<Vec<_>>(), 20)
    };
    let mut shroom = ring(&[(0.0, 0.0), (0.12, 0.0), (0.08, 0.7), (0.0, 0.7)]);
    let cap = ring(&[(0.0, 0.62), (0.55, 0.6), (0.42, 0.82), (0.0, 0.98)]);
    shroom.join(&cap, at(Vec3::ZERO, Vec3::ONE), Vec3::ONE);
    shroom
}

/// A macaw, its beak along +x, its wings along z: red with blue and yellow.
pub fn macaw() -> Mesh {
    let mut bird = Mesh::default();
    let ball = mesh::ball(6);
    let red = vec3(1.0, 0.05, 0.02);
    bird.join(&ball, at(Vec3::ZERO, vec3(0.42, 0.16, 0.16)), red);
    bird.join(&ball, at(vec3(0.22, 0.05, 0.0), Vec3::splat(0.13)), red);
    bird.join(&ball, at(vec3(0.3, 0.03, 0.0), vec3(0.09, 0.07, 0.07)), vec3(0.9, 0.7, 0.1));
    let tail = [vec3(-0.18, 0.0, -0.04), vec3(-0.18, 0.0, 0.04), vec3(-0.72, -0.06, 0.0)];
    let ends = tail.map(|p| bird.corner(p, Vec3::Y, Vec2::ZERO));
    for (n, paint) in ends.iter().zip([red, red, vec3(0.02, 0.1, 0.8)]) {
        bird.corners[*n as usize].paint = paint;
    }
    both(&mut bird, ends);
    for side in [-1.0, 1.0] {
        let first = bird.corners.len() as u32;
        for i in 0..=4 {
            let out = i as f32 / 4.0;
            let paint = [red, red, vec3(1.0, 0.6, 0.02), vec3(0.02, 0.15, 0.9), vec3(0.01, 0.07, 0.6)][i];
            for x in [0.12 - 0.18 * out * out, -0.14 - 0.08 * out] {
                let y = 0.09 * (out * PI).sin();
                let n = bird.corner(vec3(x, y, side * out * 0.68), Vec3::Y, vec2(out, x));
                bird.corners[n as usize].paint = paint;
            }
        }
        for i in 0..4 {
            let a = first + i * 2;
            both(&mut bird, [a, a + 1, a + 3]);
            both(&mut bird, [a, a + 3, a + 2]);
        }
    }
    bird
}
