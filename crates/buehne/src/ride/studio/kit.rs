//! What the four styles share: the materials, a model as one mesh per material, and the
//! shapes they are built of.

use std::f32::consts::TAU;

use glam::{Affine3A, Vec2, Vec3, vec2, vec3};

use crate::mesh::{self, Mesh, hash};
use crate::ride::build::{at, turned};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Style {
    Fine = 0,
    Diorama = 1,
    Facet = 2,
    Paper = 3,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mat {
    Plaster,
    Timber,
    Roof,
    Stone,
    Bark,
    Leaf,
    Metal,
    Glass,
    Cloth,
    Skin,
    Hair,
    Trim,
}

const MATS: [Mat; 12] = [
    Mat::Plaster,
    Mat::Timber,
    Mat::Roof,
    Mat::Stone,
    Mat::Bark,
    Mat::Leaf,
    Mat::Metal,
    Mat::Glass,
    Mat::Cloth,
    Mat::Skin,
    Mat::Hair,
    Mat::Trim,
];

impl Style {
    /// Linear colours; each style its own palette over the same materials.
    pub fn colour(self, mat: Mat) -> Vec3 {
        let [fine, diorama, facet, paper] = match mat {
            Mat::Plaster => [[0.42, 0.37, 0.28], [0.62, 0.48, 0.28], [0.6, 0.5, 0.36], [0.62, 0.52, 0.36]],
            Mat::Timber => [[0.09, 0.05, 0.028], [0.2, 0.08, 0.035], [0.17, 0.08, 0.05], [0.2, 0.1, 0.07]],
            Mat::Roof => [[0.17, 0.055, 0.035], [0.45, 0.07, 0.035], [0.45, 0.09, 0.07], [0.36, 0.07, 0.07]],
            Mat::Stone => [[0.16, 0.15, 0.13], [0.26, 0.24, 0.22], [0.2, 0.22, 0.27], [0.24, 0.24, 0.3]],
            Mat::Bark => [[0.075, 0.055, 0.04], [0.17, 0.085, 0.04], [0.16, 0.08, 0.055], [0.14, 0.07, 0.06]],
            Mat::Leaf => [[0.055, 0.1, 0.028], [0.11, 0.25, 0.035], [0.07, 0.24, 0.12], [0.05, 0.17, 0.13]],
            Mat::Metal => [[0.045, 0.05, 0.048], [0.035, 0.09, 0.08], [0.05, 0.06, 0.1], [0.03, 0.04, 0.08]],
            Mat::Glass => [[1.0, 0.55, 0.18], [1.0, 0.6, 0.15], [1.0, 0.5, 0.2], [1.0, 0.62, 0.2]],
            Mat::Cloth => [[0.04, 0.06, 0.1], [0.03, 0.13, 0.32], [0.05, 0.12, 0.3], [0.05, 0.08, 0.22]],
            Mat::Skin => [[0.5, 0.28, 0.19], [0.75, 0.4, 0.25], [0.65, 0.35, 0.22], [0.7, 0.42, 0.28]],
            Mat::Hair => [[0.06, 0.035, 0.02], [0.14, 0.05, 0.02], [0.1, 0.05, 0.03], [0.1, 0.04, 0.03]],
            Mat::Trim => [[0.5, 0.47, 0.4], [0.75, 0.7, 0.55], [0.7, 0.62, 0.45], [0.75, 0.68, 0.5]],
        };
        Vec3::from(match self {
            Style::Fine => fine,
            Style::Diorama => diorama,
            Style::Facet => facet,
            Style::Paper => paper,
        })
    }

    pub fn rough(self, mat: Mat) -> f32 {
        let fine = match mat {
            Mat::Glass => 0.1,
            Mat::Metal => 0.35,
            Mat::Roof => 0.6,
            Mat::Leaf => 0.65,
            _ => 0.82,
        };
        match self {
            Style::Fine => fine,
            Style::Diorama => 0.92,
            Style::Facet => 0.62,
            Style::Paper => 1.0,
        }
    }
}

/// A model: what is of one material in one mesh.
#[derive(Default)]
pub struct Model {
    parts: [Mesh; MATS.len()],
}

impl Model {
    pub fn add(&mut self, mat: Mat, mesh: &Mesh, by: Affine3A) -> &mut Self {
        self.tinted(mat, mesh, by, 1.0)
    }

    /// As `add`, `light` times as light.
    pub fn tinted(&mut self, mat: Mat, mesh: &Mesh, by: Affine3A, light: f32) -> &mut Self {
        self.parts[mat as usize].join(mesh, by, Vec3::splat(light));
        self
    }

    /// A box of `size` around `centre`, edges cut by `bevel` metres.
    pub fn block(&mut self, mat: Mat, centre: Vec3, size: Vec3, bevel: f32) -> &mut Self {
        let soft = mesh::soft_block(size, bevel, 1);
        self.add(mat, &soft, at(centre, Vec3::ONE))
    }

    pub fn ball(&mut self, mat: Mat, centre: Vec3, size: Vec3, rings: u32) -> &mut Self {
        self.add(mat, &mesh::ball(rings), at(centre, size))
    }

    pub fn rod(&mut self, mat: Mat, line: &[Vec3], radius: f32, sides: u32) -> &mut Self {
        self.add(mat, &mesh::rod(line, radius, sides), at(Vec3::ZERO, Vec3::ONE))
    }

    /// Turned around y from `(radius, height)` points, standing at `foot`.
    pub fn lathe(&mut self, mat: Mat, foot: Vec3, points: &[(f32, f32)], sides: u32) -> &mut Self {
        let points: Vec<Vec2> = points.iter().map(|p| vec2(p.0, p.1)).collect();
        self.add(mat, &mesh::lathe(&points, sides), at(foot, Vec3::ONE))
    }

    /// Turns the normals of `mat` by `share` away from the nearest of `middles`.
    pub fn domed(&mut self, mat: Mat, middles: &[Vec3], share: f32) {
        for corner in &mut self.parts[mat as usize].corners {
            let at_ = corner.at;
            let near = middles
                .iter()
                .min_by(|a, b| a.distance_squared(at_).total_cmp(&b.distance_squared(at_)));
            let Some(&middle) = near else {
                return;
            };
            let out = (at_ - middle).normalize_or(Vec3::Y);
            corner.normal = corner.normal.lerp(out, share).normalize_or(out);
        }
    }

    /// The materials that have something.
    pub fn pieces(self) -> impl Iterator<Item = (Mat, Mesh)> {
        MATS.into_iter()
            .zip(self.parts)
            .filter(|(_, mesh)| !mesh.order.is_empty())
    }

    /// Every face flat, each a little lighter or darker than its neighbour.
    pub fn faceted(mut self, much: f32) -> Self {
        for part in &mut self.parts {
            *part = flat(part, much);
        }
        self
    }
}

fn flat(smooth: &Mesh, much: f32) -> Mesh {
    let mut flat = Mesh::default();
    for (n, face) in smooth.order.as_chunks::<3>().0.iter().enumerate() {
        let corners = face.map(|i| smooth.corners[i as usize]);
        let across = (corners[1].at - corners[0].at).cross(corners[2].at - corners[0].at);
        let normal = across.normalize_or_zero();
        let light = 1.0 + (hash(n as f32 * 1.73) - 0.5) * much;
        for mut corner in corners {
            corner.normal = normal;
            corner.paint *= light;
            flat.order.push(flat.corners.len() as u32);
            flat.corners.push(corner);
        }
    }
    flat
}

/// A flat shape in x and y, `deep` thick around z = 0: a sheet of card. The outline runs
/// counter-clockwise and need not be convex.
pub fn cutout(outline: &[Vec2], deep: f32) -> Mesh {
    let mut mesh = Mesh::default();
    let half = deep / 2.0;
    for (z, normal) in [(half, Vec3::Z), (-half, Vec3::NEG_Z)] {
        let first = mesh.corners.len() as u32;
        for p in outline {
            mesh.corner(p.extend(z), normal, *p);
        }
        for [a, b, c] in ears(outline) {
            let face = if z > 0.0 { [a, b, c] } else { [a, c, b] };
            mesh.order.extend(face.map(|i| first + i));
        }
    }
    for (i, &a) in outline.iter().enumerate() {
        let b = outline[(i + 1) % outline.len()];
        mesh.face([a.extend(half), a.extend(-half), b.extend(-half), b.extend(half)]);
    }
    mesh
}

/// Cuts a simple polygon into triangles, one ear at a time.
fn ears(outline: &[Vec2]) -> Vec<[u32; 3]> {
    let mut left: Vec<u32> = (0..outline.len() as u32).collect();
    let mut cut = Vec::new();
    while left.len() > 3 {
        let count = left.len();
        let ear = (0..count).find(|&i| {
            let [a, b, c] = [(i + count - 1) % count, i, (i + 1) % count].map(|k| left[k]);
            is_ear(outline, &left, [a, b, c])
        });
        let i = ear.unwrap_or(0);
        cut.push([left[(i + count - 1) % count], left[i], left[(i + 1) % count]]);
        left.remove(i);
    }
    cut.push([left[0], left[1], left[2]]);
    cut
}

fn is_ear(outline: &[Vec2], left: &[u32], ear: [u32; 3]) -> bool {
    let [a, b, c] = ear.map(|i| outline[i as usize]);
    if (b - a).perp_dot(c - a) <= 0.0 {
        return false;
    }
    !left.iter().filter(|i| !ear.contains(i)).any(|&i| {
        let p = outline[i as usize];
        [(a, b), (b, c), (c, a)]
            .iter()
            .all(|&(from, to)| (to - from).perp_dot(p - from) >= 0.0)
    })
}

/// A wavy round outline: a crown, a bush, a rock of card.
pub fn blob(centre: Vec2, radii: Vec2, points: u32, ragged: f32, seed: f32) -> Vec<Vec2> {
    (0..points)
        .map(|i| {
            let turn = i as f32 / points as f32 * TAU;
            let out = 1.0 + (hash(seed + i as f32 * 2.9) - 0.5) * ragged;
            centre + vec2(turn.cos(), turn.sin()) * radii * out
        })
        .collect()
}

/// A gable roof over a house `wide` x `deep`, from `eaves` up to `ridge`: two slabs.
pub fn gable(model: &mut Model, wide: f32, deep: f32, [eaves, ridge]: [f32; 2], thick: f32) {
    let half = wide / 2.0;
    let rise = ridge - eaves;
    let long = half.hypot(rise) + 0.25;
    let pitch = rise.atan2(half);
    for side in [-1.0, 1.0] {
        let slab = mesh::soft_block(vec3(long, thick, deep), thick * 0.3, 1);
        let middle = vec3(side * half * 0.5, eaves + rise * 0.5, 0.0);
        let by = turned(middle, Vec3::ONE, vec3(0.0, 0.0, -side * pitch));
        model.add(Mat::Roof, &slab, by);
    }
}
