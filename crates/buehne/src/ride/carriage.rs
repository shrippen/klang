//! The carriage: a wall of dark wood with brass-framed windows, a table, a lamp, curtains.
//! The passenger's eyes are at the origin and look out along -z.

use std::f32::consts::FRAC_PI_2;

use glam::{Vec2, Vec3, vec2, vec3};

use super::build::{Look, Looks, aboard, at, turned};
use super::world::CARRIAGE;
use crate::light::{Lamp, kelvin};
use crate::mesh::{self, Mesh, hash};
use crate::props::{Layer, Props};
use crate::shape;
use crate::sound::Sound;

/// The window, and how far one is from the next.
pub const WINDOW: Vec2 = vec2(3.3, 1.62);
const APART: f32 = 4.2;
/// Where the wall stands.
pub const WALL: f32 = -1.8;
const CUT: f32 = 0.3;
/// The wall's height over the eyes and below.
const HIGH: f32 = 1.75;

const OAK: Vec3 = vec3(0.16, 0.075, 0.036);
const BRASS: Vec3 = vec3(0.78, 0.52, 0.22);
const DARK: Vec3 = vec3(0.02, 0.018, 0.018);
/// Where the lamp on the table stands.
const LAMP: Vec3 = vec3(1.08, -0.9, -1.45);
/// Where the cup stands (x, z); its shadow is painted in `ride.wgsl`.
const CUP: Vec2 = vec2(-0.5, -1.55);
const WINDOWS: [f32; 5] = [-2.0, -1.0, 0.0, 1.0, 2.0];

pub fn props(props: &mut Props) {
    wall(props);
    table(props);
    lamp(props);
    tableware(props);
    curtains(props);
    poster(props);
}

fn wall(props: &mut Props) {
    let outer: Vec<Vec2> = {
        let (x, y) = (APART / 2.0, HIGH);
        // As many corners as the cut-corner window has, two of them on the straight.
        vec![
            vec2(-x + CUT, -y),
            vec2(x, -y),
            vec2(x, y - CUT),
            vec2(x - CUT, y),
            vec2(-x, y),
            vec2(-x, -y + CUT),
        ]
    };
    let window = |more: f32| shape::cut_corner(WINDOW.x + more, WINDOW.y + more, CUT);
    let everywhere = |by: Vec3| WINDOWS.map(|i| at(vec3(i * APART, 0.0, WALL) + by, Vec3::ONE));

    let mut body = shape::frame(&outer, &window(0.12), 0.1);
    // The slivers the outline's cut corners leave open, behind the corner posts.
    for (x, y) in [(-1.0, -1.0), (1.0, 1.0)] {
        let post = at(vec3(x * APART / 2.0, y * HIGH, 0.03), vec3(1.0, 1.0, 0.06));
        body.join(&mesh::block(0.0), post, Vec3::ONE);
    }
    let boards = everywhere(Vec3::ZERO).map(|by| aboard(by, OAK).rough(0.42).look(Look::Wood));
    props.add(CARRIAGE, Layer::Solid, body, boards.to_vec());

    let mut rims = shape::frame(&window(0.17), &window(0.0), 0.15);
    let seal = shape::frame(&window(0.0), &window(-0.06), 0.04);
    rims.join(&seal, at(vec3(0.0, 0.0, 0.02), Vec3::ONE), DARK);
    let rims_at = everywhere(Vec3::ZERO).map(|by| aboard(by, BRASS).rough(0.27).metal(1.0));
    props.add(CARRIAGE, Layer::Solid, rims, rims_at.to_vec());

    let pane = Mesh::default();
    let mut pane = pane;
    let (x, y) = (WINDOW.x / 2.0, WINDOW.y / 2.0);
    pane.face([
        vec3(-x, -y, 0.0),
        vec3(x, -y, 0.0),
        vec3(x, y, 0.0),
        vec3(-x, y, 0.0),
    ]);
    let panes = everywhere(vec3(0.0, 0.0, 0.03)).map(|by| aboard(by, Vec3::ONE).look(Look::Pane));
    props.add(CARRIAGE, Layer::Sheet, pane, panes.to_vec());

    // Ledges, a rail under the window, a rack above: edges for the light to catch.
    let bar = |y: f32, z: f32, high: f32, deep: f32| {
        at(vec3(0.0, y, WALL + z), vec3(APART * 5.0, high, deep))
    };
    let wood = [
        bar(-0.97, 0.12, 0.05, 0.16),
        bar(1.0, 0.12, 0.06, 0.1),
        bar(-1.28, 0.115, 0.03, 0.05),
    ];
    let wood = wood.map(|by| aboard(by, OAK * 1.2).rough(0.3).look(Look::Wood));
    props.add(CARRIAGE, Layer::Solid, mesh::block(0.004), wood.to_vec());
    let rods = [(1.13, 0.2), (1.13, 0.34), (0.94, 0.19)].map(|(y, z)| {
        let by = turned(
            vec3(0.0, y, WALL + z),
            vec3(0.024, APART * 5.0, 0.024),
            Vec3::Z * FRAC_PI_2,
        );
        aboard(by, BRASS).rough(0.22).metal(1.0)
    });
    props.add(CARRIAGE, Layer::Solid, mesh::tube(0.5, 14), rods.to_vec());
}

fn table(props: &mut Props) {
    let top = shape::push(&shape::cut_corner(2.5, 0.74, 0.12), 0.045);
    let flat = |place: Vec3| turned(place, Vec3::ONE, Vec3::X * -FRAC_PI_2);
    let board = aboard(flat(vec3(0.1, -0.945, -1.38)), OAK * 1.4)
        .rough(0.11)
        .look(Look::Wood);
    props.add(CARRIAGE, Layer::Solid, top, vec![board]);
    let edge = shape::frame(
        &shape::cut_corner(2.53, 0.77, 0.125),
        &shape::cut_corner(2.5, 0.74, 0.12),
        0.03,
    );
    let edge_at = aboard(flat(vec3(0.1, -0.938, -1.38)), BRASS)
        .rough(0.25)
        .metal(1.0);
    props.add(CARRIAGE, Layer::Solid, edge, vec![edge_at]);
}

/// A surface of turning around: `points` of (radius, height).
fn round(points: &[(f32, f32)]) -> Mesh {
    let points: Vec<_> = points.iter().map(|p| vec2(p.0, p.1)).collect();
    mesh::lathe(&points, 40)
}

fn lamp(props: &mut Props) {
    let foot = [
        (0.0, 0.0),
        (0.085, 0.0),
        (0.085, 0.012),
        (0.03, 0.03),
        (0.011, 0.05),
        (0.011, 0.22),
        (0.0, 0.22),
    ];
    let shade = [(0.13, 0.17), (0.128, 0.175), (0.062, 0.31), (0.0, 0.312)];
    let brass = aboard(at(LAMP, Vec3::ONE), BRASS).rough(0.2).metal(1.0);
    props.add(CARRIAGE, Layer::Solid, round(&foot), vec![brass]);
    // The shade glows itself and lets its lamp's light out below: no shadow of its own.
    let glass = aboard(at(LAMP, Vec3::ONE), vec3(0.9, 0.27, 0.045))
        .rough(0.5)
        .glow(0.55)
        .look(Look::Low);
    let mut hood = round(&shade);
    // Brightest at the lower rim, where the bulb is near.
    for corner in &mut hood.corners {
        corner.paint = Vec3::splat(1.6 - (corner.at.y - 0.17) * 7.5);
    }
    props.add(CARRIAGE, Layer::Bare, hood, vec![glass]);
}

/// Cup, saucer and two books.
fn tableware(props: &mut Props) {
    let cup = [
        (0.0, 0.0),
        (0.03, 0.0),
        (0.045, 0.02),
        (0.052, 0.085),
        (0.047, 0.085),
        (0.04, 0.03),
        (0.0, 0.025),
    ];
    let saucer = [
        (0.0, 0.0),
        (0.05, 0.0),
        (0.085, 0.014),
        (0.084, 0.018),
        (0.05, 0.006),
        (0.0, 0.006),
    ];
    let china =
        |place: Vec3| vec![aboard(at(place, Vec3::ONE), vec3(0.75, 0.69, 0.58)).rough(0.18)];
    props.add(
        CARRIAGE,
        Layer::Solid,
        round(&saucer),
        china(vec3(CUP.x, -0.9, CUP.y)),
    );
    props.add(
        CARRIAGE,
        Layer::Solid,
        round(&cup),
        china(vec3(CUP.x, -0.894, CUP.y)),
    );
    let book = |y: f32, turn: f32, tint: Vec3| {
        let by = turned(
            vec3(-0.98, y, -1.55),
            vec3(0.3, 0.034, 0.21),
            Vec3::Y * turn,
        );
        aboard(by, tint).rough(0.6)
    };
    let books = vec![
        book(-0.882, 0.2, vec3(0.3, 0.03, 0.025)),
        book(-0.847, -0.1, vec3(0.03, 0.09, 0.12)),
    ];
    props.add(CARRIAGE, Layer::Solid, mesh::block(0.05), books);
}

fn curtains(props: &mut Props) {
    const FOLDS: u32 = 90;
    let mut cloth = Mesh::default();
    for i in 0..=FOLDS {
        let u = i as f32 / FOLDS as f32;
        let fold = (u * 34.0 + hash(3.0) * 6.0).sin() * 0.042 + (u * 13.0).sin() * 0.014;
        for (y, wide) in [(1.0, 1.0), (0.1, 0.9), (-0.25, 0.62), (-0.9, 0.8)] {
            let x = (u - 0.5) * 0.44 * wide;
            cloth.corner(vec3(x, y, fold * (0.6 + 0.4 * wide)), Vec3::Z, vec2(u, y));
        }
    }
    for i in 0..FOLDS {
        for j in 0..3 {
            let (a, b) = (i * 4 + j, (i + 1) * 4 + j);
            cloth.order.extend([a, a + 1, b, b, a + 1, b + 1]);
        }
    }
    cloth.smooth();
    let mut hung = Vec::new();
    for i in WINDOWS {
        for side in [-1.0, 1.0] {
            let place = vec3(i * APART + side * (WINDOW.x / 2.0 + 0.12), 0.0, WALL + 0.2);
            hung.push(
                aboard(at(place, Vec3::ONE), vec3(0.19, 0.012, 0.024))
                    .rough(0.85)
                    .look(Look::Cloth),
            );
        }
    }
    props.add(CARRIAGE, Layer::Solid, cloth, hung);
}

/// The cover of the song playing, framed on the wall between two windows.
fn poster(props: &mut Props) {
    const SIDE: f32 = 0.56;
    let place = vec3(-APART / 2.0, 0.22, WALL + 0.1);
    let square = |side: f32| shape::cut_corner(side, side, 0.05);
    let rim = shape::frame(&square(SIDE + 0.07), &square(SIDE), 0.035);
    props.add(
        CARRIAGE,
        Layer::Solid,
        rim,
        vec![aboard(at(place, Vec3::ONE), BRASS).rough(0.25).metal(1.0)],
    );
    let sheet = shape::push(&square(SIDE), 0.012);
    let sheet_at = aboard(at(place, Vec3::ONE), Vec3::ONE)
        .rough(0.5)
        .look(Look::Poster)
        .seed(SIDE);
    props.add(CARRIAGE, Layer::Bare, sheet, vec![sheet_at]);
}

/// The lamps aboard; `glory` is a drop's light, `glow` what falls in from the world outside,
/// `spill` how much of their light reaches out.
pub fn lamps(sound: &Sound, glory: f32, glow: Vec3, spill: f32, lamps: &mut Vec<Lamp>) {
    // The table's lamp only hints at the song: lower in a calm part, up at a drop.
    let mood = 1.0 - 0.12 * sound.calm + 0.15 * glory;
    let warm = kelvin(2300.0);
    let bulb = LAMP + vec3(0.0, 0.2, 0.0);
    // Wide, so that cup and books throw long shadows over the table.
    lamps.push(Lamp::spot(
        bulb,
        3.2,
        warm * ((1.1 + 0.3 * sound.low) * mood),
        vec3(-0.35, -1.0, 0.0),
        1.45,
    ));
    lamps.push(Lamp::bulb(
        bulb + vec3(0.0, 0.05, 0.28),
        1.7,
        warm * (0.09 + 0.07 * sound.low),
    ));
    lamps.push(Lamp::bulb(vec3(-0.5, 1.2, 0.3), 6.5, warm * 3.6));
    // What the window lets in, in the world's colour: on its reveal from outside, and from
    // just inside on the curtains, the brass and the table.
    lamps.push(Lamp::bulb(vec3(-0.2, 0.2, WALL - 0.5), 4.0, glow * 2.5));
    lamps.push(Lamp::bulb(vec3(-0.9, 0.5, WALL + 0.5), 3.2, glow * 2.0));
    // The carriage's own light falls out of the windows onto what passes by.
    let out = vec3(0.0, -0.42, -1.0);
    let flood = Lamp::spot(
        vec3(0.0, 1.0, -2.0),
        26.0,
        warm * (spill * (10.0 + 2.0 * sound.level)),
        out,
        1.05,
    );
    lamps.push(Lamp {
        shadow: false,
        ..flood
    });
}
