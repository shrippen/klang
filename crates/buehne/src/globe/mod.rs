//! The night globe: the earth with a light for every place that has stations, seen from
//! above the middle of the picture.
//!
//! ```text
//!  app ──► eye, clock, chosen + level ──► Globe::step ──► own[] ──► globe.wgsl
//!          places (once)                    └─ labels: which names are written
//!  app ◄── pictures (the map, names wanted) ── place_at, under_cross (select)
//! ```
//!
//! The globe has no light of the stage's: its shader shades itself from the sun's place,
//! and everything on it is drawn as sheets in screen pixels. The app hands the pictures to
//! the stage: the map's (`Globe::pictures`, again whenever `Stage::wanted` asks) and one
//! per name (`Globe::named`).

mod build;
mod labels;
mod map;
mod select;
mod shader;
mod sun;

use std::borrow::Cow;
use std::time::SystemTime;

use glam::{Mat3, Quat, Vec2, Vec3, Vec4, vec2, vec3, vec4};

use labels::Labels;
pub use labels::Named;
pub use sun::beneath;

use crate::light::{Fog, Sun};
use crate::picture::Picture;
use crate::props::Props;
use crate::scene::{OWN, Scene, Setting};
use crate::sound::{Sound, sane};
use crate::view::{Lens, View};

/// Metres from the middle of the earth to its ground.
const RADIUS: f32 = 10.0;
/// Radians from the top of the picture to its bottom.
const HEIGHT_OF_VIEW: f32 = 0.61;
/// Pixels of a picture 1080 high the crosshair reaches for the place whose name it asks for.
const CROSS_REACH: f32 = 24.0;
/// Of half a picture, the least left for the ball beside a card.
const LEAST_ROOM: f32 = 0.1;
/// Room around the ball in a narrow picture, as a factor of its rim.
const RIM_ROOM: f32 = 1.02;
/// The lowest and highest the eye may stand, in radii above the ground.
pub const LOW: f32 = 0.04;
pub const HIGH: f32 = 3.2;
/// The eye never looks straight down a pole: north would have no direction.
const STEEPEST: f32 = 88.0;
/// How fast the rings of the chosen place rise and fall, per second.
const RISE: f32 = 14.0;
const FALL: f32 = 3.5;
/// Pixels of a written name from top to bottom, on a picture 1080 high.
const NAME_TALL: f32 = 34.0;
/// Radius of an area's ring in pixels of a picture 1080 high: a base, what each doubling of
/// its stations adds, and the factors high up and close over the ground.
const AREA_SIZE: [f32; 4] = [3.2, 1.05, 0.72, 1.8];
/// The heights between which lights grow from their size far off to their size close.
const FAR_OFF: f32 = 3.0;
const CLOSE_BY: f32 = 0.1;

/// 0 at `height` radii high up (the whole ball), 1 close over the ground. As `globe_close` in
/// the shader.
fn closeness(height: f32) -> f32 {
    let span = FAR_OFF.ln() - CLOSE_BY.ln();
    ((FAR_OFF.ln() - height.ln()) / span).clamp(0.0, 1.0)
}

/// Radius of an area's ring in pixels. As `area_size` in the shader.
fn area_size(stations: u32, height: f32) -> f32 {
    let [base, grow, far, near] = AREA_SIZE;
    let size = base + grow * (1.0 + stations as f32).log2();
    size * (far + (near - far) * closeness(height))
}

/// A place with stations, or an area of which nothing closer is known.
#[derive(Clone, Copy, Debug)]
pub struct Place {
    /// Degrees north and east.
    pub lat: f32,
    pub lon: f32,
    pub stations: u32,
    pub kind: Kind,
    /// Width by height of the picture of its name.
    pub name_shape: f32,
}

impl Place {
    /// Whether it lies anywhere: broken coordinates are never drawn, named or found.
    fn somewhere(&self) -> bool {
        self.lat.is_finite() && self.lon.is_finite()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Town,
    /// Stations that say no more than their country (or state).
    Area,
}

/// Where the eye is: over `lat`, `lon` (degrees), `height` radii above the ground.
#[derive(Clone, Copy, Debug)]
pub struct Eye {
    pub lat: f32,
    pub lon: f32,
    pub height: f32,
}

/// The place that is played, and how loud it is just now, 0..1: its rings breathe with it.
#[derive(Clone, Copy, Debug)]
pub struct Chosen {
    pub place: usize,
    pub level: f32,
}

pub struct Globe {
    props: Props,
    places: Vec<Place>,
    labels: Labels,
    eye: Eye,
    /// Where the sun stands.
    sun: Vec3,
    chosen: Option<Chosen>,
    /// Width by height of the picture, and how far the globe stands left of its middle, in
    /// half widths.
    shape: (f32, f32),
    /// The level as shown: it follows `Chosen::level` smoothly.
    pulse: f32,
}

/// The way from the middle of the earth to `lat`, `lon` (degrees). East is to the right,
/// north up.
fn way(lat: f32, lon: f32) -> Vec3 {
    let (lat, lon) = (lat.to_radians(), lon.to_radians());
    vec3(lat.cos() * lon.cos(), lat.sin(), -lat.cos() * lon.sin())
}

impl Globe {
    pub fn new(places: Vec<Place>) -> Self {
        let mut props = Props::default();
        build::all(&mut props, &places);
        let mut globe = Self {
            labels: Labels::new(&mut props),
            props,
            places,
            eye: Eye {
                lat: 30.0,
                lon: 10.0,
                height: HIGH,
            },
            sun: Vec3::X,
            chosen: None,
            shape: (16.0 / 9.0, 0.0),
            pulse: 0.0,
        };
        globe.clock(SystemTime::UNIX_EPOCH);
        globe
    }

    /// The pictures of the map and their ids, decoded anew: the app keeps them.
    pub fn pictures() -> Vec<(u32, Picture)> {
        (0..).zip(map::faces()).collect()
    }

    pub fn look(&mut self, eye: Eye) {
        self.eye = Eye {
            lat: eye.lat.clamp(-STEEPEST, STEEPEST),
            lon: (eye.lon + 180.0).rem_euclid(360.0) - 180.0,
            height: eye.height.clamp(LOW, HIGH),
        };
    }

    /// The time whose day and night are shown.
    pub fn clock(&mut self, time: SystemTime) {
        let (lat, lon) = beneath(time);
        self.sun = way(lat, lon);
    }

    pub fn choose(&mut self, chosen: Option<Chosen>) {
        self.chosen = chosen.filter(|c| self.places.get(c.place).is_some_and(Place::somewhere));
    }

    /// The picture's width by height, and how far left of the middle the globe stands (in
    /// half widths), for a card beside it.
    pub fn frame(&mut self, aspect: f32, left: f32) {
        self.shape = (aspect, left);
    }

    /// Names that are new in a picture slot: the app hands in their picture under that id.
    pub fn named(&mut self) -> Vec<Named> {
        self.labels.fresh()
    }

    /// Every name written now: a new stage has none of their pictures.
    pub fn names(&self) -> Vec<Named> {
        self.labels.all()
    }

    pub fn view(&self) -> View {
        let out = way(self.eye.lat, self.eye.lon);
        let right = Vec3::Y.cross(out).normalize_or(Vec3::Z);
        let turned = Quat::from_mat3(&Mat3::from_cols(right, out.cross(right), out));
        let (aspect, left) = self.shape;
        // A narrow picture sees wider, so that the ball fits from high up.
        let room = aspect * (1.0 - left.abs()).max(LEAST_ROOM);
        let rim = ((1.0 + HIGH).powi(2) - 1.0).sqrt().recip() * RIM_ROOM;
        let tall = 2.0 * (rim / room).atan().max(HEIGHT_OF_VIEW / 2.0);
        let mut lens = Lens::even(tall, aspect);
        let shift = left * lens.right;
        lens.left += shift;
        lens.right += shift;
        View {
            at: out * RADIUS * (1.0 + self.eye.height),
            turned,
            lens,
        }
    }

    /// The picture's size as if it were 1080 high.
    fn pixels(&self) -> Vec2 {
        vec2(1080.0 * self.shape.0, 1080.0)
    }

    /// The faces of the map, the one most looked at first: a weak card keeps only the first
    /// ones fine (`Quality::close`).
    fn close(&self) -> Vec<u32> {
        let out = way(self.eye.lat, self.eye.lon);
        let mut ids: Vec<u32> = (0..map::FACES as u32).collect();
        let facing = |id: u32| map::FACE_WAYS[id as usize].dot(out);
        ids.sort_by(|&a, &b| facing(b).total_cmp(&facing(a)));
        ids
    }

    fn own(&self) -> [Vec4; OWN] {
        let mut own = [Vec4::ZERO; OWN];
        own[0] = self.sun.extend(self.eye.height);
        if let Some(chosen) = self.chosen {
            let place = &self.places[chosen.place];
            own[1] = way(place.lat, place.lon).extend(self.pulse);
            let area = f32::from(u8::from(place.kind == Kind::Area));
            own[2] = vec4(place.stations as f32, area, 1.0, 0.0);
        }
        own[3] = way(self.eye.lat, self.eye.lon).extend(0.0);
        own
    }
}

impl Scene for Globe {
    fn shader(&self) -> Cow<'static, str> {
        shader::source().into()
    }

    fn props(&self) -> &Props {
        &self.props
    }

    fn step(&mut self, seconds: f32, _sound: &Sound) -> Setting {
        let seconds = sane(seconds);
        let heard = self.chosen.map_or(0.0, |c| c.level);
        let heard = if heard.is_finite() {
            heard.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let speed = if heard > self.pulse { RISE } else { FALL };
        self.pulse += (heard - self.pulse) * (1.0 - (-speed * seconds).exp());

        let seen = labels::Seen {
            places: &self.places,
            eye: self.eye,
            view: self.view(),
            pixels: self.pixels(),
            chosen: self.chosen.map(|c| c.place),
            cross: self.under_cross(CROSS_REACH),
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
            close: self.close(),
            exposure: 1.0,
            bloom: 0.4,
            air: Default::default(),
        }
    }
}

#[cfg(test)]
mod tests;
