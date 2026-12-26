//! The room: floor, ceiling, back wall, benches and doors. What a headset sees beside the
//! windows.

use std::f32::consts::{FRAC_PI_2, PI};

use glam::{Affine3A, Vec2, Vec3, vec2, vec3};

use super::super::build::{at, turned};
use super::{APART, BACK, BRASS, CEILING, DARK, ENDS, FLOOR, Grain, INTO, Kit, Make, OAK, WALL};
use crate::mesh::{self, Mesh, hash};
use crate::shape;

/// Floorboards side by side.
const PLANKS: u32 = 15;
/// From one stile of the back wall to the next; the doors stand between them.
const STILES: f32 = APART / 3.0;
const VELVET: Vec3 = vec3(0.15, 0.012, 0.022);
const CARPET: Vec3 = vec3(0.11, 0.018, 0.016);
const GLASS: Vec3 = vec3(0.9, 0.5, 0.2);
/// The middle between the walls, and between floor and ceiling.
const MIDDLE: Vec2 = vec2((WALL + BACK) / 2.0, (CEILING + FLOOR) / 2.0);
const HIGH: f32 = CEILING - FLOOR;
const DEEP: f32 = BACK - WALL;

/// A board `size` metres large around `place`, its edges a little round.
fn board(kit: &mut Kit, place: Vec3, size: Vec3, tint: Vec3, grain: Grain) {
    let mesh = mesh::soft_block(size, 0.004, 1);
    kit.wood(Make::Timber, &mesh, at(place, Vec3::ONE), tint, grain);
}

/// A field on a wall: a moulding around it, `wide` and `high`. `by` puts it on the wall.
fn field(kit: &mut Kit, by: Affine3A, size: Vec2, tint: Vec3) {
    let edge = shape::cut_corner(size.x, size.y, 0.0);
    let edge = [edge[1], edge[2], edge[4], edge[5]];
    let profile = [
        vec2(0.0, 0.0),
        vec2(0.0, 0.014),
        vec2(-0.012, 0.018),
        vec2(-0.03, 0.008),
        vec2(-0.034, 0.0),
    ];
    let around = shape::moulding(&edge, &shape::rounded(&profile, 0.005, 3));
    kit.wood(Make::Timber, &around, by, tint, Grain::Own);
}

/// What every bay has: planks, ceiling, back wall, bench.
pub(super) fn bay(kit: &mut Kit) {
    floor(kit);
    ceiling(kit);
    back(kit);
    bench(kit);
}

fn floor(kit: &mut Kit) {
    let wide = DEEP / PLANKS as f32;
    for i in 0..PLANKS {
        let n = i as f32;
        let place = vec3(0.0, FLOOR - 0.02, WALL + (n + 0.5) * wide);
        let plank = mesh::soft_block(vec3(APART, 0.04, wide - 0.003), 0.003, 1);
        let tint = OAK * (0.75 + 0.4 * hash(n));
        kit.wood(
            Make::Planks,
            &plank,
            at(place, Vec3::ONE),
            tint,
            Grain::Along,
        );
    }
}

/// Boards between two beams, and the bay's lamp.
fn ceiling(kit: &mut Kit) {
    let slab = vec3(0.0, CEILING + 0.05, MIDDLE.x);
    board(kit, slab, vec3(APART, 0.1, DEEP), OAK * 0.45, Grain::Along);
    // Half a beam at each end: it meets the next bay's.
    for side in [-1.0, 1.0] {
        let place = vec3(side * (APART / 2.0 - 0.035), CEILING - 0.02, MIDDLE.x);
        board(kit, place, vec3(0.07, 0.07, DEEP), OAK * 0.8, Grain::Deep);
    }
    let round = |points: &[(f32, f32)]| {
        let points: Vec<Vec2> = points.iter().map(|p| vec2(p.0, p.1)).collect();
        mesh::lathe(&shape::rounded(&points, 0.01, 4), 48)
    };
    let hung = at(vec3(-0.5, CEILING, 0.3), Vec3::ONE);
    let dome = [
        (0.0, -0.1),
        (0.06, -0.094),
        (0.12, -0.07),
        (0.15, -0.03),
        (0.15, 0.0),
    ];
    kit.add(Make::Dome, &round(&dome), hung, GLASS);
    let holder = [(0.15, -0.03), (0.165, -0.036), (0.19, -0.025), (0.2, 0.0)];
    kit.add(Make::Dull, &round(&holder), hung, BRASS * 0.5);
}

/// The wall to the corridor: fields between stiles and rails.
fn back(kit: &mut Kit) {
    let wall = vec3(0.0, MIDDLE.y, BACK + 0.05);
    board(kit, wall, vec3(APART, HIGH, 0.1), OAK * 0.8, Grain::Up);
    for (y, thick) in [(-0.7, 0.06), (1.0, 0.05), (FLOOR + 0.08, 0.16)] {
        let size = vec3(APART, thick, 0.04);
        board(
            kit,
            vec3(0.0, y, BACK - 0.01),
            size,
            OAK * 1.3,
            Grain::Along,
        );
    }
    for i in [-1.0, 0.0, 1.0] {
        let place = vec3(i * STILES, MIDDLE.y, BACK - 0.01);
        board(kit, place, vec3(0.08, HIGH, 0.03), OAK * 1.2, Grain::Up);
    }
    // The doors take the place of the fields at a bay's border.
    for x in [-0.5, 0.5] {
        for (y, high) in [(0.15, 1.4), (-1.13, 0.6)] {
            let on = turned(vec3(x * STILES, y, BACK), Vec3::ONE, Vec3::Y * PI);
            field(kit, on, vec2(1.1, high), OAK * 1.1);
        }
    }
}

/// A velvet bench with its back to the corridor, facing the window.
fn bench(kit: &mut Kit) {
    let base = vec3(0.0, (FLOOR - 1.27) / 2.0, 0.25);
    board(kit, base, vec3(2.3, -1.27 - FLOOR, 0.5), OAK, Grain::Along);
    // Three seats, each with its own cushions.
    let seat = mesh::soft_block(vec3(0.796, 0.16, 0.66), 0.045, kit.steps(5).max(2));
    let rest = mesh::soft_block(vec3(0.796, 0.88, 0.15), 0.045, kit.steps(5).max(2));
    let seam = mesh::tube(0.5, kit.steps(12).max(6));
    for x in [-0.8, 0.0, 0.8] {
        kit.add(
            Make::Velvet,
            &seat,
            at(vec3(x, -1.2, 0.2), Vec3::ONE),
            VELVET,
        );
        kit.add(
            Make::Velvet,
            &rest,
            at(vec3(x, -0.75, 0.56), Vec3::ONE),
            VELVET,
        );
        let front = vec3(x, -1.145, -0.118);
        let piping = turned(front, vec3(0.012, 0.72, 0.012), Vec3::Z * FRAC_PI_2);
        kit.add(Make::Velvet, &seam, piping, VELVET * 1.8);
    }
    board(
        kit,
        vec3(0.0, -0.29, 0.57),
        vec3(2.46, 0.06, 0.18),
        OAK,
        Grain::Along,
    );
    for side in [-1.0, 1.0] {
        let arm = vec3(side * 1.225, -0.93, 0.26);
        let mesh = mesh::soft_block(vec3(0.05, 0.36, 0.6), 0.02, kit.steps(4));
        kit.wood(Make::Timber, &mesh, at(arm, Vec3::ONE), OAK, Grain::Deep);
    }
}

/// A rug under the passenger's table.
pub(super) fn here(kit: &mut Kit) {
    cloth(kit, vec3(0.0, FLOOR, -0.95), vec2(2.9, 1.2));
}

/// A carpet with a border.
fn cloth(kit: &mut Kit, place: Vec3, size: Vec2) {
    for (up, less, tint) in [(0.003, 0.0, BRASS * 0.25), (0.005, 0.13, CARPET)] {
        let mesh = mesh::soft_block(vec3(size.x - less, 0.01, size.y - less), 0.004, 2);
        kit.add(
            Make::Carpet,
            &mesh,
            at(place + Vec3::Y * up, Vec3::ONE),
            tint,
        );
    }
}

/// What the train has once: the runner, the doors, the end walls, and boxes around it all: they
/// close the seams between the bays and keep the light out.
pub(super) fn ends(kit: &mut Kit) {
    let long = 2.0 * (ENDS + INTO);
    cloth(kit, vec3(0.0, FLOOR, 1.05), vec2(2.0 * ENDS, 0.6));
    let behind = [
        (
            vec3(0.0, FLOOR - 0.09, MIDDLE.x),
            vec3(long, 0.1, DEEP + INTO),
        ),
        (
            vec3(0.0, CEILING + 0.12, MIDDLE.x),
            vec3(long, 0.1, DEEP + INTO),
        ),
        (
            vec3(0.0, MIDDLE.y, BACK + 0.12),
            vec3(long, HIGH + INTO, 0.1),
        ),
    ];
    let sides = [-1.0, 1.0].map(|side| {
        let place = vec3(side * (ENDS + 0.17), MIDDLE.y, MIDDLE.x);
        (place, vec3(0.1, HIGH + INTO, DEEP + INTO))
    });
    for (place, size) in behind.into_iter().chain(sides) {
        kit.add(Make::Plain, &mesh::block(0.0), at(place, size), DARK);
    }

    let stand = FLOOR + 1.33;
    for x in [-APART / 2.0, APART * 1.5] {
        door(
            kit,
            turned(vec3(x, stand, BACK - 0.025), Vec3::ONE, Vec3::Y * PI),
        );
    }
    for side in [-1.0, 1.0] {
        let end = vec3(side * (ENDS + 0.05), MIDDLE.y, MIDDLE.x);
        let size = vec3(0.1, HIGH, DEEP + INTO);
        board(kit, end, size, OAK * 0.8, Grain::Up);
        let turn = Vec3::Y * -side * FRAC_PI_2;
        door(kit, turned(vec3(side * ENDS, stand, 0.7), Vec3::ONE, turn));
    }
}

/// A door facing +z before it is put `by`: frame, leaf, two fields and a brass knob.
fn door(kit: &mut Kit, by: Affine3A) {
    let mut leaf = |size: Vec3, place: Vec3, tint: Vec3| {
        let mesh = mesh::soft_block(size, 0.005, 2);
        let by = by * at(place, Vec3::ONE);
        kit.wood(Make::Timber, &mesh, by, tint, Grain::Up);
    };
    leaf(vec3(1.06, 2.66, 0.05), vec3(0.0, 0.0, 0.02), OAK * 1.5);
    leaf(vec3(0.9, 2.56, 0.05), vec3(0.0, -0.03, 0.032), OAK);
    let fields = [0.6, -0.65];
    for y in fields {
        leaf(vec3(0.56, 0.8, 0.02), vec3(0.0, y, 0.058), OAK * 1.25);
    }
    for y in fields {
        let by = by * at(vec3(0.0, y, 0.057), Vec3::ONE);
        field(kit, by, vec2(0.7, 0.94), OAK * 1.3);
    }
    let knob = [
        (0.0, 0.0),
        (0.03, 0.0),
        (0.03, 0.006),
        (0.011, 0.01),
        (0.011, 0.03),
        (0.027, 0.042),
        (0.027, 0.056),
        (0.012, 0.066),
        (0.0, 0.067),
    ];
    let knob: Vec<Vec2> = knob.iter().map(|p| vec2(p.0, p.1)).collect();
    let knob: Mesh = mesh::lathe(&shape::rounded(&knob, 0.006, 4), 32);
    let by = by * turned(vec3(0.36, 0.0, 0.055), Vec3::ONE, Vec3::X * FRAC_PI_2);
    kit.add(Make::Dull, &knob, by, BRASS);
}
