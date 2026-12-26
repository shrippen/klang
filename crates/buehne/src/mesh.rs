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
    /// How open it lies, 1 to 0: what of the lamps' light and of the light from all around
    /// gets there. Worked out once for things that keep their places (`open.rs`).
    pub open: f32,
}

#[derive(Clone, Debug, Default)]
pub struct Mesh {
    pub corners: Vec<Corner>,
    pub order: Vec<u32>,
}

impl Corner {
    /// The corner `share` of the way to `other` on the same piece.
    fn towards(&self, other: &Self, share: f32) -> Self {
        Self {
            at: self.at.lerp(other.at, share),
            normal: self.normal.lerp(other.normal, share).normalize_or_zero(),
            uv: self.uv.lerp(other.uv, share),
            paint: self.paint.lerp(other.paint, share),
            ..*self
        }
    }
}

/// Corners made where the edge between two others meets a plane.
type Edges = std::collections::HashMap<(u32, u32, i32), u32>;

const WHITE: Vec3 = Vec3::ONE;

impl Mesh {
    pub fn corner(&mut self, at: Vec3, normal: Vec3, uv: Vec2) -> u32 {
        self.corners.push(Corner {
            at,
            normal,
            uv,
            hub: Vec3::ZERO,
            paint: WHITE,
            open: 1.0,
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

    /// The same surface cut by planes `step` metres apart along each axis: long thin pieces
    /// fall into short ones and stay few.
    pub fn sliced(mut self, step: f32) -> Self {
        let mut met = Edges::new();
        for axis in 0..3 {
            met.clear();
            for face in std::mem::take(&mut self.order).as_chunks::<3>().0 {
                self.slice(*face, axis, step, &mut met);
            }
        }
        self
    }

    /// Adds a face again, in the pieces that lie between two planes each.
    fn slice(&mut self, face: [u32; 3], axis: usize, step: f32, met: &mut Edges) {
        /// Share of a step within which a corner lies on a plane.
        const ON: f32 = 1e-3;
        let along = face.map(|i| {
            let v = self.corners[i as usize].at[axis] / step;
            if (v - v.round()).abs() <= ON {
                v.round()
            } else {
                v
            }
        });
        let first = along.into_iter().fold(f32::MAX, f32::min).floor();
        let last = along.into_iter().fold(f32::MIN, f32::max).ceil();
        if last - first <= 1.0 {
            self.order.extend(face);
            return;
        }

        for low in first as i32..last as i32 {
            // Around the face: its corners in here, and where its edges come in and go out.
            let bounds = [low as f32, low as f32 + 1.0];
            let mut piece = Vec::with_capacity(5);
            for (a, b) in [(0, 1), (1, 2), (2, 0)] {
                let (from, to) = (along[a], along[b]);
                if (bounds[0]..=bounds[1]).contains(&from) {
                    piece.push(face[a]);
                }
                let [near, far] = if from < to { [0, 1] } else { [1, 0] };
                for plane in [bounds[near], bounds[far]] {
                    let share = (plane - from) / (to - from);
                    if share > 0.0 && share < 1.0 {
                        piece.push(self.crossing([face[a], face[b]], plane as i32, share, met));
                    }
                }
            }
            for i in 2..piece.len() {
                self.order.extend([piece[0], piece[i - 1], piece[i]]);
            }
        }
    }

    /// The corner where an edge meets a plane: the same one for both faces at the edge.
    fn crossing(&mut self, edge: [u32; 2], plane: i32, share: f32, met: &mut Edges) -> u32 {
        let [a, b] = edge;
        *met.entry((a.min(b), a.max(b), plane)).or_insert_with(|| {
            let [from, to] = edge.map(|i| self.corners[i as usize]);
            self.corners.push(from.towards(&to, share));
            self.corners.len() as u32 - 1
        })
    }

    /// The same surface with no edge longer than `most` metres around its middle: what differs from corner to
    /// corner (`Corner::open`) then follows the shapes nearby. Every edge is halved on its
    /// own, so pieces that shared one still do.
    pub fn refined(mut self, most: impl Fn(Vec3) -> f32) -> Self {
        let mut middles = std::collections::HashMap::new();
        let mut left: Vec<[u32; 3]> = self.order.as_chunks::<3>().0.to_vec();
        self.order.clear();
        while let Some([a, b, c]) = left.pop() {
            let long = |a: u32, b: u32| {
                let [a, b] = [a, b].map(|i| self.corners[i as usize].at);
                a.distance_squared(b)
            };
            // Turned so that the longest edge is a-b.
            let turns = [[a, b, c], [b, c, a], [c, a, b]];
            let [a, b, c] = turns
                .into_iter()
                .max_by(|x, y| long(x[0], x[1]).total_cmp(&long(y[0], y[1])))
                .unwrap_or([a, b, c]);
            let [from, to] = [a, b].map(|i| self.corners[i as usize].at);
            if from.distance(to) <= most((from + to) * 0.5) {
                self.order.extend([a, b, c]);
                continue;
            }
            let middle = *middles.entry((a.min(b), a.max(b))).or_insert_with(|| {
                let [a, b] = [a, b].map(|i| self.corners[i as usize]);
                self.corners.push(a.towards(&b, 0.5));
                self.corners.len() as u32 - 1
            });
            left.extend([[a, middle, c], [middle, b, c]]);
        }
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

/// A block `size` metres large whose edges and corners are round by `radius`, each in
/// `steps` pieces: a cushion, a board, a book.
pub fn soft_block(size: Vec3, radius: f32, steps: u32) -> Mesh {
    let half = size * 0.5;
    // Along one side: the round begins where the flat ends; steps of even angles.
    let stops = |half: f32| {
        let round = |i: u32| radius * (1.0 - (PI / 4.0 * (1.0 - i as f32 / steps as f32)).tan());
        let low = (0..=steps).map(|i| round(i) - half);
        let high = (0..=steps).rev().map(|i| half - round(i));
        low.chain(high).collect::<Vec<f32>>()
    };
    let mut mesh = Mesh::default();
    let axes = [
        (Vec3::X, Vec3::Y, Vec3::Z),
        (Vec3::Y, Vec3::Z, Vec3::X),
        (Vec3::Z, Vec3::X, Vec3::Y),
    ];
    for (n, u, v) in axes {
        let (across, up) = (stops(half.dot(u)), stops(half.dot(v)));
        for side in [1.0, -1.0] {
            let first = mesh.corners.len() as u32;
            for y in &up {
                for x in &across {
                    let on = n * side * half + u * side * *x + v * *y;
                    let inner = on.clamp(-half + radius, half - radius);
                    let normal = (on - inner).normalize_or(n * side);
                    mesh.corner(inner + normal * radius, normal, vec2(*x, *y));
                }
            }
            grid(&mut mesh, first, across.len() as u32, up.len() as u32);
        }
    }
    mesh
}

/// The faces between `wide` times `high` corners, row upon row from `first` on.
pub fn grid(mesh: &mut Mesh, first: u32, wide: u32, high: u32) {
    for y in 0..high - 1 {
        for x in 0..wide - 1 {
            let a = first + y * wide + x;
            let (b, c, d) = (a + 1, a + wide + 1, a + wide);
            mesh.order.extend([a, b, c, a, c, d]);
        }
    }
}

/// The normals at both ends of piece `i` of a profile that runs from bottom to top with its
/// outside to the right. Corners sharper than about 40 degrees stay sharp.
pub(crate) fn outside(profile: &[Vec2], i: usize) -> [Vec2; 2] {
    const SHARP: f32 = 0.76;
    let way = |i: usize| (profile[i + 1] - profile[i]).normalize_or_zero();
    let steps = profile.len() - 1;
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
    ends.map(|w| vec2(w.y, -w.x))
}

/// A profile of (radius, height) from bottom to top, turned around the y axis (`outside`).
pub fn lathe(profile: &[Vec2], sides: u32) -> Mesh {
    let mut mesh = Mesh::default();
    let steps = profile.len() - 1;
    let mut along = 0.0;
    for i in 0..steps {
        let ends = outside(profile, i);
        let first = mesh.corners.len() as u32;
        for s in 0..=sides {
            let (sin, cos) = (s as f32 / sides as f32 * TAU).sin_cos();
            for (end, n) in ends.into_iter().enumerate() {
                let p = profile[i + end];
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

/// A smooth line through all `points`, `steps` pieces from each to the next.
pub fn curve(points: &[Vec3], steps: u32) -> Vec<Vec3> {
    let last = points.len() - 1;
    let mut line = Vec::new();
    for i in 0..last {
        // The ends' missing neighbours: the ends themselves.
        let [a, b, c, d] = [i.saturating_sub(1), i, i + 1, (i + 2).min(last)].map(|i| points[i]);
        for step in 0..steps {
            let t = step as f32 / steps as f32;
            let bent = (a * 2.0 - b * 5.0 + c * 4.0 - d) * t + (b * 3.0 - a - c * 3.0 + d) * t * t;
            line.push(b + ((c - a) + bent) * t * 0.5);
        }
    }
    line.push(points[last]);
    line
}

/// A round rod along `line`, closed at its ends: a handle, a wire.
pub fn rod(line: &[Vec3], radius: f32, sides: u32) -> Mesh {
    let mut mesh = Mesh::default();
    let last = line.len() - 1;
    let way = |i: usize| (line[(i + 1).min(last)] - line[i.saturating_sub(1)]).normalize_or_zero();
    let mut side = way(0).any_orthonormal_vector();
    // The first and last ring twice: once drawn together to a point.
    let rings = std::iter::once((0, 0.0))
        .chain((0..=last).map(|i| (i, radius)))
        .chain([(last, 0.0)]);
    for (i, wide) in rings {
        // Carried along the line, so the rod does not twist.
        side = side.reject_from(way(i)).normalize_or(side);
        let up = way(i).cross(side);
        for s in 0..sides {
            let (sin, cos) = (s as f32 / sides as f32 * TAU).sin_cos();
            let at = line[i] + (side * cos + up * sin) * wide;
            mesh.corner(at, side, Vec2::ZERO);
        }
    }
    for ring in 0..last as u32 + 2 {
        for s in 0..sides {
            let next = (s + 1) % sides;
            let [a, b] = [ring * sides + s, ring * sides + next];
            mesh.order
                .extend([a, b, b + sides, a, b + sides, a + sides]);
        }
    }
    weld(&mut mesh);
    mesh.smooth();
    mesh
}

/// A ball of one metre.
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
        faces_out(&soft_block(vec3(1.0, 0.3, 0.6), 0.1, 3));
        faces_out(&ball(8));
        faces_out(&tube(0.5, 12));
        faces_out(&tube(0.0, 6));
        faces_out(&boulder(4.0, 10));
        faces_out(&rod(&[Vec3::NEG_X, Vec3::ZERO, Vec3::X], 0.1, 8));
    }

    #[test]
    fn a_mesh_cut_small_is_the_same_surface() {
        let area = |mesh: &Mesh| -> f32 {
            let faces = mesh.order.as_chunks::<3>().0;
            let at = |i: u32| mesh.corners[i as usize].at;
            let twice = faces
                .iter()
                .map(|f| (at(f[1]) - at(f[0])).cross(at(f[2]) - at(f[0])).length());
            twice.sum::<f32>() / 2.0
        };
        let fine = block(0.05).refined(|_| 0.1);
        assert!((area(&fine) - area(&block(0.05))).abs() < 1e-3);
        faces_out(&fine);
        for f in fine.order.as_chunks::<3>().0 {
            let [a, b] = [f[0], f[1]].map(|i| fine.corners[i as usize].at);
            assert!(a.distance(b) <= 0.1);
        }

        let slices = block(0.05).sliced(0.1);
        assert!((area(&slices) - area(&block(0.05))).abs() < 1e-3);
        faces_out(&slices);
        for f in slices.order.as_chunks::<3>().0 {
            let [a, b] = [f[0], f[1]].map(|i| slices.corners[i as usize].at);
            assert!((a - b).abs().max_element() <= 0.101);
        }
    }

    #[test]
    fn a_curve_goes_through_its_points() {
        let points = [Vec3::ZERO, Vec3::Y, vec3(1.0, 1.0, 0.0), Vec3::X];
        let line = curve(&points, 6);
        for point in points {
            assert!(line.iter().any(|at| at.distance(point) < 1e-5), "{point}");
        }
    }

    #[test]
    fn a_boulder_is_the_same_every_time() {
        let (a, b) = (boulder(2.0, 8), boulder(2.0, 8));
        assert_eq!(a.order, b.order);
        assert!(a.corners.iter().zip(&b.corners).all(|(a, b)| a.at == b.at));
    }
}
