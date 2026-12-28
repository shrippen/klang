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
use crate::props::{Group, Id, Layer, Props};
use crate::tree::Tree;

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
    number: usize,
    by: Affine3A,
    back: Affine3A,
    hull: Hull,
}

/// The mesh of a group and its things, in the order `Props` keeps them.
struct Shapes {
    part: u32,
    sides: Sides,
    /// As the mesh orders them, for `beside`; the tree has its own order.
    faces: Vec<[Vec3A; 3]>,
    tree: Tree,
    hull: Hull,
    /// None: flattened to nothing.
    stands: Vec<Option<Stand>>,
}

pub struct Picker {
    groups: Vec<Shapes>,
    /// The stamp of `Props` up to which all is read.
    seen: u64,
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
    fn new(number: usize, by: Affine3A, mesh: &Hull) -> Option<Self> {
        if !by.matrix3.determinant().is_normal() {
            return None;
        }
        Some(Self {
            number,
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
        let met = |face: &[Vec3A; 3]| met(face, from, way, shapes.sides);
        shapes.tree.nearest(from, way, limit, met)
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

/// How far along the ray a triangle is met on a side that counts, its edges a hair wider.
fn met(face: &[Vec3A; 3], from: Vec3A, way: Vec3A, sides: Sides) -> Option<f32> {
    let [a, b, c] = *face;
    let (one, two) = (b - a, c - a);
    let across = way.cross(two);
    let det = one.dot(across);
    let shown = sides == Sides::Both || det > 0.0;
    if !shown || det.abs() < f32::MIN_POSITIVE {
        return None;
    }
    let start = from - a;
    let u = start.dot(across) / det;
    let turned = start.cross(one);
    let v = way.dot(turned) / det;
    if u < -EDGE || v < -EDGE || u + v > 1.0 + EDGE {
        return None;
    }
    let distance = two.dot(turned) / det;
    (distance >= 0.0).then_some(distance)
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
    /// Without mesh and things yet: `follow` reads them.
    fn new(group: &Group) -> Self {
        Self {
            part: group.part(),
            sides: match group.layer() {
                Layer::Sheet => Sides::Both,
                Layer::Solid | Layer::Bare | Layer::Unmirrored => Sides::Front,
            },
            faces: Vec::new(),
            tree: Tree::new(Vec::new(), EDGE),
            hull: Hull::around(group.mesh()),
            stands: Vec::new(),
        }
    }

    fn follow(&mut self, group: &Group, seen: u64) {
        // Another mesh changes every thing's box.
        let mut since = seen;
        if group.shaped() > seen {
            since = 0;
            let mesh = group.mesh();
            let at = |i: u32| Vec3A::from(mesh.corners[i as usize].at);
            let faces = mesh.order.as_chunks::<3>().0;
            self.faces = faces.iter().map(|f| f.map(at)).collect();
            self.tree = Tree::new(self.faces.clone(), EDGE);
            self.hull = Hull::around(mesh);
        }

        self.stands.resize_with(group.things().len(), || None);
        for place in group.since(since).flatten() {
            let by = group.things()[place].place();
            self.stands[place] = Stand::new(group.number(place), by, &self.hull);
        }
    }
}

/// Where the picker keeps a thing: its group and its place there.
#[derive(Clone, Copy)]
struct Spot {
    group: usize,
    place: usize,
}

impl Picker {
    pub fn new(props: &Props) -> Self {
        let mut picker = Self {
            groups: Vec::new(),
            seen: 0,
        };
        picker.follow(props);
        picker
    }

    /// Reads what has changed in `props` (the ones the picker was built of) since the last
    /// time.
    pub fn follow(&mut self, props: &Props) {
        if props.stamp() == self.seen {
            return;
        }
        for (i, group) in props.groups().iter().enumerate() {
            if i == self.groups.len() {
                self.groups.push(Shapes::new(group));
            }
            if group.touched() > self.seen {
                self.groups[i].follow(group, self.seen);
            }
        }
        self.seen = props.stamp();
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
    fn stands(&self, wanted: impl Fn(u32) -> bool) -> impl Iterator<Item = (Spot, &Stand)> {
        let groups = self.groups.iter().enumerate();
        groups
            .filter(move |(_, shapes)| wanted(shapes.part))
            .flat_map(|(group, shapes)| {
                let stands = shapes.stands.iter().enumerate();
                stands.filter_map(move |(place, s)| Some((Spot { group, place }, s.as_ref()?)))
            })
    }

    /// The first thing the ray meets before `limit`, and what it is.
    fn first(&self, ray: &Ray, limit: f32, role: &impl Fn(u32) -> Role) -> Option<(Hit, Role)> {
        let from = Vec3A::from(ray.from);
        let per = Vec3A::from(ray.way).recip();
        let mut boxed: Vec<(f32, Spot)> = self
            .stands(|part| role(part) != Role::Pass)
            .filter_map(|(spot, stand)| Some((stand.hull.entry(from, per)?, spot)))
            .filter(|(entry, _)| *entry < limit)
            .collect();
        boxed.sort_by(|a, b| a.0.total_cmp(&b.0));

        // Box by box from the front, until the next begins behind what is hit.
        let mut limit = limit;
        let mut best = None;
        for (entry, spot) in boxed {
            if entry >= limit {
                break;
            }
            let shapes = &self.groups[spot.group];
            let Some(stand) = shapes.stands[spot.place].as_ref() else {
                continue;
            };
            if let Some((distance, face)) = stand.meet(shapes, ray, limit) {
                limit = distance;
                let id = Id::new(spot.group, stand.number);
                let hit = stand.hit(id, ray, ray.at(distance), face);
                best = Some((hit, role(shapes.part)));
            }
        }
        best
    }

    /// The grabbable thing at the smallest angle within `slack` that can be seen there.
    fn near(&self, ray: &Ray, slack: f32, role: &impl Fn(u32) -> Role) -> Option<Hit> {
        let mut cone: Vec<(f32, Spot)> = self
            .stands(|part| role(part) == Role::Grab)
            .map(|(spot, stand)| (stand.hull.least_angle(ray), spot))
            .filter(|(least, _)| *least <= slack)
            .collect();
        cone.sort_by(|a, b| a.0.total_cmp(&b.0));

        let mut limit = slack;
        let mut best = None;
        for (least, spot) in cone {
            if least > limit {
                break;
            }
            let shapes = &self.groups[spot.group];
            let Some(stand) = shapes.stands[spot.place].as_ref() else {
                continue;
            };
            let Some(beside) = stand.beside(shapes, ray).filter(|s| s.angle <= limit) else {
                continue;
            };
            let id = Id::new(spot.group, stand.number);
            let hit = stand.hit(id, ray, beside.at.into(), beside.face);
            if self.covered(ray.from, &hit, role) {
                continue;
            }
            limit = beside.angle;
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
