//! The shapes of what lives in the reef.

use std::f32::consts::{PI, TAU};

use glam::{Affine3A, Quat, Vec2, Vec3, vec2, vec3};

use crate::light::smoothstep;
use crate::mesh::{self, Mesh, hash};
use crate::ride::build::{at, turned};

/// A branch and its children, thinner each time.
fn branch(out: &mut Mesh, from: Vec3, way: Vec3, long: f32, thick: f32, deep: u32, seed: f32) {
    let bend = vec3(hash(seed) - 0.5, hash(seed + 1.0), hash(seed + 2.0) - 0.5) * 0.35;
    let mid = from + way * long * 0.5 + bend * long * 0.4;
    let to = mid + (way + bend).normalize() * long * 0.55;
    let line = mesh::curve(&[from, mid, to], 4);
    out.join(&mesh::rod(&line, thick, 7), Affine3A::IDENTITY, Vec3::ONE);
    if deep == 0 {
        let tip = mesh::ball(5);
        out.join(&tip, at(to, Vec3::splat(thick * 2.1)), Vec3::splat(1.35));
        return;
    }
    let children = 2 + (hash(seed + 3.0) * 1.8) as u32;
    for c in 0..children {
        let n = seed * 7.13 + c as f32 * 3.1 + 1.0;
        let turn = vec3(hash(n) - 0.5, hash(n + 1.0) * 0.5 + 0.35, hash(n + 2.0) - 0.5);
        let next = (way * 0.55 + turn * 1.2).normalize();
        branch(out, to, next, long * 0.72, thick * 0.72, deep - 1, n);
    }
}

pub(super) fn staghorn(seed: f32) -> Mesh {
    let mut out = Mesh::default();
    for i in 0..3 {
        let n = seed + i as f32 * 11.0;
        let way = vec3(hash(n) - 0.5, 0.8, hash(n + 1.0) - 0.5).normalize();
        let foot = vec3(hash(n + 2.0) - 0.5, 0.0, hash(n + 3.0) - 0.5) * 0.3;
        branch(&mut out, foot, way, 0.36, 0.052, 3, n);
    }
    out
}

/// A flat tree of thin twigs in the x-y plane.
fn twig(out: &mut Mesh, from: Vec3, angle: f32, long: f32, thick: f32, deep: u32, seed: f32) {
    let way = vec3(angle.sin(), angle.cos(), 0.0);
    let to = from + way * long + vec3(0.0, 0.0, (hash(seed + 9.0) - 0.5) * 0.06);
    out.join(
        &mesh::rod(&[from, (from + to) / 2.0, to], thick, 5),
        Affine3A::IDENTITY,
        Vec3::ONE,
    );
    if deep == 0 {
        return;
    }
    for side in [-1.0, 1.0] {
        let n = seed * 3.7 + side + 2.0;
        let next = angle * 0.7 + side * (0.25 + 0.45 * hash(n));
        twig(out, to, next, long * 0.8, thick * 0.75, deep - 1, n);
    }
}

pub(super) fn fan() -> Mesh {
    let mut out = Mesh::default();
    for (k, angle) in [-0.5, 0.0, 0.45].into_iter().enumerate() {
        twig(&mut out, Vec3::ZERO, angle, 0.34, 0.022, 4, k as f32 + 3.0);
    }
    out
}

fn lathe(points: &[(f32, f32)], sides: u32) -> Mesh {
    let points: Vec<Vec2> = points.iter().map(|p| vec2(p.0, p.1)).collect();
    mesh::lathe(&points, sides)
}

pub(super) fn brain() -> Mesh {
    let mut out = mesh::ball(28);
    for corner in &mut out.corners {
        let way = corner.at.normalize_or_zero();
        let wrinkle = (mesh::noise(way * 9.0) * 6.0).sin().abs();
        let lumps = mesh::fbm(way * 2.4);
        corner.at = way * (0.42 + lumps * 0.2 + wrinkle * 0.035);
        corner.at.y *= 0.72;
    }
    mesh::weld(&mut out);
    out.smooth();
    out
}

pub(super) fn table() -> Mesh {
    let mut out = lathe(
        &[
            (0.0, 0.0),
            (0.16, 0.0),
            (0.08, 0.28),
            (0.5, 0.42),
            (0.72, 0.47),
            (0.66, 0.52),
            (0.3, 0.5),
            (0.0, 0.52),
        ],
        22,
    );
    // A ragged rim.
    for corner in &mut out.corners {
        let r = vec2(corner.at.x, corner.at.z).length();
        let a = corner.at.z.atan2(corner.at.x);
        let ragged = 1.0 + 0.22 * smoothstep(0.3, 0.7, r) * ((a * 5.0).sin() * (a * 11.0).cos());
        corner.at.x *= ragged;
        corner.at.z *= ragged;
    }
    out
}

pub(super) fn sponge() -> Mesh {
    let pipe = lathe(
        &[
            (0.0, 0.0),
            (0.1, 0.0),
            (0.17, 0.6),
            (0.21, 1.0),
            (0.17, 1.04),
            (0.13, 0.95),
            (0.1, 0.55),
            (0.0, 0.5),
        ],
        14,
    );
    let mut out = Mesh::default();
    for i in 0..5 {
        let n = i as f32 * 4.3 + 1.0;
        let tall = 0.45 + 0.65 * hash(n);
        let place = vec3(hash(n + 1.0) - 0.5, 0.0, hash(n + 2.0) - 0.5) * 0.5;
        let lean = vec3(hash(n + 3.0) - 0.5, 0.0, hash(n + 4.0) - 0.5) * 0.5;
        let by = turned(place, vec3(0.9, tall, 0.9), lean);
        out.join(&pipe, by, Vec3::splat(0.75 + 0.5 * hash(n + 5.0)));
    }
    out
}

/// A dome of soft fingers.
pub(super) fn anemone() -> Mesh {
    let mut out = lathe(&[(0.0, 0.0), (0.3, 0.0), (0.25, 0.22), (0.0, 0.26)], 16);
    for i in 0..70 {
        let n = i as f32;
        let a = n * 2.399963;
        let r = (n / 70.0).sqrt() * 0.27;
        let root = vec3(a.cos() * r, 0.22, a.sin() * r);
        let lean = vec3(a.cos() * r, 0.0, a.sin() * r) * 1.4;
        let tip = root + lean * 0.8 + Vec3::Y * (0.2 + 0.18 * hash(n));
        let mid = (root + tip) / 2.0 + Vec3::Y * 0.07;
        let finger = mesh::rod(&mesh::curve(&[root, mid, tip], 3), 0.017, 5);
        out.join(&finger, Affine3A::IDENTITY, Vec3::splat(1.5));
    }
    out
}

/// A stalk of kelp 1 high with long leaves to both sides.
pub(super) fn kelp() -> Mesh {
    const JOINTS: u32 = 30;
    let mut out = Mesh::default();
    let stalk = |up: f32| vec3((up * 7.0).sin() * 0.012, up, (up * 5.0).cos() * 0.01);
    let line: Vec<Vec3> = (0..=JOINTS)
        .map(|i| stalk(i as f32 / JOINTS as f32))
        .collect();
    out.join(
        &mesh::rod(&line, 0.008, 5),
        Affine3A::IDENTITY,
        Vec3::splat(0.6),
    );
    for i in 1..JOINTS {
        let n = i as f32 * 2.9;
        let up = i as f32 / JOINTS as f32;
        let turn = n * 1.7;
        let away = vec3(turn.cos(), 0.0, turn.sin());
        let side = vec3(-away.z, 0.0, away.x);
        let long = 0.09 + 0.07 * hash(n);
        let first = out.corners.len() as u32;
        const PARTS: u32 = 7;
        for k in 0..=PARTS {
            let u = k as f32 / PARTS as f32;
            // Up from the stalk, drooping at the tip.
            let at = stalk(up) + away * long * u + Vec3::Y * long * (0.75 * u - 0.55 * u * u);
            let wave = (u * 14.0 + n).sin() * 0.004;
            let half = side * 0.034 * (PI * u.min(0.95)).sin().max(0.08) + Vec3::Y * wave;
            let normal = (Vec3::Y + side * 0.2).normalize();
            out.corner(at - half, normal, vec2(0.0, u));
            out.corner(at + half, normal, vec2(1.0, u));
        }
        for k in 0..PARTS {
            let a = first + k * 2;
            out.order.extend([a, a + 1, a + 3, a, a + 3, a + 2]);
            out.order.extend([a, a + 3, a + 1, a, a + 2, a + 3]);
        }
    }
    out
}

/// Both faces of a flat fan of triangles.
fn flat(out: &mut Mesh, points: &[Vec3]) {
    let first = out.corners.len() as u32;
    for p in points {
        out.corner(*p, Vec3::Z, vec2(p.x, p.y));
    }
    for i in 1..points.len() as u32 - 1 {
        out.order
            .extend([first, first + i, first + i + 1, first, first + i + 1, first + i]);
    }
}

/// One metre long, its head along +x.
pub(super) fn fish() -> Mesh {
    let body = lathe(
        &[
            (0.0, -0.4),
            (0.04, -0.38),
            (0.09, -0.2),
            (0.19, 0.05),
            (0.18, 0.24),
            (0.1, 0.38),
            (0.0, 0.46),
        ],
        12,
    );
    let mut out = Mesh::default();
    let lay = Affine3A::from_scale_rotation_translation(
        vec3(1.0, 1.0, 0.42),
        Quat::from_rotation_z(-PI / 2.0),
        Vec3::ZERO,
    );
    out.join(&body, lay, Vec3::ONE);
    let tail = [
        vec3(-0.36, 0.0, 0.0),
        vec3(-0.58, 0.2, 0.0),
        vec3(-0.5, 0.0, 0.0),
        vec3(-0.58, -0.2, 0.0),
    ];
    flat(&mut out, &tail);
    flat(
        &mut out,
        &[
            vec3(0.1, 0.17, 0.0),
            vec3(-0.2, 0.27, 0.0),
            vec3(-0.14, 0.1, 0.0),
        ],
    );
    out
}

/// A bell of one metre with its tentacles below.
pub(super) fn jelly() -> Mesh {
    const SIDES: u32 = 36;
    let profile = [
        (0.0, 0.34),
        (0.18, 0.32),
        (0.34, 0.25),
        (0.45, 0.14),
        (0.5, 0.02),
        (0.47, -0.06),
        (0.43, -0.02),
    ];
    let mut out = lathe(&profile, SIDES);
    for corner in &mut out.corners {
        let a = corner.at.z.atan2(corner.at.x);
        let low = smoothstep(0.12, -0.04, corner.at.y);
        corner.at.y -= low * 0.04 * (a * 12.0).cos().abs();
        corner.uv = vec2(0.0, 0.34 - corner.at.y);
    }
    for i in 0..18 {
        let n = i as f32;
        let a = n / 18.0 * TAU;
        let thick = if i % 3 == 0 { 0.03 } else { 0.008 };
        let long = if i % 3 == 0 { 1.0 } else { 1.5 + hash(n) };
        let r = if i % 3 == 0 { 0.14 } else { 0.44 };
        let from = vec3(a.cos() * r, -0.02, a.sin() * r);
        let side = vec3(-a.sin(), 0.0, a.cos()) * thick;
        const PARTS: u32 = 16;
        let first = out.corners.len() as u32;
        for k in 0..=PARTS {
            let u = k as f32 / PARTS as f32;
            let at = from * (1.0 + 0.25 * (u * PI).sin()) - Vec3::Y * u * long;
            let half = side * (1.0 - u * 0.8);
            out.corner(at - half, Vec3::Z, vec2(1.0, u));
            out.corner(at + half, Vec3::Z, vec2(2.0, u));
        }
        for k in 0..PARTS {
            let q = first + k * 2;
            out.order.extend([q, q + 1, q + 3, q, q + 3, q + 2]);
        }
    }
    out
}

/// A manta, wings along z, one metre from tip to tip, nose to +x.
pub(super) fn manta() -> Mesh {
    const SPAN: u32 = 36;
    const CHORD: u32 = 10;
    let mut out = Mesh::default();
    for (side, paint) in [(1.0, vec3(0.04, 0.06, 0.08)), (-1.0, vec3(0.55, 0.6, 0.62))] {
        let first = out.corners.len() as u32;
        for i in 0..=SPAN {
            let u = i as f32 / SPAN as f32 * 2.0 - 1.0;
            let w = u.abs();
            let front = 0.22 - 0.26 * w.powf(1.7);
            let back = -0.2 + 0.04 * w - 0.12 * w * (1.0 - w) * 2.0;
            let back = back.min(front - 0.004);
            for k in 0..=CHORD {
                let v = k as f32 / CHORD as f32;
                let thick = (1.0 - w).powi(3) * 0.09 + 0.008 * (1.0 - w);
                let y = side * thick * (PI * (v * 0.9 + 0.05)).sin();
                let n = vec3(0.0, side, 0.0);
                let c = out.corner(
                    vec3(back + (front - back) * v, y, u * 0.5),
                    n,
                    vec2(u, v),
                );
                out.corners[c as usize].paint = paint;
            }
        }
        for i in 0..SPAN {
            for k in 0..CHORD {
                let a = first + i * (CHORD + 1) + k;
                let b = a + CHORD + 1;
                out.order.extend([a, b, b + 1, a, b + 1, a + 1]);
                out.order.extend([a, b + 1, b, a, a + 1, b + 1]);
            }
        }
    }
    // The horns and the whip of a tail.
    for z in [-0.045, 0.045] {
        let horn = mesh::rod(
            &[vec3(0.18, 0.0, z), vec3(0.29, -0.012, z * 1.25)],
            0.012,
            6,
        );
        out.join(&horn, Affine3A::IDENTITY, vec3(0.04, 0.06, 0.08));
    }
    let tail = mesh::rod(
        &[
            vec3(-0.18, 0.0, 0.0),
            vec3(-0.45, 0.0, 0.0),
            vec3(-0.75, 0.0, 0.0),
        ],
        0.006,
        5,
    );
    out.join(&tail, Affine3A::IDENTITY, vec3(0.03, 0.045, 0.06));
    out
}

/// A humpback's shape, one metre long, head to +x.
pub(super) fn whale() -> Mesh {
    let body = lathe(
        &[
            (0.0, -0.5),
            (0.018, -0.46),
            (0.03, -0.32),
            (0.085, -0.08),
            (0.12, 0.16),
            (0.11, 0.32),
            (0.07, 0.44),
            (0.0, 0.5),
        ],
        24,
    );
    let mut out = Mesh::default();
    out.join(
        &body,
        Affine3A::from_scale_rotation_translation(
            vec3(1.0, 1.0, 0.85),
            Quat::from_rotation_z(-PI / 2.0),
            Vec3::ZERO,
        ),
        Vec3::ONE,
    );
    for side in [-1.0, 1.0] {
        flat(
            &mut out,
            &[
                vec3(-0.47, 0.0, 0.0),
                vec3(-0.6, 0.0, 0.17 * side),
                vec3(-0.64, 0.0, 0.14 * side),
                vec3(-0.55, 0.0, 0.0),
            ],
        );
        flat(
            &mut out,
            &[
                vec3(0.22, -0.07, 0.08 * side),
                vec3(0.05, -0.2, 0.22 * side),
                vec3(-0.02, -0.22, 0.21 * side),
                vec3(0.1, -0.09, 0.08 * side),
            ],
        );
    }
    out
}

