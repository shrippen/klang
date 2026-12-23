//! The things of a scene: meshes and where they stand, each many times over.

use bytemuck::{Pod, Zeroable};
use glam::{Affine3A, Mat4, Vec3, Vec4};

use crate::mesh::Mesh;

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
}

/// How a group of things is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layer {
    /// Solid, and throws a shadow.
    Solid,
    /// Solid; its shadow would not be seen or is not worth its time.
    Bare,
    /// Seen through, drawn last by the scene's `sheet`: glass.
    Sheet,
}

pub struct Group {
    pub mesh: Mesh,
    pub things: Vec<Thing>,
    pub layer: Layer,
    /// Scenes switch groups off that are nowhere near (`Setting::hidden`), by this number.
    pub part: u32,
}

/// Everything of a scene that is built once.
#[derive(Default)]
pub struct Props {
    pub groups: Vec<Group>,
}

impl Props {
    pub fn add(&mut self, part: u32, layer: Layer, mesh: Mesh, things: Vec<Thing>) {
        if things.is_empty() {
            return;
        }
        self.groups.push(Group {
            mesh,
            things,
            layer,
            part,
        });
    }
}
