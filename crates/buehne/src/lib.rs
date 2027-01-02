//! The stage: klang's 3D engine. It draws a **scene** the way it sounds, for one eye or two.
//!
//! ```text
//!  sound (0..1) ──► Ear ──► Sound ─┐
//!  Scene: props, light, shader ────┼─► Stage ─► shadow ─► solid ─► air ─► bloom ─► develop
//!  View (camera, one per eye) ─────┘            └ once ┘  └────────── per eye ─────────┘
//!  Scene: clouds (if any) ─────────────────► their light (once) ─► marched after solid
//!  Scene: land (if any) ───────────────────► ground and plants, drawn with solid
//! ```
//!
//! It knows scenes, light, cameras and values from 0 to 1: no songs, no player, no Qt.
//! `ride` and `globe` are scenes like any other: the core never names them.

pub mod air;
mod choice;
pub mod glide;
pub mod globe;
pub mod gpu;
pub mod grain;
pub mod hands;
pub mod land;
pub mod light;
pub mod mesh;
pub mod meter;
pub mod model;
mod open;
mod pass;
pub mod pick;
pub mod picture;
pub mod props;
pub mod quality;
pub mod ride;
pub mod route;
pub mod scene;
pub mod shape;
pub mod sound;
pub mod stage;
pub mod still;
mod timer;
mod tree;
#[cfg(test)]
mod turn;
pub mod view;

pub use ash::vk;
pub use glam;
pub use wgpu;
