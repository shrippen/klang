//! The train ride: one track through all worlds, seen out of a carriage window. A stop is a
//! song of the queue, its world the song's.
//!
//! ```text
//!  Line (queue, time left) ─► Track (where, which worlds) ─┐
//!  Sound ──────────────────► worlds, carriage, platform ───┴─► Setting ─► Stage
//! ```

mod build;
mod carriage;
mod city;
mod hole;
mod mine;
mod platform;
pub mod track;
pub mod world;

use std::borrow::Cow;

use glam::{EulerRot, Quat, Vec2, Vec3, Vec4, vec3, vec4};

use crate::light::{Fog, Sun, smoothstep};
use crate::props::Props;
use crate::scene::{OWN, Scene, Setting};
use crate::sound::Sound;
use crate::view::{Lens, View};
use track::{Line, Motion, Platform, STRETCHES, Track};
use world::{Here, Kind, Mood, PERIOD, World};

/// Picture ids: below `SIGNS` the platforms' signs, then the song's cover.
const SIGNS: usize = 2;
pub const COVER: u32 = SIGNS as u32;
/// A world's lamps come on between these weights of their place: they are out before it
/// stops looking like their world.
const LAMPS_ON: [f32; 2] = [0.6, 0.95];
/// Sparks near the window.
const SPARKS: u32 = 2600;

pub struct Ride {
    pub line: Line,
    pub motion: Motion,
    track: Track,
    time: f32,
    /// Where the passenger leans, -0.5..0.5 to each side, and where to.
    lean: Vec2,
    pub leans_to: Vec2,
    /// Whose name hangs on which sign.
    signs: [Option<i32>; SIGNS],
    props: Props,
}

/// The carriage, the platforms and all worlds: the ride's things, which only its shader moves.
fn built() -> Props {
    let mut props = Props::default();
    carriage::props(&mut props);
    platform::props(&mut props);
    for kind in Kind::ALL {
        world(kind).props(&mut props);
    }
    props
}

fn world(kind: Kind) -> &'static dyn World {
    match kind {
        Kind::City => &city::City,
        Kind::Mine => &mine::Mine,
        Kind::Hole => &hole::Hole,
    }
}

impl Default for Ride {
    fn default() -> Self {
        Self {
            line: Line::default(),
            motion: Motion::Full,
            track: Track::default(),
            time: 0.0,
            lean: Vec2::ZERO,
            leans_to: Vec2::ZERO,
            signs: [None; SIGNS],
            props: built(),
        }
    }
}

impl Ride {
    /// The passenger's view out of a picture `aspect` as wide as high.
    pub fn view(&self, aspect: f32) -> View {
        // The whole window is seen, or as many of them as fit beside each other.
        let half = (1.12_f32).max(1.95 / aspect);
        let shake = (self.track.speed.abs() / 14.0).min(1.5);
        let t = self.time;
        let jolt = ((t * 9.3).sin() * 0.0014 + (t * 5.1).sin() * 0.0018) * shake;
        View {
            at: vec3(self.lean.x * 0.55, 0.04 - self.lean.y * 0.2 + jolt, 0.0),
            turned: Quat::from_euler(
                EulerRot::YXZ,
                -self.lean.x * 0.2,
                -0.045 - self.lean.y * 0.1,
                jolt * 0.5,
            ),
            lens: Lens::even(2.0 * (half / -carriage::WALL).atan(), aspect),
        }
    }

    /// The name of song `key` is to hang on a platform's sign: the picture's id, once.
    pub fn sign_wanted(&mut self) -> Option<(u32, i32)> {
        let up = self.track.platforms.map(|p| p.map(|p| p.key));
        let key = up
            .into_iter()
            .flatten()
            .find(|key| !self.signs.contains(&Some(*key)))?;
        let slot = self
            .signs
            .iter()
            .position(|s| s.is_none() || !up.contains(s))?;
        self.signs[slot] = Some(key);
        Some((slot as u32, key))
    }

    /// The pictures the passenger sees close: the named signs and the cover.
    fn close(&self) -> Vec<u32> {
        let named = |slot: &usize| self.signs[*slot].is_some();
        let signs = (0..SIGNS).filter(named).map(|slot| slot as u32);
        signs.chain([COVER]).collect()
    }

    /// A picture taken now would differ from the last although no music runs.
    pub fn restless(&self) -> bool {
        self.track.restless() || self.lean.distance(self.leans_to) > 0.002
    }

    pub fn time(&self) -> f32 {
        self.time
    }

    fn slot(&self, platform: Option<Platform>) -> (f32, f32) {
        let Some(platform) = platform else {
            return (1e6, 0.0);
        };
        let slot = self.signs.iter().position(|s| *s == Some(platform.key));
        (
            (platform.at - self.track.at) as f32,
            slot.map_or(-1.0, |s| s as f32),
        )
    }

    fn own(&self) -> [Vec4; OWN] {
        let track = &self.track;
        let mut own = [Vec4::ZERO; OWN];
        let along = |every: f64| track.at.rem_euclid(every) as f32;
        own[0] = vec4(
            along(f64::from(PERIOD)),
            along(4096.0),
            track.speed,
            self.time,
        );
        own[1] = track.borders();
        own[2..2 + STRETCHES].copy_from_slice(&track.mixes());
        let [(a, slot_a), (b, slot_b)] = track.platforms.map(|p| self.slot(p));
        own[2 + STRETCHES] = vec4(a, b, slot_a, slot_b);
        own[3 + STRETCHES] = hole::place(track.at).extend(0.0);
        own
    }

    /// Worlds that are anywhere in sight, and what is not.
    fn hidden(&self) -> u32 {
        let places = (-10..=10).map(|i| self.track.weights(i as f32 * 21.0));
        let most = places.fold(Vec4::ZERO, Vec4::max);
        let gone = Kind::ALL.iter().filter(|k| most[**k as usize] < 0.01);
        gone.fold(0, |bits, kind| bits | 1 << kind.part())
    }
}

/// The moods of all worlds, each as far as it is here.
fn blend(here: &Here, weights: Vec4) -> (Mood, Vec3) {
    let mut sum = Mood {
        sun: Vec3::ZERO,
        way: Vec3::ZERO,
        beams: 0.0,
        sky: Vec3::ZERO,
        ground: Vec3::ZERO,
        fog: Fog {
            colour: Vec3::ZERO,
            density: 0.0,
            height: 0.0,
        },
        glow: Vec3::ZERO,
        spill: 0.0,
    };
    for kind in Kind::ALL {
        let much = weights[kind as usize];
        let mood = world(kind).mood(here);
        sum.sun += mood.sun * much;
        sum.way += mood.way.normalize() * mood.sun.max_element().max(0.01) * much;
        sum.beams += mood.beams * much;
        sum.sky += mood.sky * much;
        sum.ground += mood.ground * much;
        sum.fog.colour += mood.fog.colour * much;
        sum.fog.density += mood.fog.density * much;
        sum.fog.height += mood.fog.height * much;
        sum.glow += mood.glow * much;
        sum.spill += mood.spill * much;
    }
    let glow = sum.glow;
    (sum, glow)
}

impl Scene for Ride {
    fn shader(&self) -> Cow<'static, str> {
        [
            include_str!("../../shaders/ride.wgsl"),
            include_str!("../../shaders/city.wgsl"),
            include_str!("../../shaders/mine.wgsl"),
            include_str!("../../shaders/hole.wgsl"),
        ]
        .join("\n")
        .into()
    }

    fn props(&self) -> &Props {
        &self.props
    }

    fn step(&mut self, seconds: f32, sound: &Sound) -> Setting {
        self.track.go(&self.line, sound.swell, self.motion, seconds);
        self.time = (self.time + seconds) % 3600.0;
        self.lean += (self.leans_to - self.lean) * (1.0 - (-seconds * 4.0).exp());

        let track = &self.track;
        let here = Here {
            at: track.at,
            time: self.time,
            sound,
        };
        let (mood, glow) = blend(&here, track.weights(0.0));
        let halls = track.platforms.map(|p| p.map(|p| (p.at - track.at) as f32));
        let mut lamps = Vec::new();
        // In a station the hall is lit, not the track beside it.
        let in_hall = |x: f32| {
            halls
                .iter()
                .flatten()
                .any(|at| (x - at).abs() < platform::HALF)
        };
        let spill = if in_hall(0.0) { 0.0 } else { mood.spill };
        carriage::lamps(sound, glow, spill, &mut lamps);
        for x in halls.into_iter().flatten() {
            platform::lamps(x, sound.level, &mut lamps);
        }
        for kind in Kind::ALL {
            let weight = |x: f32| {
                if in_hall(x) {
                    0.0
                } else {
                    let much = track.weights(x)[kind as usize];
                    smoothstep(LAMPS_ON[0], LAMPS_ON[1], much)
                }
            };
            world(kind).lamps(&here, &weight, &mut lamps);
        }

        Setting {
            sun: Sun {
                way: mood.way.normalize_or(Vec3::Y),
                colour: mood.sun,
                beams: mood.beams,
                about: vec3(0.0, 0.0, -14.0),
                radius: 26.0,
            },
            sky: mood.sky,
            ground: mood.ground,
            fog: mood.fog,
            lamps,
            own: self.own(),
            hidden: self.hidden(),
            sparks: SPARKS,
            close: self.close(),
            exposure: 1.0,
            bloom: 0.07 + 0.03 * sound.low,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::track::Stop;
    use super::*;
    use crate::sound::Ear;

    #[test]
    fn a_world_mostly_gone_has_no_lamps() {
        let mut aboard = Vec::new();
        carriage::lamps(&Ear::default().sound, Vec3::ZERO, 0.0, &mut aboard);
        for kind in [Kind::City, Kind::Mine] {
            // The standing picture melts into the hole, which has no lamps of its own.
            let mut ride = Ride {
                motion: Motion::Reduced,
                ..Default::default()
            };
            ride.line.stops = vec![
                Stop { key: 0, kind },
                Stop {
                    key: 1,
                    kind: Kind::Hole,
                },
            ];
            ride.line.current = Some(0);
            ride.step(0.0, &Ear::default().sound);
            ride.line.current = Some(1);
            for _ in 0..200 {
                let setting = ride.step(1.0 / 60.0, &Ear::default().sound);
                let much = ride.track.weights(0.0)[kind as usize];
                if much >= 0.5 {
                    continue;
                }
                let lit = setting.lamps[aboard.len()..]
                    .iter()
                    .filter(|l| l.colour.max_element() > 1e-3)
                    .count();
                assert_eq!(lit, 0, "{kind:?} at weight {much}: {lit} lamps lit");
            }
        }
    }

    /// What `lamp` gives the nearest thing the window shows: nothing when it is far off to
    /// a side.
    fn in_view(lamp: &crate::light::Lamp) -> f32 {
        let far = ((lamp.at.x.abs() + 1.1 * lamp.at.z).max(0.0) / 1.47).min(lamp.reach);
        let edge = 1.0 - (far / lamp.reach).powi(4);
        lamp.colour.max_element() * edge * edge / (far * far + 4.0)
    }

    #[test]
    fn a_worlds_lamps_do_not_pop() {
        let sound = Ear::default().sound;
        for kind in [Kind::City, Kind::Mine] {
            // Brightness of every lamp by where it stands on the track, ridden past.
            let seen = |frame: i32| {
                let at = f64::from(frame) * 0.2;
                let here = Here {
                    at,
                    time: 0.0,
                    sound: &sound,
                };
                let mut lamps = Vec::new();
                world(kind).lamps(&here, &|_| 1.0, &mut lamps);
                let place = |l: &crate::light::Lamp| {
                    let along = (at + f64::from(l.at.x)).rem_euclid(f64::from(PERIOD));
                    let along = (along * 2.0).round() as i32 % (2 * PERIOD as i32);
                    (along, (l.at.y * 2.0).round() as i32)
                };
                lamps
                    .iter()
                    .map(|l| (place(l), (l.colour.max_element(), in_view(l))))
                    .collect::<std::collections::HashMap<_, _>>()
            };
            let mut before = seen(0);
            for frame in 1..600 {
                let now = seen(frame);
                for key in before.keys().chain(now.keys()) {
                    let [a, b] = [&before, &now].map(|l| l.get(key).copied().unwrap_or_default());
                    // A change that shows: of the lamp's power and in the window.
                    let power = (a.0 - b.0).abs() > 0.15 * a.0.max(b.0).max(10.0);
                    assert!(
                        !power || (a.1 - b.1).abs() < 0.15,
                        "{kind:?} frame {frame}: lamp {key:?} jumps from {a:?} to {b:?}"
                    );
                }
                before = now;
            }
        }
    }
}
