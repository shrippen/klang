//! The night globe: the earth with a light for every place that has stations, seen from
//! above the middle of the picture.
//!
//! ```text
//!  app ──► eye (lat, lon, height), clock, choice ──► Globe::step ──► own[] ──► globe.wgsl
//!          places, coast and border lines (once)        └─ labels: which names are written
//! ```
//!
//! The globe has no light of the stage's: its shader shades itself from the sun's place,
//! and everything on it is drawn as sheets in screen pixels.

mod build;
mod labels;
pub mod sun;

use std::borrow::Cow;

use glam::{Mat3, Quat, Vec3, Vec4, vec3, vec4};

use labels::Labels;
pub use labels::Named;

use crate::light::{Fog, Sun};
use crate::props::Props;
use crate::scene::{OWN, Scene, Setting};
use crate::sound::Sound;
use crate::view::{Lens, View};

/// Metres from the middle of the earth to its ground.
pub const RADIUS: f32 = 10.0;
/// Radians from the top of the picture to its bottom.
const HEIGHT_OF_VIEW: f32 = 0.61;
/// The lowest and highest the eye may stand, in radii above the ground.
pub const LOW: f32 = 0.04;
pub const HIGH: f32 = 3.2;
/// The eye never looks straight down a pole: north would have no direction.
const STEEPEST: f32 = 88.0;
/// Textures of the six faces of the map: picture ids 0 to 5.
pub const FACES: u32 = 6;
/// How fast the pulse of the chosen place rises and falls, per second.
const RISE: f32 = 14.0;
const FALL: f32 = 3.5;

/// A place with stations, or a region of which nothing closer is known.
#[derive(Clone, Copy, Debug)]
pub struct Place {
    pub lat: f32,
    pub lon: f32,
    pub stations: u32,
    pub kind: Kind,
    /// Width by height of its written name.
    pub name_shape: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Town,
    /// Stations that say no more than their country (or state).
    Region,
}

/// What the globe is made of, loaded by the app.
#[derive(Default)]
pub struct Map {
    pub places: Vec<Place>,
    /// Lines on the unit ball.
    pub coasts: Vec<Vec<Vec3>>,
    pub borders: Vec<Vec<Vec3>>,
}

/// Where the eye is: over `lat`, `lon`, `height` radii above the ground.
#[derive(Clone, Copy, Debug)]
pub struct Eye {
    pub lat: f32,
    pub lon: f32,
    pub height: f32,
}

pub struct Globe {
    props: Props,
    places: Vec<Place>,
    labels: Labels,
    eye: Eye,
    /// Seconds since 1970, UTC: where the sun stands.
    clock: f64,
    chosen: Option<usize>,
    /// Width by height of the picture, and how far the globe stands left of its middle, in
    /// half widths.
    shape: (f32, f32),
    /// Pixels from the top of the picture to its bottom: names are placed in pixels.
    tall: f32,
    pulse: f32,
}

/// The way from the middle of the earth to `lat`, `lon` (degrees). East is to the right,
/// north up.
pub fn way(lat: f32, lon: f32) -> Vec3 {
    let (lat, lon) = (lat.to_radians(), lon.to_radians());
    vec3(lat.cos() * lon.cos(), lat.sin(), -lat.cos() * lon.sin())
}

impl Globe {
    pub fn new(map: Map) -> Self {
        let mut props = Props::default();
        build::all(&mut props, &map);
        Self {
            labels: Labels::new(&mut props),
            props,
            places: map.places,
            eye: Eye {
                lat: 30.0,
                lon: 10.0,
                height: HIGH,
            },
            clock: 0.0,
            chosen: None,
            shape: (16.0 / 9.0, 0.0),
            tall: 1080.0,
            pulse: 0.0,
        }
    }

    pub fn look(&mut self, eye: Eye) {
        self.eye = Eye {
            lat: eye.lat.clamp(-STEEPEST, STEEPEST),
            lon: (eye.lon + 180.0).rem_euclid(360.0) - 180.0,
            height: eye.height.clamp(LOW, HIGH),
        };
    }

    pub fn clock(&mut self, unix: f64) {
        self.clock = unix;
    }

    /// The place that is played; its light pulses with the sound.
    pub fn choose(&mut self, place: Option<usize>) {
        self.chosen = place;
    }

    /// The picture's width by height, its pixels from top to bottom, and how far left of the
    /// middle the globe stands (in half widths), for a card beside it.
    pub fn frame(&mut self, aspect: f32, tall: u32, left: f32) {
        self.shape = (aspect, left);
        self.tall = tall as f32;
    }

    /// The place nearest to what is under the crosshair, within `most` degrees.
    pub fn under_cross(&self, most: f32) -> Option<usize> {
        let at = way(self.eye.lat, self.eye.lon);
        let near = self
            .places
            .iter()
            .enumerate()
            .map(|(i, p)| (i, at.angle_between(way(p.lat, p.lon)).to_degrees()))
            .filter(|(_, far)| *far <= most);
        near.min_by(|a, b| a.1.total_cmp(&b.1)).map(|(i, _)| i)
    }

    /// Names that are new in a picture slot: the app hands in their picture under that id.
    pub fn named(&mut self) -> Vec<Named> {
        self.labels.fresh()
    }

    pub fn view(&self) -> View {
        let out = way(self.eye.lat, self.eye.lon);
        let right = Vec3::Y.cross(out).normalize_or(Vec3::Z);
        let turned = Quat::from_mat3(&Mat3::from_cols(right, out.cross(right), out));
        let (aspect, left) = self.shape;
        let mut lens = Lens::even(HEIGHT_OF_VIEW, aspect);
        let shift = left * lens.right;
        lens.left += shift;
        lens.right += shift;
        View {
            at: out * RADIUS * (1.0 + self.eye.height),
            turned,
            lens,
        }
    }

    fn own(&self) -> [Vec4; OWN] {
        let mut own = [Vec4::ZERO; OWN];
        own[0] = sun::over(self.clock).extend(self.eye.height);
        let chosen = self.chosen.and_then(|i| self.places.get(i));
        if let Some(place) = chosen {
            own[1] = way(place.lat, place.lon).extend(self.pulse);
            let region = f32::from(u8::from(place.kind == Kind::Region));
            own[2] = vec4(place.stations as f32, region, 1.0, 0.0);
        }
        own[3] = way(self.eye.lat, self.eye.lon).extend(0.0);
        own
    }
}

impl Scene for Globe {
    fn shader(&self) -> Cow<'static, str> {
        include_str!("../../shaders/globe.wgsl").into()
    }

    fn props(&self) -> &Props {
        &self.props
    }

    fn step(&mut self, seconds: f32, sound: &Sound) -> Setting {
        let heard = (0.6 * sound.low + 0.4 * sound.level).clamp(0.0, 1.0);
        let speed = if heard > self.pulse { RISE } else { FALL };
        self.pulse += (heard - self.pulse) * (1.0 - (-speed * seconds).exp());

        let view = self.view();
        let seen = labels::Seen {
            places: &self.places,
            eye: self.eye,
            view,
            pixels: [self.tall * self.shape.0, self.tall],
            chosen: self.chosen,
        };
        self.labels.step(&mut self.props, seconds, &seen);

        Setting {
            // No light of the stage's: the shader knows where the sun stands.
            sun: Sun {
                way: Vec3::Y,
                colour: Vec3::ZERO,
                beams: 0.0,
                about: Vec3::ZERO,
                radius: RADIUS,
            },
            sky: Vec3::ZERO,
            ground: Vec3::ZERO,
            fog: Fog {
                colour: Vec3::ZERO,
                density: 0.0,
                height: 100.0,
            },
            lamps: Vec::new(),
            own: self.own(),
            hidden: 0,
            dry: 0,
            sparks: 0,
            close: (0..FACES).collect(),
            exposure: 1.0,
            bloom: 0.4,
        }
    }
}
