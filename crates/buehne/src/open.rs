//! How open things lie that keep their places (`Corner::open`): a crease, a cup's foot and what
//! stands under a table get less of the light from all around. Worked out once, on the CPU,
//! so it costs a frame nothing and holds where the picture's own dark corners
//! (`after.wgsl`) are too coarse.
//!
//! ```text
//!     \  |  /    40 rays from each corner, thickest along its normal;
//!    __\_|_/__   what they meet nearby closes it, the nearer the more
//! ```

use std::cmp::Ordering;
use std::sync::{Mutex, PoisonError};

use glam::{Vec3, Vec3A, vec3};

use crate::mesh::{Corner, Mesh};

/// Metres within which a thing closes another.
const REACH: f32 = 0.4;
const RAYS: usize = 40;
/// Darker than the bare share of open sky: the eye looks for where a thing touches.
const DEEPER: f32 = 1.6;
/// Metres a ray starts off its surface.
const LIFT: f32 = 0.0012;
/// Triangles in a box that is not cut any further.
const FEW: usize = 6;

struct Triangle {
    at: Vec3A,
    one: Vec3A,
    two: Vec3A,
}

/// A box of the tree: its triangles, or else the two boxes it holds.
struct Knot {
    low: Vec3A,
    high: Vec3A,
    from: usize,
    /// 0: the boxes at `from` and `from + 1`.
    count: usize,
}

/// Triangles in boxes in boxes.
struct Tree {
    triangles: Vec<Triangle>,
    knots: Vec<Knot>,
}

impl Triangle {
    fn bounds(&self) -> [Vec3A; 2] {
        let (b, c) = (self.at + self.one, self.at + self.two);
        [self.at.min(b).min(c), self.at.max(b).max(c)]
    }

    fn middle(&self) -> Vec3A {
        self.at + (self.one + self.two) / 3.0
    }

    /// How far along the ray it is met, from either side.
    fn met(&self, from: Vec3A, way: Vec3A) -> Option<f32> {
        let across = way.cross(self.two);
        let det = self.one.dot(across);
        if det.abs() < f32::MIN_POSITIVE {
            return None;
        }
        let start = from - self.at;
        let u = start.dot(across) / det;
        let turned = start.cross(self.one);
        let v = way.dot(turned) / det;
        let far = self.two.dot(turned) / det;
        (u >= 0.0 && v >= 0.0 && u + v <= 1.0 && far > 0.0).then_some(far)
    }
}

impl Tree {
    fn new(meshes: &[Mesh]) -> Self {
        let mut triangles = Vec::new();
        for mesh in meshes {
            for face in mesh.order.as_chunks::<3>().0 {
                let [a, b, c] = face.map(|i| Vec3A::from(mesh.corners[i as usize].at));
                triangles.push(Triangle {
                    at: a,
                    one: b - a,
                    two: c - a,
                });
            }
        }
        let mut tree = Self {
            triangles,
            knots: vec![Knot {
                low: Vec3A::ZERO,
                high: Vec3A::ZERO,
                from: 0,
                count: 0,
            }],
        };
        tree.knots[0].count = tree.triangles.len();
        let mut next = 0;
        while next < tree.knots.len() {
            tree.cut(next);
            next += 1;
        }
        tree
    }

    /// Fits a box around its triangles and halves it, if they are many.
    fn cut(&mut self, knot: usize) {
        let (from, count) = (self.knots[knot].from, self.knots[knot].count);
        let own = &mut self.triangles[from..from + count];
        let (mut low, mut high) = (Vec3A::MAX, Vec3A::MIN);
        for triangle in own.iter() {
            let [l, h] = triangle.bounds();
            (low, high) = (low.min(l), high.max(h));
        }
        self.knots[knot].low = low;
        self.knots[knot].high = high;
        if count <= FEW {
            return;
        }

        let axis = (high - low).max_position();
        let half = count / 2;
        own.select_nth_unstable_by(half, |a, b| a.middle()[axis].total_cmp(&b.middle()[axis]));
        let first = self.knots.len();
        for (from, count) in [(from, half), (from + half, count - half)] {
            self.knots.push(Knot {
                low,
                high,
                from,
                count,
            });
        }
        self.knots[knot].from = first;
        self.knots[knot].count = 0;
    }

    /// Metres to the nearest thing along the ray, at most `REACH`.
    /// `left`: room to keep the boxes still to look at.
    fn free(&self, from: Vec3A, way: Vec3A, left: &mut Vec<(f32, usize)>) -> f32 {
        let per = way.recip();
        let mut nearest = REACH;
        // Where the ray enters a box, if it does.
        let entry = |i: usize| {
            let knot = &self.knots[i];
            let (a, b) = ((knot.low - from) * per, (knot.high - from) * per);
            let enter = a.min(b).max_element().max(0.0);
            (enter <= a.max(b).min_element()).then_some((enter, i))
        };
        left.extend(entry(0));
        while let Some((enter, i)) = left.pop() {
            if enter >= nearest {
                continue;
            }
            let knot = &self.knots[i];
            if knot.count == 0 {
                // The nearer one on top: what it holds may spare the other.
                let mut both = [entry(knot.from), entry(knot.from + 1)];
                both.sort_by(|a, b| b.partial_cmp(a).unwrap_or(Ordering::Equal));
                left.extend(both.into_iter().flatten());
                continue;
            }
            for triangle in &self.triangles[knot.from..knot.from + knot.count] {
                nearest = nearest.min(triangle.met(from, way).unwrap_or(REACH));
            }
        }
        nearest
    }

    fn open(&self, at: Vec3, normal: Vec3, rays: &[Vec3]) -> f32 {
        let normal = normal.normalize_or(Vec3::Y);
        let side = normal.any_orthonormal_vector();
        let up = normal.cross(side);
        let from = Vec3A::from(at + normal * LIFT);
        let mut left = Vec::with_capacity(64);
        let free = |ray: &Vec3| {
            let way = side * ray.x + up * ray.y + normal * ray.z;
            self.free(from, way.into(), &mut left)
        };
        let open = rays.iter().map(free).sum::<f32>() / (REACH * rays.len() as f32);
        open.powf(DEEPER)
    }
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
    let tree = Tree::new(others);
    let rays = rays();
    let corners = meshes.iter_mut().flat_map(|m| &mut m.corners);
    let mut corners: Vec<_> = corners.filter(|corner| seen(corner)).collect();
    let left = Mutex::new(corners.chunks_mut(SOME));
    let next = || left.lock().unwrap_or_else(PoisonError::into_inner).next();
    let work = || {
        while let Some(some) = next() {
            for corner in some {
                corner.open = tree.open(corner.at, corner.normal, &rays);
            }
        }
    };
    let hands = std::thread::available_parallelism().map_or(1, usize::from);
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
