//! Which thing lies under a ray, and where: for a mouse, a finger or a headset's controller.
//! CPU only, on its own copy of the meshes. It knows rays, no pointers and no gestures.
//!
//! Shifts only a scene's shader makes (`bend`) are unknown here: a picked thing stands where
//! its `Thing` puts it.
//!
//! As the GPU draws them, solid things are hit from their front only (a room's wall seen from
//! outside is not there), sheets from both sides. One difference: a mirrored thing (negative
//! scale) is hit on its outer side, though the shader draws it inside out.

use glam::{Affine3A, Vec3, Vec3A};

use crate::mesh::Mesh;
use crate::props::{Layer, Props};

/// How far off a triangle's edge still counts, as a share of it: no ray slips between two.
const EDGE: f32 = 1e-5;
/// Metres another thing has to be nearer to cover a point: what only touches does not.
const TOUCH: f32 = 1e-3;

/// A half line from a place, `way` of length 1.
#[derive(Clone, Copy, Debug)]
pub struct Ray {
    from: Vec3,
    way: Vec3,
}

/// What a part (`Group::part`) is to a ray.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    /// Can be picked.
    Grab,
    /// Cannot, but hides what lies behind: walls, floor, table.
    Cover,
    /// Not there: a hidden part.
    Pass,
}

/// One thing: its group as in `Props::groups`, its number as in `Group::things`. A number
/// stays until the thing is removed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Id {
    group: usize,
    thing: usize,
}

#[derive(Clone, Copy, Debug)]
pub struct Hit {
    id: Id,
    at: Vec3,
    distance: f32,
    normal: Vec3,
}

/// Which sides of a triangle a ray can hit.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Sides {
    Front,
    Both,
}

/// An upright box: its middle and half its size.
#[derive(Clone, Copy)]
struct Hull {
    middle: Vec3A,
    half: Vec3A,
}

/// One thing where it stands.
struct Stand {
    by: Affine3A,
    back: Affine3A,
    hull: Hull,
}

/// The mesh of a group and its things. None: removed, the number is free.
struct Shapes {
    part: u32,
    sides: Sides,
    faces: Vec<[Vec3A; 3]>,
    hull: Hull,
    things: Vec<Option<Stand>>,
    free: Vec<usize>,
}

pub struct Picker {
    groups: Vec<Shapes>,
}

/// A point of a thing beside the ray: the angle between them seen from the ray's start.
struct Beside {
    angle: f32,
    at: Vec3A,
    face: [Vec3A; 3],
}

impl Ray {
    /// `way` of any length above 0: a controller's pose gives both.
    pub fn new(from: Vec3, way: Vec3) -> Self {
        Self {
            from,
            way: way.normalize(),
        }
    }

    pub fn from(&self) -> Vec3 {
        self.from
    }

    pub fn way(&self) -> Vec3 {
        self.way
    }

    /// The point `distance` metres along.
    pub fn at(&self, distance: f32) -> Vec3 {
        self.from + self.way * distance
    }

    /// Where it meets the plane through `through`, for dragging a thing over a table. None
    /// when it runs along the plane or away from it.
    pub fn on_plane(&self, through: Vec3, normal: Vec3) -> Option<Vec3> {
        let closing = self.way.dot(normal);
        if closing.abs() < 1e-6 {
            return None;
        }
        let distance = (through - self.from).dot(normal) / closing;
        (distance >= 0.0).then(|| self.at(distance))
    }
}

impl Id {
    pub fn new(group: usize, thing: usize) -> Self {
        Self { group, thing }
    }

    pub fn group(&self) -> usize {
        self.group
    }

    pub fn thing(&self) -> usize {
        self.thing
    }
}

impl Hit {
    pub fn id(&self) -> Id {
        self.id
    }

    pub fn at(&self) -> Vec3 {
        self.at
    }

    /// Metres from the ray's start to `at`.
    pub fn distance(&self) -> f32 {
        self.distance
    }

    /// Of the face there, towards the ray's start.
    pub fn normal(&self) -> Vec3 {
        self.normal
    }
}

impl Hull {
    fn around(mesh: &Mesh) -> Self {
        let mut low = Vec3A::splat(f32::MAX);
        let mut high = Vec3A::splat(f32::MIN);
        for corner in &mesh.corners {
            low = low.min(corner.at.into());
            high = high.max(corner.at.into());
        }
        Self {
            middle: (low + high) * 0.5,
            half: (high - low) * 0.5,
        }
    }

    /// The upright box around this one moved by `by`.
    fn moved(&self, by: &Affine3A) -> Self {
        let m = by.matrix3;
        Self {
            middle: by.transform_point3a(self.middle),
            half: m.x_axis.abs() * self.half.x
                + m.y_axis.abs() * self.half.y
                + m.z_axis.abs() * self.half.z,
        }
    }

    /// How far along the ray it is entered; `per` is 1 by the ray's way.
    fn entry(&self, from: Vec3A, per: Vec3A) -> Option<f32> {
        // A hair larger: a flat mesh has a flat box.
        let half = self.half + Vec3A::splat(EDGE);
        let low = (self.middle - half - from) * per;
        let high = (self.middle + half - from) * per;
        let enter = low.min(high).max_element().max(0.0);
        let leave = low.max(high).min_element();
        (enter <= leave).then_some(enter)
    }

    /// No point of it lies at a smaller angle to the ray than this.
    fn least_angle(&self, ray: &Ray) -> f32 {
        let to = self.middle - Vec3A::from(ray.from);
        let (far, wide) = (to.length(), self.half.length());
        if far <= wide {
            return 0.0;
        }
        let off = to.angle_between(ray.way.into());
        (off - (wide / far).asin()).max(0.0)
    }
}

impl Stand {
    /// None for a thing flattened to nothing: it cannot be seen either.
    fn new(by: Affine3A, mesh: &Hull) -> Option<Self> {
        if !by.matrix3.determinant().is_normal() {
            return None;
        }
        Some(Self {
            by,
            back: by.inverse(),
            hull: mesh.moved(&by),
        })
    }

    /// The nearest triangle the ray meets before `limit`: how far, and which.
    fn meet(&self, shapes: &Shapes, ray: &Ray, limit: f32) -> Option<(f32, [Vec3A; 3])> {
        // In the mesh's own space; the distance along the ray stays what it is.
        let from = self.back.transform_point3a(ray.from.into());
        let way = self.back.transform_vector3a(ray.way.into());
        let mut best = None;
        let mut limit = limit;
        for face in &shapes.faces {
            let [a, b, c] = *face;
            let (one, two) = (b - a, c - a);
            let across = way.cross(two);
            let det = one.dot(across);
            let shown = shapes.sides == Sides::Both || det > 0.0;
            if !shown || det.abs() < f32::MIN_POSITIVE {
                continue;
            }
            let start = from - a;
            let u = start.dot(across) / det;
            let turned = start.cross(one);
            let v = way.dot(turned) / det;
            if u < -EDGE || v < -EDGE || u + v > 1.0 + EDGE {
                continue;
            }
            let distance = two.dot(turned) / det;
            if distance >= 0.0 && distance < limit {
                limit = distance;
                best = Some((distance, *face));
            }
        }
        best
    }

    /// The point on the thing's edges at the smallest angle to the ray.
    fn beside(&self, shapes: &Shapes, ray: &Ray) -> Option<Beside> {
        let from = Vec3A::from(ray.from);
        let way = Vec3A::from(ray.way);
        let eye = self.back.transform_point3a(from);
        let mut best: Option<Beside> = None;
        for face in &shapes.faces {
            let [a, b, c] = *face;
            let side = (b - a).cross(c - a).dot(eye - a);
            if shapes.sides == Sides::Front && side <= 0.0 {
                continue;
            }
            let world = face.map(|p| self.by.transform_point3a(p));
            for i in 0..3 {
                let at = closest(world[i] - from, world[(i + 1) % 3] - from, way) + from;
                let angle = (at - from).angle_between(way);
                if best.as_ref().is_none_or(|b| angle < b.angle) {
                    best = Some(Beside {
                        angle,
                        at,
                        face: *face,
                    });
                }
            }
        }
        best
    }

    fn hit(&self, id: Id, ray: &Ray, at: Vec3, face: [Vec3A; 3]) -> Hit {
        let [a, b, c] = face;
        let turn = self.back.matrix3.transpose();
        let normal = Vec3::from((turn * (b - a).cross(c - a)).normalize_or_zero());
        Hit {
            id,
            at,
            distance: at.distance(ray.from),
            normal: if normal.dot(ray.way) > 0.0 {
                -normal
            } else {
                normal
            },
        }
    }
}

/// The point of the line piece a-b (seen from the ray's start) at the smallest angle to
/// `way`: where the tangent of the angle has its only low, or one of the ends.
fn closest(a: Vec3A, b: Vec3A, way: Vec3A) -> Vec3A {
    let edge = b - a;
    // Along the ray and off it, at `a` and per step towards `b`.
    let (near, step) = (a.dot(way), edge.dot(way));
    let (off, drift) = (a - way * near, edge - way * step);
    let low = (step * off.length_squared() - near * off.dot(drift))
        / (near * drift.length_squared() - step * off.dot(drift));
    let low = a + edge
        * if low.is_finite() {
            low.clamp(0.0, 1.0)
        } else {
            0.0
        };
    let angle = |p: &Vec3A| p.angle_between(way);
    [a, b, low]
        .into_iter()
        .min_by(|p, q| angle(p).total_cmp(&angle(q)))
        .unwrap_or(a)
}

impl Shapes {
    fn stand(&self, thing: usize) -> Option<&Stand> {
        self.things.get(thing)?.as_ref()
    }
}

impl Picker {
    pub fn new(props: &Props) -> Self {
        let groups = props.groups.iter().map(|group| {
            let mesh = &group.mesh;
            let at = |i: u32| Vec3A::from(mesh.corners[i as usize].at);
            let hull = Hull::around(mesh);
            Shapes {
                part: group.part,
                sides: match group.layer {
                    Layer::Sheet => Sides::Both,
                    Layer::Solid | Layer::Bare => Sides::Front,
                },
                faces: mesh
                    .order
                    .as_chunks::<3>()
                    .0
                    .iter()
                    .map(|f| f.map(at))
                    .collect(),
                hull,
                things: group
                    .things
                    .iter()
                    .map(|thing| Stand::new(thing.place(), &hull))
                    .collect(),
                free: Vec::new(),
            }
        });
        Self {
            groups: groups.collect(),
        }
    }

    /// Stands a thing elsewhere. A removed one stays removed.
    pub fn place(&mut self, id: Id, by: Affine3A) {
        let Some(shapes) = self.groups.get_mut(id.group) else {
            return;
        };
        if shapes.free.contains(&id.thing) {
            return;
        }
        if let Some(thing) = shapes.things.get_mut(id.thing) {
            *thing = Stand::new(by, &shapes.hull);
        }
    }

    /// One more thing of a group that is there already; it takes a free number if any.
    ///
    /// Panics when there is no such group.
    pub fn add(&mut self, group: usize, by: Affine3A) -> Id {
        let shapes = &mut self.groups[group];
        let stand = Stand::new(by, &shapes.hull);
        let thing = shapes.free.pop().unwrap_or(shapes.things.len());
        if thing == shapes.things.len() {
            shapes.things.push(stand);
        } else {
            shapes.things[thing] = stand;
        }
        Id::new(group, thing)
    }

    pub fn remove(&mut self, id: Id) {
        let Some(shapes) = self.groups.get_mut(id.group) else {
            return;
        };
        if id.thing >= shapes.things.len() || shapes.free.contains(&id.thing) {
            return;
        }
        shapes.things[id.thing] = None;
        shapes.free.push(id.thing);
    }

    /// The thing under the ray. With `slack` (radians, 0 for none) a ray that misses still
    /// takes the thing nearest to it by angle, if that is not covered: for fingers and
    /// shaking hands.
    pub fn pick(&self, ray: Ray, slack: f32, role: impl Fn(u32) -> Role) -> Option<Hit> {
        let direct = self.first(&ray, f32::INFINITY, &role);
        if let Some((hit, Role::Grab)) = direct {
            return Some(hit);
        }
        if slack <= 0.0 {
            return None;
        }
        self.near(&ray, slack, &role)
    }

    /// Every standing thing of the parts that `wanted` accepts.
    fn stands(&self, wanted: impl Fn(u32) -> bool) -> impl Iterator<Item = (Id, &Stand)> {
        let groups = self.groups.iter().enumerate();
        groups
            .filter(move |(_, shapes)| wanted(shapes.part))
            .flat_map(|(group, shapes)| {
                let things = shapes.things.iter().enumerate();
                things.filter_map(move |(thing, s)| Some((Id::new(group, thing), s.as_ref()?)))
            })
    }

    /// The first thing the ray meets before `limit`, and what it is.
    fn first(&self, ray: &Ray, limit: f32, role: &impl Fn(u32) -> Role) -> Option<(Hit, Role)> {
        let from = Vec3A::from(ray.from);
        let per = Vec3A::from(ray.way).recip();
        let mut boxed: Vec<(f32, Id)> = self
            .stands(|part| role(part) != Role::Pass)
            .filter_map(|(id, stand)| Some((stand.hull.entry(from, per)?, id)))
            .filter(|(entry, _)| *entry < limit)
            .collect();
        boxed.sort_by(|a, b| a.0.total_cmp(&b.0));

        // Box by box from the front, until the next begins behind what is hit.
        let mut limit = limit;
        let mut best = None;
        for (entry, id) in boxed {
            if entry >= limit {
                break;
            }
            let shapes = &self.groups[id.group];
            let Some(stand) = shapes.stand(id.thing) else {
                continue;
            };
            if let Some((distance, face)) = stand.meet(shapes, ray, limit) {
                limit = distance;
                let hit = stand.hit(id, ray, ray.at(distance), face);
                best = Some((hit, role(shapes.part)));
            }
        }
        best
    }

    /// The grabbable thing at the smallest angle within `slack` that can be seen there.
    fn near(&self, ray: &Ray, slack: f32, role: &impl Fn(u32) -> Role) -> Option<Hit> {
        let mut cone: Vec<(f32, Id)> = self
            .stands(|part| role(part) == Role::Grab)
            .map(|(id, stand)| (stand.hull.least_angle(ray), id))
            .filter(|(least, _)| *least <= slack)
            .collect();
        cone.sort_by(|a, b| a.0.total_cmp(&b.0));

        let mut limit = slack;
        let mut best = None;
        for (least, id) in cone {
            if least > limit {
                break;
            }
            let shapes = &self.groups[id.group];
            let Some(stand) = shapes.stand(id.thing) else {
                continue;
            };
            let Some(spot) = stand.beside(shapes, ray).filter(|s| s.angle <= limit) else {
                continue;
            };
            let hit = stand.hit(id, ray, spot.at.into(), spot.face);
            if self.covered(ray.from, &hit, role) {
                continue;
            }
            limit = spot.angle;
            best = Some(hit);
        }
        best
    }

    /// Whether another thing stands between `from` and the hit.
    fn covered(&self, from: Vec3, hit: &Hit, role: &impl Fn(u32) -> Role) -> bool {
        let sight = Ray::new(from, hit.at - from);
        self.first(&sight, hit.distance - TOUCH, role)
            .is_some_and(|(other, _)| other.id != hit.id)
    }
}

#[cfg(test)]
mod tests;
