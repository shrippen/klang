//! The lights of a scene. Colours are linear and may be above 1.

use glam::{Vec3, vec3};

/// The one light from far away: sun, moon, the glow of a disc.
#[derive(Clone, Copy, Debug)]
pub struct Sun {
    /// Towards the light.
    pub way: Vec3,
    pub colour: Vec3,
    /// How much of it hangs in the air as beams, 0..1.
    pub beams: f32,
    /// Its shadows fall within `radius` metres of here.
    pub about: Vec3,
    pub radius: f32,
}

/// A lamp somewhere in the scene.
#[derive(Clone, Copy, Debug)]
pub struct Lamp {
    pub at: Vec3,
    /// Metres until nothing of it is left.
    pub reach: f32,
    pub colour: Vec3,
    /// Where a spot shines; not used by a bare bulb.
    pub way: Vec3,
    /// Cosine of the angle a spot spreads to each side; -1 for a bare bulb.
    pub spread: f32,
    /// The glow that hangs around it in the air, 0..1.
    pub halo: f32,
    /// Throws shadows (spots only). The nearest few of a scene do, as the quality allows.
    pub shadow: bool,
}

impl Lamp {
    pub fn bulb(at: Vec3, reach: f32, colour: Vec3) -> Self {
        Self {
            at,
            reach,
            colour,
            way: Vec3::NEG_Y,
            spread: -1.0,
            halo: 0.0,
            shadow: false,
        }
    }

    /// `angle`: from the middle to the edge of the light, in radians.
    pub fn spot(at: Vec3, reach: f32, colour: Vec3, way: Vec3, angle: f32) -> Self {
        Self {
            way: way.normalize_or(Vec3::NEG_Y),
            spread: angle.cos(),
            shadow: true,
            ..Self::bulb(at, reach, colour)
        }
    }

    pub fn halo(self, halo: f32) -> Self {
        Self { halo, ..self }
    }
}

/// 0 up to `from`, 1 from `to` on, without a kink between.
pub(crate) fn smoothstep(from: f32, to: f32, x: f32) -> f32 {
    let t = ((x - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Air that takes the colour of far things.
#[derive(Clone, Copy, Debug)]
pub struct Fog {
    pub colour: Vec3,
    /// Per metre at height 0.
    pub density: f32,
    /// Thins out by e every so many metres upwards.
    pub height: f32,
}

/// A colour of `kelvin` degrees, its strongest part 1 (about 1000 to 12000).
pub fn kelvin(k: f32) -> Vec3 {
    let t = k / 100.0;
    let (r, g, b) = if t <= 66.0 {
        let blue = if t <= 19.0 {
            0.0
        } else {
            138.52 * (t - 10.0).ln() - 305.04
        };
        (255.0, 99.47 * t.ln() - 161.12, blue)
    } else {
        (
            329.7 * (t - 60.0).powf(-0.1332),
            288.12 * (t - 60.0).powf(-0.0755),
            255.0,
        )
    };
    (vec3(r, g, b) / 255.0)
        .clamp(Vec3::ZERO, Vec3::ONE)
        .powf(2.2)
}
