//! Short ways to put things somewhere.

use glam::{Affine3A, EulerRot, Quat, Vec3, Vec4, vec4};

use super::world::Kind;
use crate::props::Thing;

/// How the shader moves a thing (`home.x`).
#[derive(Clone, Copy)]
pub enum Place {
    /// With the train.
    Aboard = 0,
    /// Every `PERIOD` metres along the track.
    Along = 1,
    /// At each platform.
    Platform = 2,
    /// As `Along`, and driving down the road (`home.z` m/s).
    Road = 3,
}

pub fn at(place: Vec3, size: Vec3) -> Affine3A {
    Affine3A::from_scale_rotation_translation(size, Quat::IDENTITY, place)
}

/// `turn`: around x, y and z.
pub fn turned(place: Vec3, size: Vec3, turn: Vec3) -> Affine3A {
    let turn = Quat::from_euler(EulerRot::XYZ, turn.x, turn.y, turn.z);
    Affine3A::from_scale_rotation_translation(size, turn, place)
}

/// A thing aboard the train: it belongs to no world and stays when one ends.
pub fn aboard(by: Affine3A, tint: Vec3) -> Thing {
    Thing::new(by, tint).home(vec4(Place::Aboard as i32 as f32, -1.0, 0.0, 0.0))
}

/// A thing of a world; `more` goes to the shader's `home.zw`.
pub fn along(kind: Kind, by: Affine3A, tint: Vec3, more: [f32; 2]) -> Thing {
    Thing::new(by, tint).home(vec4(
        Place::Along as i32 as f32,
        kind as i32 as f32,
        more[0],
        more[1],
    ))
}

/// A thing beside the track in every world.
pub fn beside(by: Affine3A, tint: Vec3) -> Thing {
    Thing::new(by, tint).home(vec4(Place::Along as i32 as f32, -1.0, 0.0, 0.0))
}

pub fn platform(by: Affine3A, tint: Vec3) -> Thing {
    Thing::new(by, tint).home(Vec4::X * Place::Platform as i32 as f32)
}

/// The surfaces, and `Look::ALL` with every one of them.
macro_rules! looks {
    ($($(#[$said:meta])* $look:ident = $number:literal,)*) => {
        /// Surfaces of `ride.wgsl` and the worlds' shaders (`Thing::kind`). The shader knows
        /// each as `LOOK_<NAME>` (`shader.rs`).
        #[derive(Clone, Copy, Debug)]
        pub enum Look {
            $($(#[$said])* $look = $number,)*
        }

        impl Look {
            pub const ALL: &[Look] = &[$(Look::$look),*];
        }
    };
}

looks! {
    /// Rough beams.
    Wood = 1,
    /// Boards aboard, with their grain (`Kit::wood`).
    Planed = 13,
    Cloth = 2,
    Pane = 3,
    Concrete = 4,
    Sign = 5,
    /// Glows with the lows, the mids, the highs.
    Low = 6,
    Mid = 7,
    High = 8,
    Poster = 9,
    /// A lit board with a poster's motif.
    Board = 12,
    House = 10,
    Street = 11,
    Rock = 20,
    Crystal = 21,
    Boulder = 30,
    Cliff = 40,
    Blade = 41,
    Gull = 42,
    Window = 43,
    Plane = 50,
    Summit = 51,
    Column = 52,
    Gem = 53,
    Gate = 54,
    Tube = 55,
    Bark = 60,
    Soil = 61,
    Stone = 62,
    Manor = 63,
    Flame = 64,
    Eye = 65,
    Raven = 66,
    Shade = 67,
    Meadow = 70,
    Paint = 71,
    Canvas = 72,
    Bulb = 73,
    Leaf = 74,
    Model = 80,
}

pub trait Looks {
    fn look(self, look: Look) -> Self;
}

impl Looks for Thing {
    fn look(self, look: Look) -> Self {
        self.kind(look as i32 as f32)
    }
}
