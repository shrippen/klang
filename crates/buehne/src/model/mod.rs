//! Models made elsewhere (Blender), read from a `.glb` file's bytes: meshes, materials, bones
//! and their clips. CPU only, on any thread. glTF's space is the engine's: metres, y up, a
//! figure looks along +z.
//!
//! ```text
//!  bytes ─► file (checked) ─► load ─► Model ─► Props::add_model ─► Stage, Picker
//!                                       ▲ Pose (one a thing): clip, time, soft changes
//! ```
//!
//! Its colours, roughness, metal and glow are its own; a thing's tint colours them, a
//! thing's `glow` adds to their glow. `Thing::rough` and `metal` do not apply.
//! Read: triangles, normals, `TEXCOORD_0`, `COLOR_0`, one set of four bones, base colour
//! (factor and picture), roughness, metal, glow, two-sided materials, straight and stepped
//! keys. The rest is named in `left_out`, or an error where the model would be wrong.

use bytemuck::{Pod, Zeroable};
use glam::{Affine3A, Vec3, Vec4};

use crate::mesh::Mesh;
use crate::picture::IDS;

mod file;
mod json;
mod load;
mod pose;
mod rig;

#[cfg(test)]
mod tests;

pub use pose::Pose;
use rig::{Rig, Scratch};

/// One corner as the card takes it (`shaders/model.wgsl`).
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(crate) struct Vertex {
    pub at: Vec3,
    pub normal: Vec3,
    pub uv: [f32; 2],
    pub colour: Vec3,
    pub glow: Vec3,
    /// Roughness, metal, and the id of its picture (`IDS`: none).
    pub surface: Vec3,
    pub bones: [u16; 4],
    pub weights: [f32; 4],
}

/// Which faces of a model are seen.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Sides {
    Front,
    Both,
}

pub struct Model {
    vertices: Vec<Vertex>,
    order: Vec<u32>,
    sides: Sides,
    /// None: nothing moves, the vertices stand as they are.
    rig: Option<Rig>,
    /// In the rest pose.
    bounds: (Vec3, Vec3),
    /// What a ray meets (`pick.rs`).
    hull: Mesh,
    images: Vec<Vec<u8>>,
    /// Which vertices wear which of `images`.
    worn: Vec<(std::ops::Range<usize>, usize)>,
    left_out: Vec<&'static str>,
}

impl Model {
    /// From the bytes of a `.glb` file. Says what is wrong with a file it cannot read.
    pub fn from_glb(bytes: &[u8]) -> Result<Self, String> {
        load::model(bytes)
    }

    /// The number of the clip of this name, for a `Pose`.
    pub fn clip(&self, name: &str) -> Option<usize> {
        let rig = self.rig.as_ref()?;
        rig.clips.iter().position(|c| c.name == name)
    }

    /// Seconds a clip lasts; 0 for one there is not.
    pub fn length(&self, clip: usize) -> f32 {
        let rig = self.rig.as_ref();
        rig.and_then(|r| r.clips.get(clip)).map_or(0.0, |c| c.long)
    }

    /// The lowest and highest corner of the box around the model as it rests.
    pub fn bounds(&self) -> (Vec3, Vec3) {
        self.bounds
    }

    /// The pictures in the file, as they are written there (PNG or JPEG): the engine decodes
    /// none. The app does, hands them to `Stage::picture` and tells `texture` the ids.
    pub fn images(&self) -> &[Vec<u8>] {
        &self.images
    }

    /// Picture `image` of `images` is the stage's picture `id`. Before the model is put into
    /// a scene. Its corners are not repeated: coordinates beyond 0..1 show the edge.
    pub fn texture(&mut self, image: usize, id: u32) {
        let id = id.min(IDS) as f32;
        for (range, _) in self.worn.iter().filter(|w| w.1 == image) {
            for vertex in &mut self.vertices[range.clone()] {
                vertex.surface.z = id;
            }
        }
    }

    /// What the file holds that is not shown.
    pub fn left_out(&self) -> &[&'static str] {
        &self.left_out
    }

    pub(crate) fn vertices(&self) -> &[Vertex] {
        &self.vertices
    }

    pub(crate) fn order(&self) -> &[u32] {
        &self.order
    }

    pub(crate) fn sides(&self) -> Sides {
        self.sides
    }

    pub(crate) fn hull(&self) -> &Mesh {
        &self.hull
    }

    /// Matrices a figure needs in each pose; 0 for a model that does not move.
    pub(crate) fn bones(&self) -> usize {
        self.rig.as_ref().map_or(0, |rig| rig.bones.len())
    }

    /// Writes the rows of the bones' matrices in `pose`, three a bone.
    pub(crate) fn write_pose(&self, pose: &Pose, room: &mut Room, out: &mut Vec<Vec4>) {
        let Some(rig) = &self.rig else { return };
        out.extend(rig.pose(pose, &mut room.0).flat_map(rig::rows));
    }
}

/// Room to pose figures in, kept from frame to frame.
#[derive(Default)]
pub(crate) struct Room(Scratch);

/// Where a vertex goes under the bones' matrices.
fn moved(vertex: &Vertex, bones: &[Affine3A]) -> (Vec3, Vec3) {
    let (mut at, mut normal) = (Vec3::ZERO, Vec3::ZERO);
    for (&bone, &weight) in vertex.bones.iter().zip(&vertex.weights) {
        if weight <= 0.0 {
            continue;
        }
        let m = bones[usize::from(bone)];
        at += m.transform_point3(vertex.at) * weight;
        let turn = m.matrix3.inverse().transpose();
        normal += Vec3::from(turn * glam::Vec3A::from(vertex.normal)) * weight;
    }
    (at, normal.normalize_or_zero())
}
