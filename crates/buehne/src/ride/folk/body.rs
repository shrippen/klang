//! The shapes people are built of: lofts with folds, hands, shoes and faces.
//!
//! ```text
//!  stations (place, half width, half depth, folds) ─► loft ─► one skin of rings
//! ```

use std::f32::consts::{PI, TAU};

use glam::{Affine3A, Quat, Vec2, Vec3, vec2, vec3};

use crate::mesh::{self, Mesh};
use crate::ride::build::at;

/// A cross-section of a loft.
#[derive(Clone, Copy)]
pub struct Ring {
    pub at: Vec3,
    pub wide: f32,
    pub deep: f32,
    /// How much the cloth creases here, as a share of the radius.
    pub fold: f32,
}

pub const fn ring(at: Vec3, wide: f32, deep: f32, fold: f32) -> Ring {
    Ring { at, wide, deep, fold }
}

/// Rings between the given ones, along a smooth line.
fn smoothed(stations: &[Ring], steps: u32) -> Vec<Ring> {
    let places: Vec<Vec3> = stations.iter().map(|r| r.at).collect();
    let line = mesh::curve(&places, steps);
    line.into_iter()
        .enumerate()
        .map(|(i, at_)| {
            let t = i as f32 / steps as f32;
            let from = (t.floor() as usize).min(stations.len() - 1);
            let to = (from + 1).min(stations.len() - 1);
            let share = t - from as f32;
            let (a, b) = (stations[from], stations[to]);
            let mix = |x: f32, y: f32| x + (y - x) * share;
            ring(at_, mix(a.wide, b.wide), mix(a.deep, b.deep), mix(a.fold, b.fold))
        })
        .collect()
}

/// One skin through `stations`, closed at both ends.
pub fn loft(stations: &[Ring], sides: u32, steps: u32) -> Mesh {
    let rings = smoothed(stations, steps);
    let last = rings.len() - 1;
    let mut out = Mesh::default();
    let flat = |r: &Ring| ring(r.at, 0.0, 0.0, 0.0);
    let all: Vec<(usize, Ring)> = std::iter::once((0, flat(&rings[0])))
        .chain(rings.iter().copied().enumerate())
        .chain([(last, flat(&rings[last]))])
        .collect();
    let mut side = Vec3::X;
    for &(i, r) in &all {
        let way = (rings[(i + 1).min(last)].at - rings[i.saturating_sub(1)].at).normalize_or(Vec3::Y);
        side = side.reject_from(way).normalize_or(Vec3::Z);
        let front = way.cross(side);
        for s in 0..sides {
            let turn = s as f32 / sides as f32 * TAU;
            let y = r.at.y;
            let crease = (turn * 7.0 + y * 19.0).sin() * 0.6 + (turn * 4.0 - y * 41.0).sin() * 0.4;
            let swell = 1.0 + r.fold * crease;
            let (sin, cos) = turn.sin_cos();
            let place = r.at + (side * cos * r.wide + front * sin * r.deep) * swell;
            out.corner(place, side * cos + front * sin, vec2(turn, y));
        }
    }
    for row in 0..all.len() as u32 - 1 {
        for s in 0..sides {
            let next = (s + 1) % sides;
            let [a, b] = [row * sides + s, row * sides + next];
            out.order.extend([a, b, b + sides, a, b + sides, a + sides]);
        }
    }
    outwards(&mut out, sides, all.len() as u32 / 2);
    mesh::weld(&mut out);
    out.smooth();
    out
}

/// Turns every face round if those of the middle row look inwards.
fn outwards(out: &mut Mesh, sides: u32, row: u32) {
    let face = (row * sides * 6) as usize;
    let [a, b, c] = [0, 1, 2].map(|i| out.corners[out.order[face + i] as usize]);
    if (b.at - a.at).cross(c.at - a.at).dot(a.normal) < 0.0 {
        out.order.chunks_mut(3).for_each(|t| t.swap(1, 2));
    }
}

/// A figure's mesh: parts in their colours.
#[derive(Default)]
pub struct Skin(pub Mesh);

impl Skin {
    pub fn part(&mut self, mesh: &Mesh, colour: Vec3) -> &mut Self {
        self.0.join(mesh, Affine3A::IDENTITY, colour);
        self
    }

    pub fn placed(&mut self, mesh: &Mesh, by: Affine3A, colour: Vec3) -> &mut Self {
        self.0.join(mesh, by, colour);
        self
    }

    pub fn loft(&mut self, stations: &[Ring], sides: u32, colour: Vec3) -> &mut Self {
        self.part(&loft(stations, sides, 5), colour)
    }

    pub fn ball(&mut self, centre: Vec3, size: Vec3, colour: Vec3) -> &mut Self {
        self.placed(&mesh::ball(9), at(centre, size), colour)
    }

    pub fn rod(&mut self, line: &[Vec3], radius: f32, colour: Vec3) -> &mut Self {
        self.part(&mesh::rod(&mesh::curve(line, 6), radius, 8), colour)
    }

    pub fn block(&mut self, centre: Vec3, size: Vec3, bevel: f32, colour: Vec3) -> &mut Self {
        self.placed(&mesh::soft_block(size, bevel, 3), at(centre, Vec3::ONE), colour)
    }

    /// A ring of rod round `centre`, flat: a collar, a hem, a scarf.
    pub fn band(&mut self, centre: Vec3, radii: Vec2, thick: f32, colour: Vec3) -> &mut Self {
        let line: Vec<Vec3> = (0..=24)
            .map(|i| {
                let turn = i as f32 / 24.0 * TAU;
                centre + vec3(turn.cos() * radii.x, (turn * 3.0).sin() * thick * 0.3, turn.sin() * radii.y)
            })
            .collect();
        self.part(&mesh::rod(&line, thick, 8), colour)
    }

    /// A hand at `wrist` whose fingers point `way`, the palm towards `palm`; `curl` 0..1.
    pub fn hand(&mut self, wrist: Vec3, way: Vec3, palm: Vec3, curl: f32, skin: Vec3) -> &mut Self {
        let way = way.normalize();
        let palm = palm.reject_from(way).normalize_or(Vec3::Z);
        let across = way.cross(palm);
        let shaped = [
            ring(wrist, 0.028, 0.021, 0.0),
            ring(wrist + way * 0.045, 0.043, 0.018, 0.0),
            ring(wrist + way * 0.085, 0.041, 0.014, 0.0),
        ];
        // `loft` takes its width along x: turned so it lies across the hand.
        let turn = Quat::from_rotation_arc(Vec3::X, across);
        let local: Vec<Ring> = shaped
            .iter()
            .map(|r| ring(turn.inverse() * (r.at - wrist), r.wide, r.deep, 0.0))
            .collect();
        let by = Affine3A::from_rotation_translation(turn, wrist);
        self.placed(&loft(&local, 12, 4), by, skin);
        for (i, long) in [0.048, 0.056, 0.053, 0.04].into_iter().enumerate() {
            let root = wrist + way * 0.085 + across * ((i as f32 - 1.5) * 0.021);
            let bent = (way + palm * curl).normalize();
            let tip = root + way * long * 0.5 + bent * long * 0.5 + palm * curl * long * 0.3;
            self.rod(&[root, root + way * long * 0.5, tip], 0.0112, skin);
        }
        let root = wrist + way * 0.03 - across * 0.038;
        let tip = root + way * 0.045 - across * 0.018 + palm * (0.012 + 0.02 * curl);
        self.rod(&[root, (root + tip) * 0.5 - across * 0.008, tip], 0.0125, skin)
    }

    /// A shoe with sole and laces, the heel at `heel`, pointing `turn` radians from front.
    pub fn shoe(&mut self, ankle: Vec3, turn: f32, colour: Vec3) -> &mut Self {
        let by = Affine3A::from_rotation_translation(Quat::from_rotation_y(turn), ankle);
        let upper = loft(
            &[
                ring(vec3(0.0, -0.015, -0.06), 0.048, 0.04, 0.0),
                ring(vec3(0.0, -0.005, 0.01), 0.056, 0.05, 0.02),
                ring(vec3(0.0, -0.03, 0.09), 0.056, 0.033, 0.0),
                ring(vec3(0.0, -0.038, 0.155), 0.043, 0.024, 0.0),
            ],
            16,
            4,
        );
        self.placed(&upper, by, colour);
        let sole = mesh::soft_block(vec3(0.102, 0.026, 0.225), 0.013, 3);
        self.placed(&sole, by * at(vec3(0.0, -0.055, 0.04), Vec3::ONE), colour * 0.6)
    }
}

/// What a face is made of.
pub struct Face {
    pub skin: Vec3,
    pub iris: Vec3,
    pub brow: Vec3,
    pub lips: Vec3,
    /// Width of the jaw and size of the nose, 1 the middle.
    pub jaw: f32,
    pub nose: f32,
}

/// Head, face and ears around `c`, the middle of the skull, looking along +z.
pub fn head(out: &mut Skin, c: Vec3, face: &Face) {
    let p = |x: f32, y: f32, z: f32| c + vec3(x, y, z);
    out.loft(
        &[
            ring(p(0.0, -0.11, 0.028), 0.022, 0.026, 0.0),
            ring(p(0.0, -0.088, 0.018), 0.05 * face.jaw, 0.062, 0.0),
            ring(p(0.0, -0.05, 0.006), 0.067 * face.jaw, 0.08, 0.0),
            ring(p(0.0, 0.0, 0.0), 0.076, 0.088, 0.0),
            ring(p(0.0, 0.052, -0.004), 0.078, 0.092, 0.0),
            ring(p(0.0, 0.095, -0.008), 0.058, 0.07, 0.0),
            ring(p(0.0, 0.112, -0.008), 0.02, 0.028, 0.0),
        ],
        32,
        face.skin,
    );
    // The nose: bridge, tip, wings.
    out.loft(
        &[
            ring(p(0.0, 0.016, 0.082), 0.008, 0.006, 0.0),
            ring(p(0.0, -0.012, 0.092), 0.01, 0.009, 0.0),
            ring(p(0.0, -0.028, 0.097), 0.015 * face.nose, 0.012 * face.nose, 0.0),
            ring(p(0.0, -0.038, 0.084), 0.011 * face.nose, 0.008, 0.0),
        ],
        12,
        face.skin * 0.96,
    );
    for x in [-0.031, 0.031] {
        out.ball(p(x, 0.008, 0.077), vec3(0.023, 0.012, 0.012), Vec3::splat(0.55));
        out.ball(p(x, 0.008, 0.083), Vec3::splat(0.0095), face.iris);
        out.rod(&[p(x - 0.014, 0.012, 0.08), p(x, 0.0175, 0.087), p(x + 0.014, 0.012, 0.08)], 0.0035, face.skin * 0.8);
        out.rod(&[p(x - 0.019, 0.026, 0.08), p(x, 0.033, 0.087), p(x + 0.019, 0.028, 0.078)], 0.0032, face.brow);
        // Ears.
        let side = x.signum();
        out.ball(p(side * 0.078, -0.008, -0.004), vec3(0.018, 0.05, 0.032), face.skin * 0.93);
        out.ball(p(side * 0.084, -0.008, 0.0), vec3(0.008, 0.028, 0.018), face.skin * 0.6);
    }
    out.rod(&[p(-0.022, -0.056, 0.075), p(0.0, -0.053, 0.084), p(0.022, -0.056, 0.075)], 0.0038, face.lips);
    out.rod(&[p(-0.018, -0.062, 0.074), p(0.0, -0.065, 0.08), p(0.018, -0.062, 0.074)], 0.0045, face.lips * 1.1);
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Hair {
    Short,
    Beard,
    Long,
    Bun,
    Curls,
    Tail,
    Bald,
}

/// The hair over the skull around `c`.
pub fn hair(out: &mut Skin, c: Vec3, kind: Hair, colour: Vec3) {
    let p = |x: f32, y: f32, z: f32| c + vec3(x, y, z);
    if kind == Hair::Bald {
        out.band(p(0.0, 0.0, -0.018), vec2(0.072, 0.078), 0.012, colour);
        return;
    }
    // A cap: high on the forehead, low in the neck.
    out.loft(
        &[
            ring(p(0.0, -0.045, -0.05), 0.058, 0.04, 0.05),
            ring(p(0.0, 0.0, -0.028), 0.083, 0.074, 0.04),
            ring(p(0.0, 0.055, -0.014), 0.085, 0.093, 0.035),
            ring(p(0.0, 0.098, -0.008), 0.064, 0.078, 0.03),
            ring(p(0.0, 0.119, -0.006), 0.018, 0.028, 0.0),
        ],
        40,
        colour,
    );
    // A fringe swept to one side.
    out.rod(&[p(-0.064, 0.05, 0.05), p(-0.015, 0.082, 0.078), p(0.062, 0.058, 0.056)], 0.014, colour * 1.1);
    match kind {
        Hair::Long => {
            out.loft(
                &[
                    ring(p(0.0, 0.01, -0.045), 0.086, 0.05, 0.05),
                    ring(p(0.0, -0.09, -0.06), 0.092, 0.042, 0.1),
                    ring(p(0.0, -0.19, -0.07), 0.105, 0.035, 0.14),
                    ring(p(0.0, -0.25, -0.066), 0.07, 0.02, 0.1),
                ],
                40,
                colour,
            );
            for x in [-0.078, 0.078] {
                out.loft(
                    &[ring(p(x, 0.04, 0.02), 0.018, 0.03, 0.1), ring(p(x * 1.12, -0.09, 0.012), 0.022, 0.022, 0.15), ring(p(x, -0.18, 0.0), 0.006, 0.008, 0.0)],
                    14,
                    colour,
                );
            }
        }
        Hair::Bun => {
            out.ball(p(0.0, 0.075, -0.095), Vec3::splat(0.075), colour);
            out.band(p(0.0, 0.075, -0.075), vec2(0.03, 0.02), 0.008, colour * 0.6);
        }
        Hair::Tail => {
            out.loft(
                &[
                    ring(p(0.0, 0.055, -0.095), 0.022, 0.022, 0.0),
                    ring(p(0.0, 0.01, -0.145), 0.042, 0.035, 0.1),
                    ring(p(0.0, -0.085, -0.14), 0.033, 0.028, 0.14),
                    ring(p(0.0, -0.18, -0.115), 0.008, 0.008, 0.0),
                ],
                20,
                colour,
            );
        }
        Hair::Curls => {
            for i in 0..70 {
                // Spread over the upper back of the head by the golden angle.
                let t = (i as f32 + 0.5) / 70.0;
                let turn = i as f32 * 2.399_963;
                let up = 1.0 - 1.35 * t;
                let out_ = (1.0 - up * up).sqrt();
                let way = vec3(turn.cos() * out_, up, turn.sin() * out_);
                if way.z > 0.45 && way.y < 0.6 {
                    continue;
                }
                let place = c + way * vec3(0.094, 0.105, 0.1) + vec3(0.0, 0.012, -0.008);
                out.ball(place, Vec3::splat(0.035 + 0.01 * (turn * 3.0).sin()), colour * (1.0 + 0.25 * (turn * 5.0).sin()));
            }
        }
        Hair::Beard => {
            out.loft(
                &[
                    ring(p(0.0, -0.135, 0.045), 0.012, 0.012, 0.0),
                    ring(p(0.0, -0.103, 0.045), 0.048, 0.046, 0.12),
                    ring(p(0.0, -0.075, 0.034), 0.064, 0.056, 0.1),
                    ring(p(0.0, -0.048, 0.008), 0.072, 0.062, 0.05),
                ],
                32,
                colour,
            );
            out.rod(&[p(-0.036, -0.058, 0.082), p(0.0, -0.045, 0.094), p(0.036, -0.058, 0.082)], 0.008, colour);
        }
        Hair::Short | Hair::Bald => {}
    }
}

/// A turn of `PI` of the way round: what a brim or a hood covers.
pub fn arc(centre: Vec3, radii: Vec2, from: f32, to: f32) -> Vec<Vec3> {
    (0..=16)
        .map(|i| {
            let turn = (from + (to - from) * i as f32 / 16.0) * PI;
            centre + vec3(turn.cos() * radii.x, 0.0, turn.sin() * radii.y)
        })
        .collect()
}
