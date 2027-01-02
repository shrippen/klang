//! What hangs in a scene's air this moment, in numbers: the far haze, layers of mist and what
//! carries them. The core gives them their shape and lights them (`shaders/airlight.wgsl`); a
//! scene needs no code of its own for it. The mists are seen only where `Scene::air` is above 0.
//!
//! ```text
//!     high ┄┄┄╭──╮┄┄╭───╮┄┄  billows: the top goes up and down with `ragged`
//!          ░░▓▓▓░░▓▓▓▓▓░░░  holes: `ragged` 0 is even milk, 1 is torn wisps
//!      low ┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄  ─► drift
//! ```

use glam::{DVec3, Vec3, Vec4};

/// Layers of mist a scene has at most.
pub const MISTS: usize = 4;

/// The far air: takes the colour of what is far, thinning upwards. A closed formula
/// (`far_haze`, `shaders/kernel.wgsl`), so every tier and every scene has it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Haze {
    pub colour: Vec3,
    /// Per metre at height 0; 0: clear.
    pub density: f32,
    /// Thins out by e every so many metres upwards.
    pub height: f32,
}

/// What a layer's heights are counted from.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Over {
    /// The picture's zero: a level sheet, as in a valley.
    #[default]
    World,
    /// The ground under each place (`Scene::land`); without land as `World`.
    Ground,
}

/// A layer of mist.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Mist {
    pub over: Over,
    /// Metres between which it lies.
    pub low: f32,
    pub high: f32,
    /// Share of the light taken per metre where it is, on average.
    pub density: f32,
    /// 0 even, 1 torn into wisps with holes and billows.
    pub ragged: f32,
    /// Metres of one wisp.
    pub billow: f32,
    /// Metres from the eye beyond which it thins away, gone at twice that; 0: as far as the
    /// air. For a haze with nothing behind it: seen edge-on to the end it would be a wall.
    pub reach: f32,
    /// What it throws on of the light that meets it: white is (1, 1, 1).
    pub colour: Vec3,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Air {
    pub haze: Haze,
    /// At most `MISTS`; more are left out.
    pub mists: Vec<Mist>,
    /// Added to a place of the picture to find it in the world, where the picture's zero
    /// moves along: the mist stays with the world. In `f64`, as `drift`: both grow for hours.
    pub origin: DVec3,
    /// Metres the wind has carried the mist. A scene counts it by its own clock, so that it
    /// stands when the scene does.
    pub drift: DVec3,
    /// A room the mist keeps out of: where `dot(indoors.xyz, place) + indoors.w > 0`. Lamps
    /// show only a trace of dust there. Zero: none.
    pub indoors: Vec4,
}

impl Default for Air {
    fn default() -> Self {
        Self {
            haze: Haze::default(),
            mists: Vec::new(),
            origin: DVec3::ZERO,
            drift: DVec3::ZERO,
            indoors: Vec4::ZERO,
        }
    }
}
