//! Meshes, built by code. Every builder makes its shape around the origin, one metre large
//! unless it says otherwise; `Mesh::join` puts several together (a person, a car).

use std::f32::consts::{PI, TAU};

use bytemuck::{Pod, Zeroable};
use glam::{Affine3A, Vec2, Vec3, vec2, vec3};

#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct Corner {
    pub at: Vec3,
    pub normal: Vec3,
    /// On the surface, in whatever measure suits the shape.
    pub uv: Vec2,
    /// The middle of the piece this corner belongs to: a scene can let the pieces of one mesh
    /// drift apart (the rock of a cave). The origin for a shape of one piece.
    pub hub: Vec3,
    /// What the corner is made of beside its instance's tint, e.g. skin over a coat's cloth.
    pub paint: Vec3,
}

#[derive(Clone, Debug, Default)]
pub struct Mesh {
    pub corners: Vec<Corner>,
    pub order: Vec<u32>,
}

const WHITE: Vec3 = Vec3::ONE;

impl Mesh {
    pub fn corner(&mut self, at: Vec3, normal: Vec3, uv: Vec2) -> u32 {
        self.corners.push(Corner {
            at,
            normal,
            uv,
            hub: Vec3::ZERO,
            paint: WHITE,
        });
        self.corners.len() as u32 - 1
    }

    /// A flat face of four corners, counter-clockwise as seen from its front.
    pub fn face(&mut self, at: [Vec3; 4]) {
        let normal = (at[1] - at[0]).cross(at[2] - at[0]).normalize_or_zero();
        let wide = at[0].distance(at[1]);
        let high = at[0].distance(at[3]);
        let uv = [
            Vec2::ZERO,
            vec2(wide, 0.0),
            vec2(wide, high),
            vec2(0.0, high),
        ];
        let first = self.corners.len() as u32;
        for (at, uv) in at.into_iter().zip(uv) {
            self.corner(at, normal, uv);
        }
        self.order
            .extend([0, 1, 2, 0, 2, 3].map(|step| first + step));
    }

    /// Adds `other`, moved by `by` and painted.
    pub fn join(&mut self, other: &Mesh, by: Affine3A, paint: Vec3) -> &mut Self {
        let first = self.corners.len() as u32;
        let turn = by.matrix3.inverse().transpose();
        self.corners.extend(other.corners.iter().map(|c| Corner {
            at: by.transform_point3(c.at),
            normal: Vec3::from(turn * glam::Vec3A::from(c.normal)).normalize_or_zero(),
            hub: by.transform_point3(c.hub),
            paint: c.paint * paint,
            ..*c
        }));
        self.order.extend(other.order.iter().map(|at| first + at));
        self
    }

    /// Normals as the surface curves: each corner's is the mean of the faces around it.
    pub fn smooth(&mut self) {
        for corner in &mut self.corners {
            corner.normal = Vec3::ZERO;
        }
        for face in self.order.as_chunks::<3>().0 {
            let [a, b, c] = face.map(|i| i as usize);
            let (pa, pb, pc) = (self.corners[a].at, self.corners[b].at, self.corners[c].at);
            let across = (pb - pa).cross(pc - pa);
            for i in [a, b, c] {
                self.corners[i].normal += across;
            }
        }
        for corner in &mut self.corners {
            corner.normal = corner.normal.normalize_or_zero();
        }
    }
}

/// A cube of one metre whose edges are cut by `bevel`: they catch the light.
pub fn block(bevel: f32) -> Mesh {
    let mut mesh = Mesh::default();
    let (h, i) = (0.5, 0.5 - bevel);
    let axes = [
        (Vec3::X, Vec3::Y, Vec3::Z),
        (Vec3::Y, Vec3::Z, Vec3::X),
        (Vec3::Z, Vec3::X, Vec3::Y),
    ];
    for (n, u, v) in axes {
        for side in [1.0, -1.0] {
            let (n, u) = (n * side, u * side);
            mesh.face([
                (-u - v) * i + n * h,
                (u - v) * i + n * h,
                (u + v) * i + n * h,
                (v - u) * i + n * h,
            ]);
            if bevel <= 0.0 {
                continue;
            }
            // The cut edge from this side to the next axis' side, both ways.
            for (to, along) in [(u, v), (-u, -v)] {
                let (a, b) = (n * h + to * i, n * i + to * h);
                mesh.face([a - along * i, b - along * i, b + along * i, a + along * i]);
            }
        }
    }
    if bevel > 0.0 {
        for x in [-1.0, 1.0] {
            for y in [-1.0, 1.0] {
                for z in [-1.0, 1.0] {
                    corner_cut(&mut mesh, vec3(x, y, z), h, i);
                }
            }
        }
    }
    mesh
}

fn corner_cut(mesh: &mut Mesh, to: Vec3, h: f32, i: f32) {
    let points = [vec3(h, i, i) * to, vec3(i, h, i) * to, vec3(i, i, h) * to];
    let turned = to.x * to.y * to.z < 0.0;
    let normal = to.normalize();
    let first = mesh.corners.len() as u32;
    for at in points {
        mesh.corner(at, normal, Vec2::ZERO);
    }
    mesh.order.extend(if turned {
        [first, first + 2, first + 1]
    } else {
        [first, first + 1, first + 2]
    });
}

/// A profile of (radius, height) from bottom to top, turned around the y axis. Corners of the
/// profile sharper than about 40 degrees stay sharp.
pub fn lathe(profile: &[Vec2], sides: u32) -> Mesh {
    const SHARP: f32 = 0.76;
    let mut mesh = Mesh::default();
    let way = |i: usize| (profile[i + 1] - profile[i]).normalize_or_zero();
    let out = |w: Vec2| vec2(w.y, -w.x);
    let steps = profile.len() - 1;
    let mut along = 0.0;
    for i in 0..steps {
        let here = way(i);
        let soft = |other: usize| {
            let there = way(other);
            if here.dot(there) > SHARP {
                (here + there).normalize()
            } else {
                here
            }
        };
        let ends = [
            if i > 0 { soft(i - 1) } else { here },
            if i + 1 < steps { soft(i + 1) } else { here },
        ];
        let first = mesh.corners.len() as u32;
        for s in 0..=sides {
            let (sin, cos) = (s as f32 / sides as f32 * TAU).sin_cos();
            for (end, facing) in ends.into_iter().enumerate() {
                let (p, n) = (profile[i + end], out(facing));
                let far = along + end as f32 * profile[i].distance(profile[i + 1]);
                mesh.corner(
                    vec3(p.x * cos, p.y, p.x * sin),
                    vec3(n.x * cos, n.y, n.x * sin),
                    vec2(s as f32 / sides as f32, far),
                );
            }
        }
        for s in 0..sides {
            let a = first + s * 2;
            mesh.order.extend([a, a + 1, a + 3, a, a + 3, a + 2]);
        }
        along += profile[i].distance(profile[i + 1]);
    }
    mesh
}

/// One metre high, one across, closed; `top` its upper radius (0.5 a cylinder, 0 a cone).
pub fn tube(top: f32, sides: u32) -> Mesh {
    let mut profile = vec![vec2(0.0, -0.5), vec2(0.5, -0.5), vec2(top, 0.5)];
    if top > 0.0 {
        profile.push(vec2(0.0, 0.5));
    }
    lathe(&profile, sides)
}

pub fn ball(rings: u32) -> Mesh {
    let profile: Vec<Vec2> = (0..=rings)
        .map(|i| {
            let (sin, cos) = (i as f32 / rings as f32 * PI).sin_cos();
            vec2(sin * 0.5, -cos * 0.5)
        })
        .collect();
    lathe(&profile, rings * 2)
}

/// A boulder: a ball pushed in and out, the same for the same `seed`, with flat breaks.
pub fn boulder(seed: f32, rings: u32) -> Mesh {
    let mut mesh = ball(rings);
    // Planes that cut pieces off, as rock breaks.
    let cuts: Vec<(Vec3, f32)> = (0..9)
        .map(|i| {
            let at = |k: f32| noise(vec3(seed * 7.3 + i as f32, k, seed)) * 2.0 - 1.0;
            (
                vec3(at(1.7), at(5.1), at(9.2)).normalize_or(Vec3::Y),
                0.3 + 0.12 * noise(vec3(i as f32, seed, 3.0)),
            )
        })
        .collect();
    for corner in &mut mesh.corners {
        let way = corner.at.normalize_or_zero();
        let bumps = fbm(way * 2.2 + Vec3::splat(seed * 3.1)) - 0.45;
        let mut at = way * (0.46 + bumps * 0.35);
        for (normal, far) in &cuts {
            let over = at.dot(*normal) - far;
            if over > 0.0 {
                at -= *normal * over * 0.92;
            }
        }
        corner.at = at;
    }
    weld(&mut mesh);
    mesh.smooth();
    mesh
}

/// Corners in one place become one, so `smooth` closes the seam.
pub fn weld(mesh: &mut Mesh) {
    let mut seen = std::collections::HashMap::new();
    let mut kept: Vec<Corner> = Vec::new();
    let places: Vec<u32> = mesh
        .corners
        .iter()
        .map(|corner| {
            let key = (corner.at * 2e4).round().as_ivec3();
            *seen.entry(key).or_insert_with(|| {
                kept.push(*corner);
                kept.len() as u32 - 1
            })
        })
        .collect();
    for at in &mut mesh.order {
        *at = places[*at as usize];
    }
    mesh.order = mesh
        .order
        .as_chunks::<3>()
        .0
        .iter()
        .filter(|f| f[0] != f[1] && f[1] != f[2] && f[0] != f[2])
        .flatten()
        .copied()
        .collect();
    mesh.corners = kept;
}

/// A number from 0 to 1 that belongs to `n`: the same on every run.
pub fn hash(n: f32) -> f32 {
    ((n * 127.1 + 3.7).sin() * 43758.547).rem_euclid(1.0)
}

/// Smooth noise in space, 0..1.
pub fn noise(p: Vec3) -> f32 {
    let cell = p.floor();
    let f = p - cell;
    let f = f * f * (Vec3::splat(3.0) - 2.0 * f);
    let at = |x: f32, y: f32, z: f32| hash((cell + vec3(x, y, z)).dot(vec3(1.0, 57.0, 113.0)));
    let mix = |a: f32, b: f32, t: f32| a + (b - a) * t;
    let level = |z: f32| {
        mix(
            mix(at(0.0, 0.0, z), at(1.0, 0.0, z), f.x),
            mix(at(0.0, 1.0, z), at(1.0, 1.0, z), f.x),
            f.y,
        )
    };
    mix(level(0.0), level(1.0), f.z)
}

/// Noise on noise, finer each time, about 0..1.
pub fn fbm(p: Vec3) -> f32 {
    0.5 * noise(p) + 0.27 * noise(p * 2.1) + 0.14 * noise(p * 4.3) + 0.07 * noise(p * 8.7)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every face looks away from the middle, and the light sees the same side.
    fn faces_out(mesh: &Mesh) {
        for f in mesh.order.as_chunks::<3>().0 {
            let [a, b, c] = [0, 1, 2].map(|i| mesh.corners[f[i] as usize]);
            let across = (b.at - a.at).cross(c.at - a.at);
            if across.length() < 1e-7 {
                continue;
            }
            let middle = (a.at + b.at + c.at) / 3.0;
            assert!(across.dot(middle) > 0.0, "inside out at {middle}");
            assert!(
                across.dot(a.normal + b.normal + c.normal) > 0.0,
                "dark at {middle}"
            );
        }
    }

    #[test]
    fn shapes_face_outwards() {
        faces_out(&block(0.0));
        faces_out(&block(0.05));
        faces_out(&ball(8));
        faces_out(&tube(0.5, 12));
        faces_out(&tube(0.0, 6));
        faces_out(&boulder(4.0, 10));
    }

    #[test]
    fn a_boulder_is_the_same_every_time() {
        let (a, b) = (boulder(2.0, 8), boulder(2.0, 8));
        assert_eq!(a.order, b.order);
        assert!(a.corners.iter().zip(&b.corners).all(|(a, b)| a.at == b.at));
    }
}
