//! The passenger's table: its lamp, a cup of tea, two books.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use glam::{Affine3A, Vec2, Vec3, vec2, vec3};

use super::super::build::{at, turned};
use super::{BRASS, FLOOR, Grain, Kit, LAMP, Make, OAK};
use crate::mesh::{self, Mesh};
use crate::shape;

/// The height of its top.
pub(super) const TOP: f32 = -0.9;
/// Its middle, its size and how thick the board is.
const MIDDLE: Vec2 = vec2(0.1, -1.38);
const SIZE: Vec2 = vec2(2.5, 0.74);
const DEEP: f32 = 0.034;
/// The cup; its long soft shadow is painted in `aboard.wgsl`.
pub(in crate::ride) const CUP: Vec3 = vec3(-0.5, TOP, -1.55);
pub(super) const BOOKS: Vec3 = vec3(-0.98, TOP, -1.55);

const CHINA: Vec3 = vec3(0.75, 0.69, 0.58);
const SILVER: Vec3 = vec3(0.72, 0.7, 0.66);
const TEA: Vec3 = vec3(0.09, 0.022, 0.004);
const PAPER: Vec3 = vec3(0.62, 0.52, 0.36);

/// Metres the table's faces may be long at `at`: small around what stands on it, so its dark
/// lies there as it should.
pub(super) fn fine(at: Vec3) -> f32 {
    // Where things stand, and how far they reach.
    let feet = [(LAMP, 0.085), (CUP, 0.09), (BOOKS, 0.14)];
    let off = |(foot, wide): (Vec3, f32)| (foot.distance(at) - wide).abs();
    let near = feet.into_iter().map(off).fold(f32::MAX, f32::min);
    (0.012 + 0.22 * near).min(0.07)
}

pub(super) fn here(kit: &mut Kit) {
    table(kit);
    lamp(kit);
    cup(kit);
    let turned = |y: f32, turn: f32| turned(BOOKS + Vec3::Y * y, Vec3::ONE, Vec3::Y * turn);
    book(
        kit,
        turned(0.0, 0.2),
        vec3(0.3, 0.21, 0.036),
        vec3(0.3, 0.03, 0.025),
    );
    book(
        kit,
        turned(0.036, -0.1),
        vec3(0.27, 0.19, 0.03),
        vec3(0.03, 0.09, 0.12),
    );
}

/// A surface of turning around: `points` of (radius, height), its edges round by `soft`.
fn round(points: &[(f32, f32)], soft: f32, sides: u32) -> Mesh {
    let points: Vec<_> = points.iter().map(|p| vec2(p.0, p.1)).collect();
    mesh::lathe(&shape::rounded(&points, soft, 2), sides)
}

/// A ring around y, `radius` wide and `thick` in the round.
fn ring(radius: f32, y: f32, thick: f32) -> Mesh {
    let side = |i: u32| {
        let (sin, cos) = (i as f32 / 10.0 * TAU - FRAC_PI_2).sin_cos();
        vec2(radius + cos * thick, y + sin * thick)
    };
    let profile: Vec<Vec2> = (0..=10).map(side).collect();
    mesh::lathe(&profile, 64)
}

fn table(kit: &mut Kit) {
    let flat = |y: f32| turned(vec3(MIDDLE.x, y, MIDDLE.y), Vec3::ONE, Vec3::X * -FRAC_PI_2);
    let edge = shape::softened(&shape::cut_corner(SIZE.x, SIZE.y, 0.12), 0.03, 5);
    let board = shape::push(&edge, DEEP);
    kit.wood(
        Make::Board,
        &board,
        flat(TOP - DEEP),
        OAK * 2.1,
        Grain::Along,
    );
    // Its rim: a round nose of brass between two thin lips.
    let nose = [
        (0.0, 0.0),
        (0.008, -0.002),
        (0.016, 0.008),
        (0.018, 0.017),
        (0.016, 0.027),
        (0.008, 0.0365),
        (-0.004, 0.0365),
        (-0.005, 0.034),
    ];
    let nose: Vec<Vec2> = nose.iter().map(|p| vec2(p.0, p.1)).collect();
    let rim = shape::moulding(&edge, &shape::rounded(&nose, 0.005, 2));
    kit.add(Make::Brass, &rim, flat(TOP - DEEP), BRASS);

    let leg = [
        (0.0, 0.0),
        (0.22, 0.0),
        (0.22, 0.012),
        (0.19, 0.022),
        (0.07, 0.04),
        (0.045, 0.08),
        (0.036, 0.12),
        (0.036, 0.66),
        (0.05, 0.68),
        (0.05, 0.7),
        (0.12, TOP - DEEP - FLOOR),
        (0.0, TOP - DEEP - FLOOR),
    ];
    let foot = vec3(MIDDLE.x, FLOOR, MIDDLE.y);
    let leg = round(&leg, 0.01, 40);
    kit.add(Make::Dull, &leg, at(foot, Vec3::ONE), BRASS * 0.5);
}

/// The shade's lower and upper rim: radius and height.
const RIMS: [Vec2; 2] = [vec2(0.13, 0.17), vec2(0.066, 0.305)];

fn lamp(kit: &mut Kit) {
    let stands = at(LAMP, Vec3::ONE);
    let foot = [
        (0.0, 0.0),
        (0.086, 0.0),
        (0.088, 0.008),
        (0.08, 0.014),
        (0.066, 0.017),
        (0.06, 0.024),
        (0.03, 0.032),
        (0.014, 0.05),
        (0.009, 0.07),
        (0.009, 0.092),
        (0.017, 0.1),
        (0.017, 0.108),
        (0.009, 0.116),
        (0.008, 0.2),
        (0.013, 0.205),
        (0.013, 0.24),
        (0.0, 0.242),
    ];
    kit.add(Make::Brass, &round(&foot, 0.004, 56), stands, BRASS);
    // On top of the shade: a small cap with a knob.
    let cap = [
        (0.0, 0.3),
        (0.0705, 0.3),
        (0.0705, 0.307),
        (0.034, 0.313),
        (0.008, 0.317),
        (0.006, 0.325),
        (0.012, 0.333),
        (0.009, 0.343),
        (0.0, 0.346),
    ];
    kit.add(Make::Brass, &round(&cap, 0.004, 48), stands, BRASS);
    kit.add(
        Make::Brass,
        &ring(RIMS[0].x, RIMS[0].y, 0.0045),
        stands,
        BRASS,
    );
    // A chain to pull, with its bead.
    let chain = [vec3(0.045, 0.2, 0.05), vec3(0.047, 0.115, 0.053)];
    kit.add(Make::Brass, &mesh::rod(&chain, 0.0012, 6), stands, BRASS);
    let bead = at(LAMP + chain[1], Vec3::splat(0.011));
    kit.add(Make::Brass, &mesh::ball(8), bead, BRASS);
    kit.add(Make::Shade, &shade(), stands, vec3(0.9, 0.27, 0.045));
}

/// Pleated cloth from rim to rim, seen from outside and, below, from within.
fn shade() -> Mesh {
    const PLEATS: u32 = 44;
    const SIDES: u32 = PLEATS * 4;
    const STEPS: u32 = 6;
    let mut mesh = Mesh::default();
    for inside in [false, true] {
        let first = mesh.corners.len() as u32;
        for j in 0..=STEPS {
            let up = j as f32 / STEPS as f32;
            let rim = RIMS[0].lerp(RIMS[1], up);
            // Drawn in a little between the rims.
            let waist = 0.005 * (up * PI).sin();
            for i in 0..=SIDES {
                // Counted backwards within: its faces look the other way.
                let i = if inside { SIDES - i } else { i };
                let turn = i as f32 / SIDES as f32 * TAU;
                let pleat = (turn * PLEATS as f32).cos();
                let out = rim.x - waist + 0.0022 * pleat - 0.002 * f32::from(u8::from(inside));
                let at = vec3(-turn.sin() * out, rim.y, turn.cos() * out);
                let corner = mesh.corner(at, Vec3::Y, Vec2::ZERO);
                // Brightest where the bulb is near, darker in the pleats.
                let glow = 1.5 - 0.95 * up + 0.16 * pleat;
                mesh.corners[corner as usize].paint = Vec3::splat(glow);
            }
        }
        mesh::grid(&mut mesh, first, SIDES + 1, STEPS + 1);
    }
    for face in mesh.order.as_chunks_mut::<3>().0 {
        face.swap(1, 2);
    }
    mesh.smooth();
    mesh
}

/// Tea on a saucer, with a spoon.
fn cup(kit: &mut Kit) {
    let stands = at(CUP, Vec3::ONE);
    let saucer = [
        (0.0, 0.002),
        (0.04, 0.002),
        (0.04, 0.0),
        (0.046, 0.0),
        (0.048, 0.004),
        (0.07, 0.01),
        (0.088, 0.019),
        (0.087, 0.021),
        (0.066, 0.013),
        (0.046, 0.0075),
        (0.036, 0.0075),
        (0.034, 0.0065),
        (0.0, 0.0065),
    ];
    kit.add(Make::China, &round(&saucer, 0.002, 72), stands, CHINA);

    let on = Vec3::Y * 0.0065;
    let bowl = [
        (0.0, 0.003),
        (0.024, 0.003),
        (0.025, 0.0),
        (0.029, 0.0),
        (0.029, 0.006),
        (0.041, 0.018),
        (0.049, 0.036),
        (0.052, 0.058),
        (0.0545, 0.076),
        (0.0525, 0.0765),
        (0.0495, 0.058),
        (0.046, 0.036),
        (0.038, 0.02),
        (0.0, 0.012),
    ];
    let mut china = round(&bowl, 0.004, 72);
    let ear = [
        vec3(0.05, 0.062, 0.0),
        vec3(0.066, 0.068, 0.0),
        vec3(0.079, 0.056, 0.0),
        vec3(0.074, 0.036, 0.0),
        vec3(0.058, 0.024, 0.0),
        vec3(0.044, 0.023, 0.0),
    ];
    china.join(
        &mesh::rod(&mesh::curve(&ear, 8), 0.0038, 14),
        Affine3A::IDENTITY,
        Vec3::ONE,
    );
    // Its ear to the right and towards the passenger.
    let cup = turned(CUP + on, Vec3::ONE, Vec3::Y * -0.5);
    kit.add(Make::China, &china, cup, CHINA);
    kit.add(Make::Brass, &ring(0.0535, 0.0765, 0.0011), cup, BRASS);
    let tea = [(0.051, 0.063), (0.0, 0.063)];
    kit.add(Make::Tea, &round(&tea, 0.0, 48), cup, TEA);

    // The spoon rests in the saucer, its handle over the rim.
    let handle = [
        vec3(0.0, 0.014, 0.0),
        vec3(0.03, 0.018, 0.0),
        vec3(0.07, 0.026, 0.0),
        vec3(0.105, 0.0285, 0.0),
    ];
    let mut spoon = mesh::rod(&mesh::curve(&handle, 6), 0.0019, 10);
    let bowl = at(vec3(-0.012, 0.0125, 0.0), vec3(0.036, 0.006, 0.022));
    spoon.join(&mesh::ball(14), bowl, Vec3::ONE);
    let by = turned(CUP + vec3(-0.035, 0.0, 0.056), Vec3::ONE, Vec3::Y * 0.12);
    kit.add(Make::Brass, &spoon, by, SILVER);
}

/// A bound book lying on its side, its back towards the passenger: `size` along the back,
/// from back to front, and thick. `by`: where the middle of its underside lies.
fn book(kit: &mut Kit, by: Affine3A, size: Vec3, tint: Vec3) {
    const COVER: f32 = 0.003;
    let (long, wide, thick) = (size.x, size.y, size.z);
    let board = mesh::soft_block(vec3(long, COVER, wide), COVER * 0.45, 3).sliced(0.025);
    for y in [COVER / 2.0, thick - COVER / 2.0] {
        kit.add(Make::Plain, &board, by * at(Vec3::Y * y, Vec3::ONE), tint);
    }
    // The back: half a round, a little flat, with raised bands.
    let back = |more: f32, long: f32| {
        let side = |i: u32| {
            let (sin, cos) = (i as f32 / 16.0 * PI).sin_cos();
            vec2(
                sin * (0.011 + more),
                thick / 2.0 - cos * (thick / 2.0 + more),
            )
        };
        shape::rail(&(0..=16).map(side).collect::<Vec<_>>(), long)
    };
    let spine = by * at(Vec3::Z * (wide / 2.0 - 0.002), Vec3::ONE);
    kit.add(Make::Plain, &back(0.0, long), spine, tint);
    for x in [-0.36, -0.2, 0.2, 0.36] {
        let band = spine * at(Vec3::X * x * long, Vec3::ONE);
        kit.add(Make::Plain, &back(0.0012, 0.006), band, tint * 1.3);
        for beside in [-0.0055, 0.0055] {
            let line = band * at(Vec3::X * beside, Vec3::ONE);
            kit.add(Make::Brass, &back(0.0004, 0.0016), line, BRASS);
        }
    }

    // The pages: thin leaves, lighter and darker, a little smaller than the boards.
    const LEAVES: u32 = 9;
    let leaf = (thick - 2.0 * COVER) / LEAVES as f32;
    for i in 0..LEAVES {
        let short = 0.0008 * mesh::hash(i as f32 * 3.1);
        let size = vec3(long - 0.01 - short, leaf, wide - 0.008 - short);
        let y = COVER + (i as f32 + 0.5) * leaf;
        let shift = by * at(vec3(0.0, y, 0.001), Vec3::ONE);
        let tint = PAPER * (0.8 + 0.3 * mesh::hash(i as f32));
        kit.add(
            Make::Plain,
            &mesh::soft_block(size, leaf * 0.3, 2),
            shift,
            tint,
        );
    }
}
