//! How open things lie that keep their places (`Corner::open`): a crease, a cup's foot and what
//! stands under a table get less of the light from all around. Worked out once, on the CPU,
//! so it costs a frame nothing and holds where the picture's own dark corners
//! (`after.wgsl`) are too coarse.
//!
//! ```text
//!     \  |  /    40 rays from each corner, thickest along its normal;
//!    __\_|_/__   what they meet nearby closes it, the nearer the more
//! ```

use std::sync::{Mutex, PoisonError};

use glam::{Vec3, Vec3A, vec3};

use crate::mesh::{Corner, Mesh};
use crate::tree::Tree;

/// Metres within which a thing closes another.
const REACH: f32 = 0.4;
const RAYS: usize = 40;
/// Darker than the bare share of open sky: the eye looks for where a thing touches.
const DEEPER: f32 = 1.6;
/// Metres a ray starts off its surface.
const LIFT: f32 = 0.0012;

/// How far along the ray a triangle is met, from either side.
fn met(triangle: &[Vec3A; 3], from: Vec3A, way: Vec3A) -> Option<f32> {
    let [at, b, c] = *triangle;
    let (one, two) = (b - at, c - at);
    let across = way.cross(two);
    let det = one.dot(across);
    if det.abs() < f32::MIN_POSITIVE {
        return None;
    }
    let start = from - at;
    let u = start.dot(across) / det;
    let turned = start.cross(one);
    let v = way.dot(turned) / det;
    let far = two.dot(turned) / det;
    (u >= 0.0 && v >= 0.0 && u + v <= 1.0 && far > 0.0).then_some(far)
}

/// The tree of all triangles of `meshes`.
fn tree(meshes: &[Mesh]) -> Tree {
    let mut triangles = Vec::new();
    for mesh in meshes {
        let at = |i: u32| Vec3A::from(mesh.corners[i as usize].at);
        let faces = mesh.order.as_chunks::<3>().0;
        triangles.extend(faces.iter().map(|f| f.map(at)));
    }
    Tree::new(triangles, 0.0)
}

/// Metres to the nearest thing along the ray, at most `REACH`.
fn free(tree: &Tree, from: Vec3A, way: Vec3A) -> f32 {
    let nearest = tree.nearest(from, way, REACH, |triangle| met(triangle, from, way));
    nearest.map_or(REACH, |(far, _)| far)
}

/// How open a corner at `at` lies in `tree`: 1 to 0.
fn open(tree: &Tree, at: Vec3, normal: Vec3, rays: &[Vec3]) -> f32 {
    let normal = normal.normalize_or(Vec3::Y);
    let side = normal.any_orthonormal_vector();
    let up = normal.cross(side);
    let from = Vec3A::from(at + normal * LIFT);
    let free = |ray: &Vec3| {
        let way = side * ray.x + up * ray.y + normal * ray.z;
        free(tree, from, way.into())
    };
    let open = rays.iter().map(free).sum::<f32>() / (REACH * rays.len() as f32);
    open.powf(DEEPER)
}

/// Ways around +z, thickest there: each stands for as much light as the next.
fn rays() -> Vec<Vec3> {
    let ray = |i: usize| {
        let share = (i as f32 + 0.5) / RAYS as f32;
        let (sin, cos) = (i as f32 * 2.399_963).sin_cos();
        let out = share.sqrt();
        // A hair off the axes: no division by nothing.
        vec3(out * cos + 1e-5, out * sin + 1e-5, (1.0 - share).sqrt())
    };
    (0..RAYS).map(ray).collect()
}

/// Works out how open the corners of `meshes` lie among `others`, all in one space. What a
/// mesh closes of itself counts only if it is among those too: as large pieces, not cut
/// small, they are faster to look through. Corners nobody gets to see (`seen`) are left out.
pub fn settle(meshes: &mut [Mesh], others: &[Mesh], seen: impl Fn(&Corner) -> bool) {
    /// Corners a thread takes at a time.
    const SOME: usize = 256;
    if others.iter().all(|mesh| mesh.order.is_empty()) {
        return;
    }
    let tree = tree(others);
    let rays = rays();
    let corners = meshes.iter_mut().flat_map(|m| &mut m.corners);
    let mut corners: Vec<_> = corners.filter(|corner| seen(corner)).collect();
    let left = Mutex::new(corners.chunks_mut(SOME));
    let next = || left.lock().unwrap_or_else(PoisonError::into_inner).next();
    let work = || {
        while let Some(some) = next() {
            for corner in some {
                corner.open = open(&tree, corner.at, corner.normal, &rays);
            }
        }
    };
    // Half of them: it runs beside a window that is in use.
    let hands = std::thread::available_parallelism().map_or(1, |n| usize::from(n).div_ceil(2));
    std::thread::scope(|scope| {
        for _ in 0..hands {
            scope.spawn(work);
        }
    });
}

#[cfg(test)]
mod tests {
    use glam::Affine3A;

    use super::*;
    use crate::mesh::block;

    fn put(size: Vec3, at: Vec3) -> Mesh {
        let mut mesh = Mesh::default();
        let by = Affine3A::from_scale_rotation_translation(size, glam::Quat::IDENTITY, at);
        mesh.join(&block(0.0), by, Vec3::ONE);
        mesh
    }

    #[test]
    fn a_floor_is_dark_at_a_foot_and_open_away_from_it() {
        let floor = put(vec3(4.0, 0.1, 4.0), vec3(0.0, -0.05, 0.0)).refined(|_| 0.05);
        let mut meshes = [floor.clone()];
        settle(
            &mut meshes,
            &[floor, put(Vec3::splat(0.3), vec3(0.0, 0.15, 0.0))],
            |_| true,
        );
        let top = |far: f32| {
            let on = meshes[0].corners.iter().filter(|c| c.normal.y > 0.9);
            let off = |c: &&Corner| c.at.distance(vec3(far, 0.0, 0.0));
            on.min_by(|a, b| off(a).total_cmp(&off(b))).unwrap().open
        };
        let (foot, beside, away) = (top(0.16), top(0.3), top(1.0));
        assert!(foot < 0.75, "{foot} at the foot");
        assert!(foot < beside && beside < away, "{foot} {beside} {away}");
        assert!(away > 0.999, "{away} in the open");
    }

    #[test]
    fn a_thing_alone_is_open() {
        let mut meshes = [block(0.02)];
        settle(&mut meshes, &[block(0.02)], |_| true);
        assert!(meshes[0].corners.iter().all(|c| c.open > 0.999));
    }
}
