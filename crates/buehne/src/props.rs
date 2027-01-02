//! The things of a scene: meshes and where they stand, each many times over. They live in the
//! scene and change there; whoever draws or picks them reads the changes afterwards.
//!
//! ```text
//!  Scene ── add, insert, set, remove, reshape ──► Props (every change gets the next stamp)
//!                                                    │ "what is newer than what I saw?"
//!                                       Stage(s) ◄───┴───► Picker
//! ```

use std::ops::Range;
use std::sync::Arc;

use bytemuck::{Pod, Zeroable};
use glam::{Affine3A, Mat4, Vec3, Vec4};

use crate::mesh::Mesh;
use crate::model::{Model, Pose};

/// One thing. The meaning of `kind`, `seed` and `home` is the scene's own (its shader).
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct Thing {
    /// Rows of the matrix that puts the mesh into the scene.
    rows: [Vec4; 3],
    /// Colour; w how rough, 0 a mirror, 1 chalk.
    tint: Vec4,
    /// Metal 0..1, glow, the scene's kind of surface, a seed for what differs from its like.
    stuff: Vec4,
    /// For the scene's shader: how it moves.
    home: Vec4,
}

impl Thing {
    pub fn new(by: Affine3A, tint: Vec3) -> Self {
        let m = by.matrix3.transpose();
        let at = by.translation;
        Self {
            rows: [
                m.x_axis.extend(at.x),
                m.y_axis.extend(at.y),
                m.z_axis.extend(at.z),
            ],
            tint: tint.extend(0.8),
            stuff: Vec4::ZERO,
            home: Vec4::ZERO,
        }
    }

    /// Where the mesh is put (the rows, back as a matrix).
    pub(crate) fn place(&self) -> Affine3A {
        let [x, y, z] = self.rows;
        Affine3A::from_mat4(Mat4::from_cols(x, y, z, Vec4::W).transpose())
    }

    /// The same thing, moved on by `by`.
    pub(crate) fn moved(mut self, by: Affine3A) -> Self {
        let m = by * self.place();
        let (columns, at) = (m.matrix3.transpose(), m.translation);
        self.rows = [
            columns.x_axis.extend(at.x),
            columns.y_axis.extend(at.y),
            columns.z_axis.extend(at.z),
        ];
        self
    }

    pub fn rough(mut self, rough: f32) -> Self {
        self.tint.w = rough;
        self
    }

    pub fn metal(mut self, metal: f32) -> Self {
        self.stuff.x = metal;
        self
    }

    pub fn glow(mut self, glow: f32) -> Self {
        self.stuff.y = glow;
        self
    }

    pub fn kind(mut self, kind: f32) -> Self {
        self.stuff.z = kind;
        self
    }

    pub fn seed(mut self, seed: f32) -> Self {
        self.stuff.w = seed;
        self
    }

    pub fn home(mut self, home: Vec4) -> Self {
        self.home = home;
        self
    }

    /// What the scene's shader is told, for its tests.
    #[cfg(test)]
    pub(crate) fn told(&self) -> Vec4 {
        self.home
    }

    /// As `told`: metal, glow, kind, seed.
    #[cfg(test)]
    pub(crate) fn told_stuff(&self) -> Vec4 {
        self.stuff
    }
}

/// How a group of things is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layer {
    /// Solid, and throws a shadow.
    Solid,
    /// Solid; its shadow would not be seen or is not worth its time.
    Bare,
    /// As `Bare`, and no water shows it: what stands too low or too near for any surface to
    /// mirror it into sight, such as grass by the eye. Its depth is not drawn ahead: for
    /// thin things the corners twice cost more than the pixels spared.
    Unmirrored,
    /// Seen through, drawn last by the scene's `sheet`: glass.
    Sheet,
}

/// One thing: its group and its number in it. The number stays until the thing is removed;
/// then a later thing may get it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Id {
    group: usize,
    thing: usize,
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

/// A group that is a model: its poses run beside the things.
pub(crate) struct Figure {
    pub model: Arc<Model>,
    pub poses: Vec<Pose>,
    /// Last change of a pose.
    posed: u64,
}

/// Things of one mesh.
pub(crate) struct Group {
    mesh: Mesh,
    layer: Layer,
    part: u32,
    /// Each eye draws only those it can see (`Props::sift`).
    sifted: bool,
    /// Without gaps, as the card draws them: a removed thing's place goes to the last one.
    /// `stamps` (the last change of a place) and `numbers` run beside it.
    things: Vec<Thing>,
    stamps: Vec<u64>,
    numbers: Vec<usize>,
    /// Where the thing of a number stands in `things`; `free` are the numbers without one.
    places: Vec<Option<usize>>,
    free: Vec<usize>,
    /// Last change of anything here, and of the mesh.
    touched: u64,
    shaped: u64,
    /// `mesh` is then what a ray meets, and the card draws the model.
    figure: Option<Figure>,
}

impl Group {
    pub(crate) fn mesh(&self) -> &Mesh {
        &self.mesh
    }

    pub(crate) fn layer(&self) -> Layer {
        self.layer
    }

    /// Whether an eye draws only those of the group it can see: asked for (`Props::sift`),
    /// and neither a model nor glass.
    pub(crate) fn sifted(&self) -> bool {
        self.sifted && self.figure.is_none() && self.layer != Layer::Sheet
    }

    pub(crate) fn part(&self) -> u32 {
        self.part
    }

    pub(crate) fn things(&self) -> &[Thing] {
        &self.things
    }

    /// The number of the thing at `place` of `things`.
    pub(crate) fn number(&self, place: usize) -> usize {
        self.numbers[place]
    }

    pub(crate) fn touched(&self) -> u64 {
        self.touched
    }

    pub(crate) fn shaped(&self) -> u64 {
        self.shaped
    }

    pub(crate) fn figure(&self) -> Option<&Figure> {
        self.figure.as_ref()
    }

    /// Last change the card has to know of.
    pub(crate) fn changed(&self) -> u64 {
        self.touched
            .max(self.figure.as_ref().map_or(0, |f| f.posed))
    }

    /// Runs of places changed after the stamp `seen`.
    pub(crate) fn since(&self, seen: u64) -> impl Iterator<Item = Range<usize>> + '_ {
        let mut at = 0;
        std::iter::from_fn(move || {
            let from = at + self.stamps[at..].iter().position(|s| *s > seen)?;
            let rest = &self.stamps[from..];
            at = from + rest.iter().position(|s| *s <= seen).unwrap_or(rest.len());
            Some(from..at)
        })
    }
}

/// Everything of a scene that can be seen or picked. Groups stay; their things come and go.
#[derive(Default)]
pub struct Props {
    groups: Vec<Group>,
    /// Stamp of the latest change.
    stamp: u64,
}

impl Props {
    /// A new group, with `things` numbered from 0 (may be none yet). Returns its number.
    pub fn add(&mut self, part: u32, layer: Layer, mesh: Mesh, things: Vec<Thing>) -> usize {
        let stamp = self.tick();
        let count = things.len();
        self.groups.push(Group {
            mesh,
            layer,
            part,
            things,
            stamps: vec![stamp; count],
            numbers: (0..count).collect(),
            places: (0..count).map(Some).collect(),
            free: Vec::new(),
            touched: stamp,
            shaped: stamp,
            figure: None,
            sifted: false,
        });
        self.groups.len() - 1
    }

    /// Has each eye draw only the things of `group` it can see: worth it for many small
    /// ones, of which most lie outside the view. Whether one is seen is asked for a ball
    /// round its mesh, where the scene's `bend` puts the mesh's middle: only for things
    /// that `bend` moves as a whole, give or take a metre. `bend` is told the `hub` of the
    /// mesh's first corner. Mirrored pictures and shadow maps draw them all. Say it before
    /// the scene's stage is built; models and `Layer::Sheet` are drawn as ever.
    pub fn sift(&mut self, group: usize) {
        self.groups[group].sifted = true;
    }

    /// A new group of one model, standing as `things` say, each in its own `Pose`
    /// (`Props::pose`), at first at rest. Returns its number.
    pub fn add_model(
        &mut self,
        part: u32,
        layer: Layer,
        model: Arc<Model>,
        things: Vec<Thing>,
    ) -> usize {
        let count = things.len();
        let group = self.add(part, layer, model.hull().clone(), things);
        self.groups[group].figure = Some(Figure {
            model,
            poses: vec![Pose::default(); count],
            posed: self.stamp,
        });
        group
    }

    /// Puts a thing of a model's group into `pose`. Not of another group: nothing happens.
    pub fn pose(&mut self, id: Id, pose: Pose) {
        let Some(place) = self.place(id) else {
            return;
        };
        let stamp = self.stamp + 1;
        let Some(figure) = &mut self.groups[id.group].figure else {
            return;
        };
        if figure.poses[place] == pose {
            return;
        }
        figure.poses[place] = pose;
        figure.posed = stamp;
        self.stamp = stamp;
    }

    /// One more thing of a group; it takes a free number if there is one.
    ///
    /// Panics when there is no such group.
    pub fn insert(&mut self, group: usize, thing: Thing) -> Id {
        let stamp = self.tick();
        let to = &mut self.groups[group];
        let number = to.free.pop().unwrap_or(to.places.len());
        let place = Some(to.things.len());
        if number == to.places.len() {
            to.places.push(place);
        } else {
            to.places[number] = place;
        }
        to.things.push(thing);
        to.stamps.push(stamp);
        to.numbers.push(number);
        if let Some(figure) = &mut to.figure {
            figure.poses.push(Pose::default());
        }
        to.touched = stamp;
        Id::new(group, number)
    }

    /// Changes a thing. A removed one stays removed.
    pub fn set(&mut self, id: Id, thing: Thing) {
        let Some(place) = self.place(id) else {
            return;
        };
        let stamp = self.tick();
        let group = &mut self.groups[id.group];
        group.things[place] = thing;
        group.stamps[place] = stamp;
        group.touched = stamp;
    }

    pub fn remove(&mut self, id: Id) {
        let Some(place) = self.place(id) else {
            return;
        };
        let stamp = self.tick();
        let group = &mut self.groups[id.group];
        group.things.swap_remove(place);
        group.stamps.swap_remove(place);
        group.numbers.swap_remove(place);
        if let Some(figure) = &mut group.figure {
            figure.poses.swap_remove(place);
        }
        group.places[id.thing] = None;
        group.free.push(id.thing);
        // The last one moved here, unless it was the one removed.
        if let Some(&moved) = group.numbers.get(place) {
            group.places[moved] = Some(place);
            group.stamps[place] = stamp;
        }
        group.touched = stamp;
    }

    /// Gives a group another mesh: a branch that grew. A model's group is one no longer.
    ///
    /// Panics when there is no such group.
    pub fn reshape(&mut self, group: usize, mesh: Mesh) {
        let stamp = self.tick();
        let group = &mut self.groups[group];
        group.mesh = mesh;
        group.figure = None;
        group.shaped = stamp;
        group.touched = stamp;
    }

    pub(crate) fn groups(&self) -> &[Group] {
        &self.groups
    }

    pub(crate) fn stamp(&self) -> u64 {
        self.stamp
    }

    fn place(&self, id: Id) -> Option<usize> {
        *self.groups.get(id.group)?.places.get(id.thing)?
    }

    fn tick(&mut self) -> u64 {
        self.stamp += 1;
        self.stamp
    }
}
