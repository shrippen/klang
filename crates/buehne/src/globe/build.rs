//! The things of the globe: the ball, the lines on it, a quad for every light, and the
//! crosshair and the rings around the chosen place.

use glam::{Affine3A, Vec2, Vec3, Vec4, vec2};

use super::{Kind, Place, RADIUS, map, way};
use crate::mesh::{Mesh, grid};
use crate::props::{Layer, Props, Thing};

/// What a thing is (`Thing::kind`, read by `globe.wgsl`).
pub const BALL: f32 = 0.0;
pub const COAST: f32 = 1.0;
pub const BORDER: f32 = 2.0;
pub const TOWN: f32 = 3.0;
pub const AREA: f32 = 4.0;
pub const NAME: f32 = 5.0;
pub const CROSS: f32 = 6.0;
pub const PULSE: f32 = 7.0;

/// The same by the names the shader knows.
pub const KINDS: [(&str, f32); 8] = [
    ("BALL", BALL),
    ("COAST", COAST),
    ("BORDER", BORDER),
    ("TOWN", TOWN),
    ("AREA", AREA),
    ("NAME", NAME),
    ("CROSS", CROSS),
    ("PULSE", PULSE),
];

const PART: u32 = 0;
const ROUND: u32 = 384;
const DOWN: u32 = 192;
/// Lines lie this much above the ground.
const LIFT: f32 = 1.0004;

fn thing(kind: f32) -> Thing {
    Thing::new(Affine3A::IDENTITY, Vec3::ONE).kind(kind)
}

fn ball() -> Mesh {
    let mut mesh = Mesh::default();
    for row in 0..=DOWN {
        for column in 0..=ROUND {
            let lat = 90.0 - 180.0 * row as f32 / DOWN as f32;
            let lon = 360.0 * column as f32 / ROUND as f32 - 180.0;
            let out = way(lat, lon);
            mesh.corner(out * RADIUS, out, vec2(0.0, 0.0));
        }
    }
    grid(&mut mesh, 0, ROUND + 1, DOWN + 1);
    // Faces outwards: the back is not drawn.
    for face in mesh.order.as_chunks_mut::<3>().0 {
        face.swap(1, 2);
    }
    mesh
}

/// Ribbons without width: the shader gives them one in pixels. Each corner knows to which
/// side it goes (`uv.x`); the normal is the way there.
fn ribbons(lines: &[Vec<Vec3>]) -> Mesh {
    let mut mesh = Mesh::default();
    for line in lines.iter().filter(|line| line.len() > 1) {
        let first = mesh.corners.len() as u32;
        for (i, &at) in line.iter().enumerate() {
            let before = line[i.saturating_sub(1)];
            let after = line[(i + 1).min(line.len() - 1)];
            let across = at.cross(after - before).normalize_or_zero();
            for side in [-1.0, 1.0] {
                mesh.corner(at * RADIUS * LIFT, across, vec2(side, 0.0));
            }
        }
        for i in 0..line.len() as u32 - 1 {
            let a = first + i * 2;
            mesh.order.extend([a, a + 1, a + 2, a + 2, a + 1, a + 3]);
        }
    }
    mesh
}

/// Corners at -1..1, facing the eye in the shader.
pub fn quad() -> Mesh {
    let mut mesh = Mesh::default();
    let corners: [Vec2; 4] = [
        vec2(-1.0, -1.0),
        vec2(1.0, -1.0),
        vec2(1.0, 1.0),
        vec2(-1.0, 1.0),
    ];
    for corner in corners {
        mesh.corner(corner.extend(0.0), Vec3::Z, corner);
    }
    mesh.order.extend([0, 1, 2, 0, 2, 3]);
    mesh
}

pub fn all(props: &mut Props, places: &[Place]) {
    props.add(PART, Layer::Bare, ball(), vec![thing(BALL)]);
    let coasts = ribbons(&map::coasts());
    props.add(PART, Layer::Sheet, coasts, vec![thing(COAST)]);
    let borders = ribbons(&map::borders());
    props.add(PART, Layer::Sheet, borders, vec![thing(BORDER)]);

    // Areas below, the towns' lights on top of them.
    for (kind, look) in [(Kind::Area, AREA), (Kind::Town, TOWN)] {
        let these = places.iter().filter(|p| p.kind == kind && p.somewhere());
        let lights = these.map(|p| {
            let out = way(p.lat, p.lon);
            // The shader reads the way to the place from the tint.
            Thing::new(Affine3A::from_translation(out * RADIUS), out)
                .kind(look)
                .home(Vec4::new(p.stations as f32, 0.0, 0.0, 0.0))
        });
        props.add(PART, Layer::Sheet, quad(), lights.collect());
    }
    // Both follow numbers of the frame: nothing to change on a turn.
    let marks = vec![thing(PULSE), thing(CROSS)];
    props.add(PART, Layer::Sheet, quad(), marks);
}
