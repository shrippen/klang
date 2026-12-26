//! The carriage: a wall of dark wood with brass-framed windows, a table, a lamp, curtains,
//! and the room around them for who looks about. The passenger's eyes are at the origin and
//! look out along -z.
//!
//! ```text
//!   seen from the end          ceiling
//!                      |window             back| wall
//!                      |wall    eyes   _   with| door
//!                      |  table  o    | |      |
//!                      |    |    bench|_|      |
//!                          floor
//! ```

use std::f32::consts::FRAC_PI_2;

use glam::{Vec2, Vec3, vec2, vec3};

use super::build::{Look, Looks, aboard, at, turned};
use super::world::CARRIAGE;
use crate::light::{Lamp, kelvin};
use crate::mesh::{self, Mesh, hash};
use crate::props::{Layer, Props, Thing};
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

/// The floor's top and the ceiling's underside.
const FLOOR: f32 = -1.68;
const CEILING: f32 = 1.72;
/// Where the wall behind the passenger stands, and the end walls to each side.
const BACK: f32 = 1.5;
const ENDS: f32 = APART * 2.5;
/// How far long pieces run into the end walls, past their own cut edges.
const INTO: f32 = 0.15;
/// Floorboards side by side.
const PLANKS: u32 = 15;
/// So rough that nothing of the world outside is mirrored indoors.
const MATTE: f32 = 1.0;
/// Light thrown back under the table and along the carriage, as a faint glow of what it
/// falls on: no lamp is spent on it.
const BOUNCE: f32 = 0.07;
/// From one stile of the back wall to the next; the doors stand between them.
const STILES: f32 = APART / 3.0;
const VELVET: Vec3 = vec3(0.15, 0.012, 0.022);
const CARPET: Vec3 = vec3(0.11, 0.018, 0.016);

pub fn props(props: &mut Props) {
    wall(props);
    table(props);
    lamp(props);
    tableware(props);
    curtains(props);
    poster(props);
    room(props);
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

/// A matte box of the room, `size` metres around `place`.
fn part(place: Vec3, size: Vec3, tint: Vec3) -> Thing {
    aboard(at(place, size), tint).rough(MATTE)
}

/// Floor, ceiling, walls and benches: what a headset sees beside the windows.
fn room(props: &mut Props) {
    let mut parts = floor();
    parts.extend(ceiling());
    parts.extend(walls());
    for i in WINDOWS {
        parts.extend(bench(i * APART));
    }
    // The table's leg and its foot.
    let brass = |place, size| part(place, size, BRASS * 0.5).metal(1.0);
    parts.push(brass(
        vec3(0.1, (FLOOR - 0.96) / 2.0, -1.38),
        vec3(0.08, -0.96 - FLOOR, 0.08),
    ));
    parts.push(brass(
        vec3(0.1, FLOOR + 0.015, -1.38),
        vec3(0.5, 0.03, 0.34),
    ));
    props.add(CARRIAGE, Layer::Solid, mesh::block(0.004), parts);
}

/// Boards along the train on a closed bed, a rug under the table and a runner behind.
fn floor() -> Vec<Thing> {
    let long = 2.0 * (ENDS + INTO);
    let deep = BACK - WALL;
    let wide = deep / PLANKS as f32;
    let bed = part(
        vec3(0.0, FLOOR - 0.08, (WALL + BACK) / 2.0),
        vec3(long, 0.1, deep + INTO),
        DARK,
    );
    let mut parts = vec![bed];
    for i in 0..PLANKS {
        let n = i as f32;
        let place = vec3(0.0, FLOOR - 0.02, WALL + (n + 0.5) * wide);
        let tint = OAK * (0.75 + 0.4 * hash(n));
        let plank = part(place, vec3(long, 0.04, wide - 0.006), tint);
        parts.push(plank.look(Look::Wood).seed(hash(n + 5.0)).glow(BOUNCE));
    }
    let cloth =
        |y: f32, z: f32, size: Vec3, tint| part(vec3(0.0, FLOOR + y, z), size, tint).glow(BOUNCE);
    parts.extend([
        cloth(0.004, -0.95, vec3(2.9, 0.008, 1.2), BRASS * 0.25),
        cloth(0.007, -0.95, vec3(2.76, 0.008, 1.06), CARPET),
        cloth(0.004, 1.05, vec3(long, 0.008, 0.6), BRASS * 0.25),
        cloth(0.007, 1.05, vec3(long, 0.008, 0.5), CARPET),
    ]);
    parts
}

/// The ceiling with its beams, and the lamp whose light fills the room.
fn ceiling() -> Vec<Thing> {
    let middle = (WALL + BACK) / 2.0;
    let slab = part(
        vec3(0.0, CEILING + 0.05, middle),
        vec3(2.0 * (ENDS + INTO), 0.1, BACK - WALL + INTO),
        OAK * 0.45,
    );
    let mut parts = vec![slab.look(Look::Wood)];
    for i in WINDOWS.into_iter().chain([3.0]) {
        let place = vec3((i - 0.5) * APART, CEILING - 0.02, middle);
        let beam = part(place, vec3(0.14, 0.07, BACK - WALL), OAK * 0.8);
        parts.push(beam.look(Look::Wood));
    }
    // A lamp over every bay; only the passenger's lights the room (`lamps`).
    for i in WINDOWS {
        let lamp =
            |y: f32, size: Vec3, tint| part(vec3(i * APART - 0.5, CEILING - y, 0.3), size, tint);
        parts.push(lamp(0.015, vec3(0.44, 0.03, 0.3), BRASS * 0.4).metal(1.0));
        parts.push(lamp(0.045, vec3(0.3, 0.04, 0.18), vec3(0.9, 0.5, 0.2)).glow(0.3));
    }
    parts
}

/// The wall behind with its doors to the corridor, and a door at each end.
fn walls() -> Vec<Thing> {
    let (high, mid) = (CEILING - FLOOR, (CEILING + FLOOR) / 2.0);
    let wood = |place, size, tint| part(place, size, tint).look(Look::Wood);
    let back = vec3(0.0, mid, BACK + 0.05);
    let mut parts = vec![wood(back, vec3(2.0 * (ENDS + INTO), high, 0.1), OAK * 0.8)];
    for (y, thick) in [(-0.7, 0.06), (1.0, 0.05), (FLOOR + 0.08, 0.16)] {
        let size = vec3(2.0 * ENDS, thick, 0.04);
        parts.push(wood(vec3(0.0, y, BACK - 0.01), size, OAK * 1.3));
    }
    for i in -7..=7 {
        let place = vec3(i as f32 * STILES, mid, BACK - 0.01);
        parts.push(wood(place, vec3(0.08, high, 0.03), OAK * 1.2));
    }
    let stand = FLOOR + 1.33;
    for x in [-2.1, APART + 2.1] {
        parts.extend(door(vec3(x, stand, BACK), Vec3::NEG_Z));
    }
    for side in [-1.0, 1.0] {
        let end = vec3(side * (ENDS + 0.05), mid, (WALL + BACK) / 2.0);
        parts.push(wood(end, vec3(0.1, high, BACK - WALL + INTO), OAK * 0.8));
        let place = vec3(side * ENDS, stand, 0.7);
        parts.extend(door(place, Vec3::X * -side));
    }
    parts
}

/// A door in a wall that faces `out`: frame, leaf, two fields and a brass knob.
fn door(place: Vec3, out: Vec3) -> [Thing; 5] {
    // Laid out in x and y; an end wall turns x into z.
    let flat = |x: f32, y: f32, z: f32| {
        if out.x == 0.0 {
            vec3(x, y, z)
        } else {
            vec3(z, y, x)
        }
    };
    let leaf = |y: f32, off: f32, wide: f32, high: f32, tint: Vec3| {
        let at = place + flat(0.0, y, 0.0) + out * off;
        part(at, flat(wide, high, 0.04), tint).look(Look::Wood)
    };
    let knob = place + flat(0.34, 0.0, 0.0) + out * 0.1;
    [
        leaf(0.0, 0.02, 1.06, 2.66, OAK * 1.5),
        leaf(-0.03, 0.035, 0.9, 2.56, OAK),
        leaf(0.6, 0.05, 0.66, 0.9, OAK * 1.25),
        leaf(-0.65, 0.05, 0.66, 0.9, OAK * 1.25),
        part(knob, flat(0.07, 0.07, 0.05), BRASS).metal(1.0),
    ]
}

/// A velvet bench with its back to the corridor, facing the window.
fn bench(x: f32) -> [Thing; 4] {
    let velvet = |y: f32, z: f32, size: Vec3| part(vec3(x, y, z), size, VELVET);
    let oak = |y: f32, z: f32, size: Vec3| part(vec3(x, y, z), size, OAK).look(Look::Wood);
    [
        oak((FLOOR - 1.27) / 2.0, 0.25, vec3(2.3, -1.27 - FLOOR, 0.5)),
        velvet(-1.2, 0.2, vec3(2.4, 0.15, 0.66)),
        velvet(-0.76, 0.56, vec3(2.4, 0.86, 0.14)),
        oak(-0.3, 0.57, vec3(2.46, 0.07, 0.17)),
    ]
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
