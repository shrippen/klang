//! What lies beside the track in every world: masts, the parapet, and the platforms with
//! the name of the song on their sign.

use glam::{Vec3, vec2, vec3, vec4};

use super::build::{Look, Looks, Place, aboard, at, beside, platform, turned};
use super::studio;
use super::world::{PERIOD, TRACK};
use crate::light::{Lamp, kelvin};
use crate::mesh::{self, Mesh, hash};
use crate::props::{Layer, Props};
use crate::shape;

const STEEL: Vec3 = vec3(0.09, 0.1, 0.12);
/// From one mast to the next.
const MASTS: f32 = 42.0;
/// Metres of a platform to each side of its sign.
pub const HALF: f32 = 23.0;
/// The sign's size.
pub const SIGN: [f32; 2] = [4.4, 0.86];
/// The roof, low enough that its tubes of light are seen from the window.
const ROOF: f32 = 2.6;
/// The platform's floor, below the eyes of who sits.
const FLOOR: f32 = -1.28;

pub fn props(props: &mut Props) {
    masts(props);
    halls(props);
    roof(props);
    benches(props);
    sign(props);
    // Draft: the new people; `KLANG_OLDFOLK` keeps those of before.
    if std::env::var_os("KLANG_OLDFOLK").is_some() || studio::chosen().is_some() {
        people(props);
    } else {
        super::folk::props(props);
    }
}

fn masts(props: &mut Props) {
    let mut mast = Mesh::default();
    let post = mesh::block(0.08);
    mast.join(
        &post,
        at(vec3(0.0, -1.0, -3.9), vec3(0.2, 14.0, 0.26)),
        Vec3::ONE,
    )
    .join(
        &post,
        at(vec3(0.0, 4.3, -2.7), vec3(0.12, 0.12, 2.6)),
        Vec3::ONE,
    )
    .join(
        &post,
        turned(vec3(0.0, 3.7, -3.2), vec3(0.07, 0.07, 1.8), Vec3::X * 0.7),
        Vec3::ONE,
    );
    let count = (PERIOD / MASTS) as i32;
    let place = |i: i32| i as f32 * MASTS + MASTS / 2.0;
    let steel = (0..count).map(|i| {
        beside(at(Vec3::X * place(i), Vec3::ONE), STEEL)
            .rough(0.45)
            .metal(0.9)
    });
    props.add(TRACK, Layer::Solid, mast, steel.collect());
    let lights = (0..count).map(|i| {
        let by = at(vec3(place(i), 2.6, -3.72), vec3(0.09, 0.5, 0.06));
        beside(by, vec3(0.5, 0.8, 1.0)).glow(3.0).look(Look::High)
    });
    props.add(TRACK, Layer::Bare, mesh::block(0.1), lights.collect());
    let wires = [(4.6, -2.0), (3.5, -2.0), (4.9, -3.9)].map(|(y, z)| {
        aboard(at(vec3(0.0, y, z), vec3(400.0, 0.022, 0.022)), STEEL)
            .rough(0.4)
            .metal(0.9)
    });
    props.add(TRACK, Layer::Bare, mesh::block(0.0), wires.to_vec());
}

/// Slab, roof and back wall, the boards on it, the edge line.
fn halls(props: &mut Props) {
    let slab = [
        platform(
            at(vec3(0.0, FLOOR - 0.35, -5.7), vec3(2.0 * HALF, 0.7, 5.0)),
            vec3(0.24, 0.235, 0.23),
        ),
        platform(
            at(vec3(0.0, ROOF, -5.9), vec3(2.0 * HALF - 4.0, 0.14, 4.8)),
            vec3(0.13, 0.13, 0.14),
        ),
        platform(
            at(vec3(0.0, 1.6, -8.3), vec3(2.0 * HALF - 4.0, 6.0, 0.2)),
            vec3(0.19, 0.075, 0.05),
        ),
    ];
    props.add(
        TRACK,
        Layer::Solid,
        mesh::block(0.004),
        slab[..2]
            .iter()
            .map(|t| t.rough(0.75).look(Look::Concrete))
            .chain([slab[2]
                .rough(0.75)
                .look(Look::Concrete)
                .home(sided(Side::Inland))])
            .collect(),
    );
    seaside_rail(props);
    // Lit boards on the back wall: colour and depth behind those who wait.
    let boards = [
        (-10.5, vec3(0.05, 0.55, 0.6)),
        (-4.4, vec3(0.75, 0.1, 0.16)),
        (4.6, vec3(0.8, 0.45, 0.05)),
        (10.5, vec3(0.3, 0.1, 0.7)),
    ];
    let boards = boards.map(|(x, tint)| {
        platform(at(vec3(x, 0.35, -8.18), vec3(1.1, 1.5, 0.04)), tint)
            .glow(0.28)
            .home(sided(Side::Inland))
            .look(Look::Board)
            .seed(x)
    });
    props.add(TRACK, Layer::Bare, mesh::block(0.02), boards.to_vec());

    let line = platform(
        at(
            vec3(0.0, FLOOR + 0.004, -3.52),
            vec3(2.0 * HALF, 0.012, 0.14),
        ),
        vec3(0.95, 0.68, 0.12),
    );
    props.add(
        TRACK,
        Layer::Bare,
        mesh::block(0.0),
        vec![line.rough(0.6).glow(0.12)],
    );
}

/// Which platform things stand only at the sea, which only away from it.
#[derive(Clone, Copy)]
enum Side {
    Inland = 1,
    Sea = 2,
}

fn sided(side: Side) -> glam::Vec4 {
    glam::vec4(2.0, 0.0, side as u32 as f32, 0.0)
}

/// Where the sea is, an open white rail instead of the wall.
fn seaside_rail(props: &mut Props) {
    let white = vec3(0.6, 0.58, 0.52);
    let part = |place: Vec3, size: Vec3| {
        platform(at(place, size), white)
            .rough(0.5)
            .home(sided(Side::Sea))
    };
    let rails =
        [FLOOR + 1.0, FLOOR + 0.55].map(|y| part(vec3(0.0, y, -8.1), vec3(2.0 * HALF, 0.07, 0.07)));
    let posts = (-15..=15).map(|i| {
        part(
            vec3(i as f32 * 1.5, FLOOR + 0.5, -8.1),
            vec3(0.08, 1.05, 0.08),
        )
    });
    let things = rails.into_iter().chain(posts).collect();
    props.add(TRACK, Layer::Solid, mesh::block(0.05), things);
}

/// The posts under the roof and its tubes of light.
fn roof(props: &mut Props) {
    let mut post = Mesh::default();
    let bar = mesh::block(0.06);
    post.join(
        &bar,
        at(vec3(0.0, 0.65, 0.0), vec3(0.2, 3.9, 0.2)),
        Vec3::ONE,
    )
    .join(
        &bar,
        turned(vec3(0.0, 2.1, 0.5), vec3(0.09, 0.09, 1.3), Vec3::X * -0.6),
        Vec3::ONE,
    )
    .join(
        &bar,
        turned(vec3(0.0, 2.1, -0.5), vec3(0.09, 0.09, 1.3), Vec3::X * 0.6),
        Vec3::ONE,
    );
    let posts = (-2..3).map(|i| {
        let x = i as f32 * 9.0 + if i < 0 { -1.5 } else { 1.5 };
        platform(at(vec3(x, 0.0, -6.7), Vec3::ONE), STEEL)
            .rough(0.4)
            .metal(0.8)
    });
    props.add(TRACK, Layer::Solid, post, posts.collect());

    let tubes = (-2..3).map(|i| {
        let by = at(
            vec3(i as f32 * 7.0, ROOF - 0.16, -6.9),
            vec3(3.6, 0.07, 0.16),
        );
        platform(by, vec3(1.0, 0.9, 0.74)).glow(7.0).look(Look::Mid)
    });
    props.add(TRACK, Layer::Bare, mesh::block(0.2), tubes.collect());
}

fn benches(props: &mut Props) {
    let bar = mesh::block(0.06);
    let mut bench = Mesh::default();
    for i in 0..4 {
        let slat = at(vec3(0.0, 0.45, i as f32 * 0.11), vec3(1.9, 0.035, 0.09));
        bench.join(&bar, slat, vec3(1.0, 0.6, 0.35));
    }
    for i in 0..3 {
        let slat = at(
            vec3(0.0, 0.62 + i as f32 * 0.13, -0.09),
            vec3(1.9, 0.1, 0.035),
        );
        bench.join(&bar, slat, vec3(1.0, 0.6, 0.35));
    }
    for x in [-0.8, 0.8] {
        bench.join(
            &bar,
            at(vec3(x, 0.22, 0.15), vec3(0.06, 0.45, 0.4)),
            Vec3::splat(0.3),
        );
    }
    let benches = [-13.0, -6.2, 7.4, 14.2]
        .map(|x| platform(at(vec3(x, FLOOR, -7.7), Vec3::ONE), Vec3::splat(0.4)).rough(0.5));
    props.add(TRACK, Layer::Solid, bench, benches.to_vec());
}

/// The board with the song's name, on its legs.
fn sign(props: &mut Props) {
    let board = shape::push(&shape::cut_corner(SIGN[0], SIGN[1], 0.14), 0.05);
    let rim = shape::frame(
        &shape::cut_corner(SIGN[0] + 0.12, SIGN[1] + 0.12, 0.17),
        &shape::cut_corner(SIGN[0], SIGN[1], 0.14),
        0.09,
    );
    let there = vec3(0.0, 0.75, -6.35);
    props.add(
        TRACK,
        Layer::Solid,
        rim,
        vec![platform(at(there, Vec3::ONE), STEEL).rough(0.35).metal(0.9)],
    );
    let words = platform(at(there, Vec3::ONE), Vec3::ONE)
        .rough(0.45)
        .look(Look::Sign);
    props.add(TRACK, Layer::Bare, board, vec![words]);
    let legs = [-1.7, 1.7].map(|x| {
        platform(at(vec3(x, -0.5, -6.38), vec3(0.08, 1.7, 0.08)), STEEL)
            .rough(0.4)
            .metal(0.9)
    });
    props.add(TRACK, Layer::Solid, mesh::block(0.1), legs.to_vec());
}

/// Coat, legs, head, hair and arms of one who waits.
fn person_mesh() -> Mesh {
    let turn = |points: &[(f32, f32)]| {
        let mut body = mesh::lathe(
            &points.iter().map(|p| vec2(p.0, p.1)).collect::<Vec<_>>(),
            20,
        );
        for corner in &mut body.corners {
            corner.at.z *= 0.62;
        }
        body
    };
    let coat = turn(&[
        (0.0, 0.42),
        (0.24, 0.42),
        (0.25, 0.5),
        (0.19, 0.95),
        (0.225, 1.3),
        (0.2, 1.42),
        (0.08, 1.49),
        (0.055, 1.56),
        (0.0, 1.56),
    ]);
    let leg = turn(&[
        (0.0, 0.0),
        (0.075, 0.0),
        (0.06, 0.1),
        (0.085, 0.5),
        (0.0, 0.5),
    ]);
    let skin = vec3(0.62, 0.36, 0.24);
    let mut person = Mesh::default();
    person
        .join(&coat, at(Vec3::ZERO, Vec3::ONE), Vec3::ONE)
        .join(&leg, at(vec3(-0.1, 0.0, 0.0), Vec3::ONE), Vec3::splat(0.2))
        .join(&leg, at(vec3(0.1, 0.0, 0.04), Vec3::ONE), Vec3::splat(0.2))
        .join(
            &mesh::ball(12),
            at(vec3(0.0, 1.66, 0.01), vec3(0.19, 0.25, 0.22)),
            skin,
        )
        .join(
            &mesh::ball(10),
            at(vec3(0.0, 1.71, -0.025), vec3(0.21, 0.22, 0.23)),
            vec3(0.12, 0.08, 0.06),
        );
    let arm = mesh::tube(0.4, 10);
    for side in [-1.0, 1.0] {
        let by = turned(
            vec3(side * 0.24, 1.08, 0.02),
            vec3(0.11, 0.6, 0.12),
            vec3(-0.12, 0.0, side * 0.12),
        );
        person.join(&arm, by, Vec3::splat(0.92));
    }
    person
}

/// People who wait.
fn people(props: &mut Props) {
    let coats = [
        vec3(0.2, 0.05, 0.045),
        vec3(0.05, 0.1, 0.17),
        vec3(0.14, 0.13, 0.06),
        vec3(0.3, 0.22, 0.12),
        vec3(0.05, 0.05, 0.06),
    ];
    // Three of them near the sign, where the window looks when the train stands.
    let places = [-16.5, -12.0, -7.8, -4.3, -3.4, 3.7, 8.2, 11.6, 13.0, 17.5];
    let waiting = places.iter().enumerate().map(|(i, &x): (usize, &f32)| {
        let n = i as f32;
        let size = 0.93 + hash(n * 7.0) * 0.13;
        let by = turned(
            vec3(x, FLOOR, -4.7 - hash(n * 3.0) * 1.9),
            Vec3::splat(size),
            Vec3::Y * ((hash(n * 5.0) - 0.5) * 2.4),
        );
        // They bob to the beat a little, each in a band of its own.
        platform(by, coats[i % coats.len()])
            .rough(0.85)
            .seed(hash(n * 9.0))
    });
    let Some(style) = studio::chosen() else {
        props.add(TRACK, Layer::Solid, person_mesh(), waiting.collect());
        return;
    };
    // Draft: who waits is the style's figure.
    for (mat, piece) in studio::waiting(style).pieces() {
        let code = (mat as u32 + 16 * style as u32) as f32;
        let figures = places.iter().enumerate().map(|(i, &x): (usize, &f32)| {
            let place = vec3(x, FLOOR, -4.7 - hash(i as f32 * 3.0) * 1.9);
            platform(at(place, Vec3::ONE), style.colour(mat))
                .home(vec4(Place::Platform as i32 as f32, 0.0, 0.0, code))
                .rough(style.rough(mat))
                .look(Look::Model)
        });
        props.add(TRACK, Layer::Solid, piece, figures.collect());
    }
}

/// The light of a platform `x` metres ahead.
pub fn lamps(x: f32, level: f32, lamps: &mut Vec<Lamp>) {
    if x.abs() > 60.0 {
        return;
    }
    let white = kelvin(3800.0) * (0.96 + 0.08 * level);
    // Under each tube a cone of light; who stands in it throws a shadow.
    for i in -1..=1 {
        let place = vec3(x + i as f32 * 7.0, ROOF - 0.25, -5.6);
        let cone = Lamp::spot(place, 9.0, white * 13.0, vec3(0.0, -1.0, -0.12), 1.05);
        lamps.push(cone.halo(0.32));
        lamps.push(Lamp::bulb(place + vec3(3.5, -0.3, -1.6), 6.0, white * 1.2));
    }
}
