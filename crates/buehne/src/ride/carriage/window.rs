//! The wall with the windows: its mouldings, the luggage rack, the curtains, the song's cover.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use glam::{Vec2, Vec3, vec2, vec3};

use super::super::build::{Look, Looks, aboard, at, turned};
use super::super::world::CARRIAGE;
use super::{APART, BRASS, DARK, Grain, Kit, Make, OAK, THICK, WALL, WINDOW};
use crate::light::smoothstep;
use crate::mesh::{self, Mesh, noise};
use crate::props::{Layer, Props};
use crate::shape;

/// How much of two of the window's corners is cut.
const CUT: f32 = 0.3;
/// The wall's height over the eyes and below.
const HIGH: f32 = 1.75;
/// Metres the wood around the window is wide.
const CASING: f32 = 0.15;
/// The curtain's cloth hangs this far before the wall.
const HUNG: f32 = 0.2;
const RED: Vec3 = vec3(0.19, 0.012, 0.024);
const GOLD: Vec3 = vec3(0.5, 0.3, 0.09);
/// The cover's frame between two windows.
const COVER: Vec3 = vec3(-APART / 2.0, 0.22, WALL + THICK);
const COVER_SIDE: f32 = 0.56;

/// A profile of `points` with its edges rounded by `soft` metres in `steps` pieces.
fn profile(points: &[(f32, f32)], soft: f32, steps: u32) -> Vec<Vec2> {
    let points: Vec<Vec2> = points.iter().map(|p| vec2(p.0, p.1)).collect();
    shape::rounded(&points, soft, steps)
}

/// Half a round rod lying on the wall: `middle` from the outline, `radius` thick.
fn bead(middle: f32, radius: f32, steps: u32) -> Vec<Vec2> {
    let round = |i: u32| {
        let (sin, cos) = (i as f32 / steps as f32 * PI).sin_cos();
        vec2(middle + cos * radius, sin * radius)
    };
    (0..=steps).map(round).collect()
}

/// The window's outline, its corners a little round.
fn opening(steps: u32) -> Vec<Vec2> {
    shape::softened(&shape::cut_corner(WINDOW.x, WINDOW.y, CUT), 0.03, steps)
}

/// What every window has around it.
pub(super) fn bay(kit: &mut Kit) {
    casing(kit);
    ledges(kit);
    // Last, for most of it is covered.
    wall(kit);
    for side in [-1.0, 1.0] {
        curtain(kit, side);
    }
}

fn wall(kit: &mut Kit) {
    let (x, y) = (APART / 2.0, HIGH);
    // As many corners as the cut-corner window has, two of them on the straight.
    let outer = [
        vec2(-x + CUT, -y),
        vec2(x, -y),
        vec2(x, y - CUT),
        vec2(x - CUT, y),
        vec2(-x, y),
        vec2(-x, -y + CUT),
    ];
    let hole = shape::cut_corner(WINDOW.x + 0.12, WINDOW.y + 0.12, CUT);
    let mut body = shape::frame(&outer, &hole, THICK);
    // The slivers the outline's cut corners leave open, behind the corner posts.
    for (x, y) in [(-1.0, -1.0), (1.0, 1.0)] {
        let post = at(vec3(x * APART / 2.0, y * HIGH, 0.03), vec3(1.0, 1.0, 0.06));
        body.join(&mesh::block(0.0), post, Vec3::ONE);
    }
    let stands = at(Vec3::Z * WALL, Vec3::ONE);
    kit.wood(Make::Oak, &body, stands, OAK * 0.8, Grain::Up);
}

/// Wood and a bead of brass around the window, and the rubber that holds the pane.
fn casing(kit: &mut Kit) {
    let stands = at(Vec3::Z * WALL, Vec3::ONE);
    let edge = opening(kit.steps(6));
    // From the wall inwards: a round, a hollow, a step, the reveal down to the pane.
    let wood = profile(
        &[
            (CASING, THICK),
            (CASING, THICK + 0.016),
            (0.136, THICK + 0.026),
            (0.112, THICK + 0.026),
            (0.106, THICK + 0.018),
            (0.094, THICK + 0.018),
            (0.07, THICK + 0.027),
            (0.045, THICK + 0.045),
            (0.012, THICK + 0.045),
            (0.012, THICK + 0.03),
            (0.0, THICK + 0.03),
            (0.0, 0.0),
        ],
        0.006,
        kit.steps(2),
    );
    let around = shape::moulding(&edge, &wood);
    kit.wood(Make::Oak, &around, stands, OAK * 1.7, Grain::Own);
    // Sunk a little: its feet end within the wood.
    let brass = shape::moulding(&edge, &bead(0.007, 0.007, kit.steps(6)));
    let before = at(Vec3::Z * (WALL + THICK + 0.026), Vec3::ONE);
    kit.add(Make::Brass, &brass, before, BRASS);
    let rubber = profile(
        &[(0.0, 0.05), (-0.022, 0.05), (-0.03, 0.03), (-0.03, 0.0)],
        0.01,
        kit.steps(2),
    );
    kit.add(Make::Plain, &shape::moulding(&edge, &rubber), stands, DARK);
}

/// A sill and a rail under the window, a rack above: edges for the light to catch.
fn ledges(kit: &mut Kit) {
    let front = WALL + THICK;
    let mut board = |points: &[(f32, f32)], y: f32, soft: f32| {
        let rail = shape::rail(&profile(points, soft, kit.steps(2)), APART);
        let by = at(vec3(0.0, y, front), Vec3::ONE);
        kit.wood(Make::Oak, &rail, by, OAK * 1.6, Grain::Along);
    };
    // The sill: a hollow under a round nose.
    let sill = [
        (0.0, -0.05),
        (0.018, -0.05),
        (0.022, -0.035),
        (0.045, -0.018),
        (0.09, -0.014),
        (0.098, 0.0),
        (0.09, 0.012),
        (0.0, 0.014),
    ];
    board(&sill, -0.985, 0.008);
    let shelf = [
        (0.0, -0.05),
        (0.03, -0.045),
        (0.045, -0.02),
        (0.07, -0.01),
        (0.075, 0.03),
        (0.0, 0.03),
    ];
    board(&shelf, 1.02, 0.008);
    let rail = [(0.0, -0.02), (0.025, -0.012), (0.025, 0.012), (0.0, 0.02)];
    board(&rail, -1.28, 0.008);

    for (y, z) in [(1.13, HUNG), (1.13, 0.34), (0.94, 0.19)] {
        let by = turned(
            vec3(0.0, y, WALL + z),
            vec3(0.024, APART, 0.024),
            Vec3::Z * FRAC_PI_2,
        );
        kit.add(Make::Brass, &mesh::tube(0.5, kit.steps(21)), by, BRASS);
    }
    // What carries the rods.
    for x in [-1.0, 0.0, 1.0] {
        let arm = [
            vec3(x, 1.03, front),
            vec3(x, 1.06, front + 0.09),
            vec3(x, 1.112, front + 0.15),
            vec3(x, 1.112, front + 0.24),
        ];
        let arm = mesh::rod(&mesh::curve(&arm, kit.steps(6)), 0.008, kit.steps(12));
        kit.add(Make::Brass, &arm, at(Vec3::ZERO, Vec3::ONE), BRASS);
    }
}

/// Where the cord gathers the cloth, and its upper and lower hem.
const TIED: f32 = -0.3;
const HEMS: [f32; 2] = [-0.93, 1.1];

/// Metres the curtain is wide at the height `y`, and how far its middle is drawn aside.
fn gathered(y: f32) -> [f32; 2] {
    let (above, below) = (
        smoothstep(TIED, TIED + 0.95, y),
        smoothstep(TIED, HEMS[0], y),
    );
    let wide = 0.2 + 0.26 * above.sqrt() + 0.12 * below;
    [wide, 0.07 * (1.0 - above) * (1.0 - 0.4 * below)]
}

/// One of a window's two curtains, `side` of its middle, gathered by a cord.
fn curtain(kit: &mut Kit, side: f32) {
    const FOLDS: f32 = 9.0;
    let (across, down) = (kit.steps(117), kit.steps(30));
    let hook = side * (WINDOW.x / 2.0 + 0.12);
    let mut cloth = Mesh::default();
    for j in 0..=down {
        let y = HEMS[0] + (HEMS[1] - HEMS[0]) * j as f32 / down as f32;
        let [wide, aside] = gathered(y);
        // Narrower cloth lies in deeper folds, but the cord presses them flat.
        let near_cord = (-((y - TIED) / 0.07).powi(2)).exp();
        let deep = (0.017 + 0.03 * (0.46 - wide)) * (1.0 - 0.45 * near_cord);
        // Folds lean over, but never so far that the cloth runs through itself.
        let lean = (deep * 0.35).min(wide * 0.45 / (FOLDS * TAU));
        for i in 0..=across {
            let u = i as f32 / across as f32;
            // Folds of unlike width that wander a little on their way down.
            let drift = (u * 5.0 + side).sin() * 0.9 + (y * 2.1 + u * 7.0).sin() * 0.28;
            let turn = u * FOLDS * TAU + drift;
            let fold = turn.sin() + 0.22 * (2.0 * turn + 0.6).sin();
            let crease = noise(vec3(u * 14.0, y * 5.0, 3.0 + side)) - 0.5;
            let at = vec3(
                hook + side * aside + (u - 0.5) * wide + turn.cos() * lean,
                y,
                WALL + HUNG + 0.01 + fold * deep + crease * 0.008,
            );
            cloth.corner(at, Vec3::Z, vec2(u, y));
        }
    }
    mesh::grid(&mut cloth, 0, across + 1, down + 1);
    cloth.smooth();
    let here = at(Vec3::ZERO, Vec3::ONE);
    kit.add(Make::Curtain, &cloth, here, RED);
    cord(kit, side, hook);
}

/// The cord around a curtain, its two strands and its tassel.
fn cord(kit: &mut Kit, side: f32, hook: f32) {
    let steps = kit.steps(72);
    let here = at(Vec3::ZERO, Vec3::ONE);
    let [wide, aside] = gathered(TIED);
    let middle = vec3(hook + side * aside, TIED, WALL + HUNG + 0.01);
    for strand in [0.0, PI] {
        let line: Vec<Vec3> = (0..=steps)
            .map(|i| {
                let turn = i as f32 / steps as f32 * TAU;
                let (sin, cos) = turn.sin_cos();
                let (lift, out) = (turn * 14.0 + strand).sin_cos();
                // Higher at the hook in the wall.
                let hung = vec3(cos * wide * 0.56, side * cos * 0.03 + lift * 0.007, 0.0);
                middle + hung + Vec3::Z * sin * (0.036 + out * 0.004)
            })
            .collect();
        kit.add(
            Make::Plain,
            &mesh::rod(&line, 0.0075, kit.steps(9)),
            here,
            GOLD,
        );
    }
    let tassel = [
        (0.0, -0.15),
        (0.02, -0.15),
        (0.014, -0.05),
        (0.009, -0.045),
        (0.015, -0.03),
        (0.012, -0.012),
        (0.0, -0.004),
    ];
    let tassel = mesh::lathe(&profile(&tassel, 0.004, kit.steps(2)), kit.steps(20).max(8));
    let from = middle + vec3(-side * wide * 0.3, -0.02, 0.045);
    kit.add(Make::Plain, &tassel, at(from, Vec3::ONE), GOLD);
}

/// The frame of the song's cover, on the wall between two windows.
pub(super) fn here(kit: &mut Kit) {
    let edge = shape::softened(&square(COVER_SIDE), 0.012, 4);
    let brass = profile(
        &[
            (0.036, 0.0),
            (0.036, 0.016),
            (0.02, 0.022),
            (0.012, 0.034),
            (0.0, 0.03),
            (0.0, 0.0),
        ],
        0.005,
        kit.steps(2),
    );
    let frame = shape::moulding(&edge, &brass);
    kit.add(Make::Brass, &frame, at(COVER, Vec3::ONE), BRASS);
}

fn square(side: f32) -> Vec<Vec2> {
    shape::cut_corner(side, side, 0.05)
}

pub(super) fn cover(props: &mut Props) {
    let sheet = shape::push(&square(COVER_SIDE), 0.012);
    let by = at(COVER, Vec3::ONE);
    let sheet_at = aboard(by, Vec3::ONE)
        .rough(0.5)
        .look(Look::Poster)
        .seed(COVER_SIDE);
    props.add(CARRIAGE, Layer::Bare, sheet, vec![sheet_at]);
}

pub(super) fn panes(props: &mut Props) {
    let mut pane = Mesh::default();
    let (x, y) = (WINDOW.x / 2.0, WINDOW.y / 2.0);
    pane.face([
        vec3(-x, -y, 0.0),
        vec3(x, -y, 0.0),
        vec3(x, y, 0.0),
        vec3(-x, y, 0.0),
    ]);
    let there = |i: i32| vec3(i as f32 * APART, 0.0, WALL + 0.03);
    let panes = (-2..=2).map(|i| aboard(at(there(i), Vec3::ONE), Vec3::ONE).look(Look::Pane));
    props.add(CARRIAGE, Layer::Sheet, pane, panes.collect());
}
