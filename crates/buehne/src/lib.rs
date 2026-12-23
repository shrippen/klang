//! The stage: klang's 3D engine. It draws a **scene** the way it sounds, for one eye or two.
//!
//! ```text
//!  sound (0..1) ──► Ear ──► Sound ─┐
//!  Scene: props, light, shader ────┼─► Stage ─► shadow ─► solid ─► air ─► bloom ─► develop
//!  View (camera, one per eye) ─────┘            └ once ┘  └────────── per eye ─────────┘
//! ```
//!
//! It knows scenes, light, cameras and values from 0 to 1: no songs, no player, no Qt.
//! The core never names a scene.

pub mod gpu;
pub mod light;
pub mod mesh;
mod pass;
pub mod picture;
pub mod props;
pub mod quality;
pub mod scene;
pub mod shape;
pub mod sound;
pub mod stage;
pub mod still;
mod timer;
pub mod view;

pub use ash::vk;
pub use glam;
pub use wgpu;
