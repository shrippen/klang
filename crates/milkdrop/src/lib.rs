//! Milkdrop presets for klang: finds them, chooses one and draws it with `lactea`.
//!
//! ```text
//!  folders ─▶ Shelf ─▶ Picker ◀─ energy      which preset
//!                        │ ◀──── Turn        when
//!                        ▼
//!  PCM, time ─────────▶ Show ─▶ TextureView
//! ```
//!
//! Knows no song, server or Qt: device, queue, target, samples, times and numbers 0..1 come in.

mod glance;
mod hash;
mod known;
mod pace;
mod pick;
mod shelf;
mod show;
mod textures;
mod turn;
mod walk;
mod warm;

pub use glance::Light;
pub use pick::Picker;
pub use shelf::{Motion, Preset, Shelf};
pub use show::{Change, Damping, STACK, Setup, Show, State};
pub use turn::{Hold, Turn};
pub use warm::warm;
