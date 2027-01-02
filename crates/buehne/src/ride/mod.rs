//! The train ride: one track through all worlds, seen out of a carriage window. A stop is a
//! song of the queue, its world the song's.
//!
//! ```text
//!  Line (queue, time left) ─► Track (where, which worlds) ─┐
//!  Sound ──────────────────► worlds, carriage, platform ───┴─► Setting ─► Stage
//! ```

pub mod alps;
mod build;
mod carriage;
mod city;
pub mod coast;
mod hole;
mod mine;
mod platform;
mod shader;
pub mod track;
pub mod world;

use std::borrow::Cow;
use std::f32::consts::TAU;
use std::sync::LazyLock;

use glam::{EulerRot, Quat, Vec2, Vec3, Vec4, dvec3, vec3, vec4};

use crate::air::{Air, Haze, Mist};
use crate::light::{Sun, smoothstep};
use crate::props::Props;
use crate::scene::{OWN, Scene, Setting, Water};
use crate::sound::{self, Sound};
use crate::view::{Lens, View};
use shader::LAYOUT;
use track::{Line, Motion, Platform, Track};
use world::{Here, Kind, Mood, PERIOD, Weights, World};

/// Metres to each side of the train in which a world counts as there.
const SIGHT: f32 = 210.0;
/// Picture ids: below `SIGNS` the platforms' signs, then the song's cover.
const SIGNS: usize = 2;
/// Place and time are told to the shader within these bounds, where f32 is still fine.
/// Whole rounds of PERIOD, and whole ones of the cars (8 and 9.5 m/s).
const WAY: f64 = 2100.0;
const TURN: f32 = 3360.0;
/// Metres the eyes of a seated rider are above the middle of the window.
const EYE_HIGH: f32 = 0.04;
pub const COVER: u32 = SIGNS as u32;
/// A world's lamps come on between these weights of their place: they are out before it
/// stops looking like their world.
const LAMPS_ON: [f32; 2] = [0.6, 0.95];
/// Sparks near the window.
const SPARKS: u32 = 2600;
/// A drop fades in the ear within a second; a world stays wide and bright for longer. It
/// lights up softly (no flash) and goes out over seconds. Seconds to two thirds of the way.
const GLORY_UP: f32 = 0.25;
const GLORY_DOWN: f32 = 2.5;
/// The light of a drop is full while the drop is still this much below its start.
const GLORY_GAIN: f32 = 1.6;
/// Metres to which the air is lit (`Scene::air`): out to the lighthouse.
const AIR: f32 = 400.0;
/// A world's mists come in from this weight of it to that.
const MISTS_ON: [f32; 2] = [0.6, 1.0];
/// Metres a second the air moves.
const DRAUGHT: f32 = 0.5;
/// The colour a world takes from a sad or a happy song ...
const COOL: Vec3 = vec3(0.84, 0.97, 1.2);
const WARM: Vec3 = vec3(1.16, 1.0, 0.8);
/// ... and how much dimmer a thin one is than a full one.
const FULLNESS: f32 = 0.34;

pub struct Ride {
    pub line: Line,
    pub motion: Motion,
    track: Track,
    time: f32,
    /// How far a drop lights the world, 0..1.
    glory: f32,
    /// Metres the wind has carried the mists; it stands with the picture.
    wind: f64,
    /// Where the passenger leans, -0.5..0.5 to each side, and where to.
    lean: Vec2,
    pub leans_to: Vec2,
    /// Whose name hangs on which sign.
    signs: [Option<i32>; SIGNS],
}

/// The carriage, the platforms and all worlds: the ride's things, which only its shader
/// moves. Built once for all rides: a stage made for one holds the things of every other.
static BUILT: LazyLock<Props> = LazyLock::new(|| {
    let mut props = Props::default();
    carriage::props(&mut props);
    platform::props(&mut props);
    for kind in Kind::ALL {
        world(kind).props(&mut props);
    }
    props
});

fn world(kind: Kind) -> &'static dyn World {
    match kind {
        Kind::City => &city::City,
        Kind::Mine => &mine::Mine,
        Kind::Hole => &hole::Hole,
        Kind::Coast => &coast::Coast,
    }
}

impl Default for Ride {
    fn default() -> Self {
        Self {
            line: Line::default(),
            motion: Motion::Full,
            track: Track::default(),
            time: 0.0,
            glory: 0.0,
            wind: 0.0,
            lean: Vec2::ZERO,
            leans_to: Vec2::ZERO,
            signs: [None; SIGNS],
        }
    }
}

impl Ride {
    /// The passenger's view out of a picture `aspect` as wide as high.
    pub fn view(&self, aspect: f32) -> View {
        // The whole window is seen, or as many of them as fit beside each other.
        let half = (1.12_f32).max(1.95 / aspect);
        let shake = (self.track.speed.abs() / 14.0).min(1.5);
        let jolt = (self.swing(9.3) * 0.0014 + self.swing(5.1) * 0.0018) * shake;
        View {
            at: vec3(self.lean.x * 0.55, EYE_HIGH - self.lean.y * 0.2 + jolt, 0.0),
            turned: Quat::from_euler(
                EulerRot::YXZ,
                -self.lean.x * 0.2,
                -0.045 - self.lean.y * 0.1,
                jolt * 0.5,
            ),
            lens: Lens::even(2.0 * (half / -carriage::WALL).atan(), aspect),
        }
    }

    /// What swings by about `pace` a second: whole swings in TURN.
    fn swing(&self, pace: f32) -> f32 {
        let rounds = (pace * TURN / TAU).round() / TURN;
        ((self.time * rounds).fract() * TAU).sin()
    }

    /// Where a headset sits (`View::carry`): level, and neither shaken nor leaning as
    /// `view` is, for nothing but the head moves the eyes there. The lens is the head's.
    pub fn seat() -> View {
        View {
            at: Vec3::Y * EYE_HIGH,
            turned: Quat::IDENTITY,
            lens: Lens::even(1.0, 1.0),
        }
    }

    /// The songs whose platforms are on the track.
    pub fn platforms(&self) -> [Option<i32>; SIGNS] {
        self.track.platforms().map(|p| p.map(|p| p.key))
    }

    /// The name of song `key` is to hang on a platform's sign: the picture's id, once.
    pub fn sign_wanted(&mut self) -> Option<(u32, i32)> {
        let up = self.platforms();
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

    /// Goes on to how far `drop` lights the world.
    fn light_up(&mut self, drop: f32, seconds: f32) {
        let to = (drop * GLORY_GAIN).min(1.0);
        let pace = if to > self.glory {
            GLORY_UP
        } else {
            GLORY_DOWN
        };
        self.glory += (to - self.glory) * (1.0 - (-seconds / pace).exp());
    }

    fn own(&self, tint: Vec3) -> [Vec4; OWN] {
        let track = &self.track;
        let mut own = [Vec4::ZERO; OWN];
        let along = |every: f64| track.at.rem_euclid(every) as f32;
        own[0] = vec4(along(f64::from(PERIOD)), along(WAY), track.speed, self.time);
        own[1] = track.borders();
        LAYOUT.tell_mixes(&mut own, &track.mixes());
        let [(a, slot_a), (b, slot_b)] = track.platforms().map(|p| self.slot(p));
        own[LAYOUT.platforms] = vec4(a, b, slot_a, slot_b);
        own[LAYOUT.hole] = hole::place(track.at).extend(0.0);
        let moves = if self.motion == Motion::Full {
            1.0
        } else {
            0.0
        };
        own[LAYOUT.song] = vec4(moves, self.glory, 0.0, 0.0);
        own[LAYOUT.tint] = tint.extend(0.0);
        own[LAYOUT.dawn] = Vec3::from(track.dawns(0.0)).extend(0.0);
        own
    }

    /// What hangs in the air: the worlds' mists, outside the carriage.
    fn air(&self, sound: &Sound) -> Air {
        // Each world's by how much of it is here: mist comes and goes by its density.
        let here = self.track.weights(0.0);
        let mut mists = Vec::new();
        for kind in Kind::ALL {
            // Only where the world has the upper hand: a sheet of it over another world's
            // open sky would show its edge.
            let much = smoothstep(MISTS_ON[0], MISTS_ON[1], here[kind as usize]);
            if much <= 0.0 {
                continue;
            }
            // A little thicker as the music swells, slowly.
            let dense = much * (0.85 + 0.3 * sound.swell);
            mists.extend(world(kind).mists().into_iter().map(|m| Mist {
                density: m.density * dense,
                ..m
            }));
        }
        Air {
            haze: Haze::default(),
            mists,
            origin: dvec3(self.track.at, 0.0, 0.0),
            drift: dvec3(1.0, 0.0, 0.25) * self.wind,
            indoors: vec4(0.0, 0.0, 1.0, -carriage::WALL),
        }
    }

    /// Worlds that are anywhere in sight, and what is not.
    fn hidden(&self) -> u32 {
        let places = (-10..=10).map(|i| self.track.weights(i as f32 * SIGHT / 10.0));
        let most = places.fold(Weights::default(), |most, here| {
            std::array::from_fn(|i| most[i].max(here[i]))
        });
        let gone = Kind::ALL.iter().filter(|k| most[**k as usize] < 0.01);
        gone.fold(0, |bits, kind| bits | 1 << kind.part())
    }
}

/// What the song's mood does to the colour of every world: warm or cool, full or thin.
fn tint(mood: sound::Mood) -> Vec3 {
    COOL.lerp(WARM, mood.valence) * (1.0 + (mood.energy - 0.5) * FULLNESS)
}

fn tinted(haze: Haze, tint: Vec3) -> Haze {
    Haze {
        colour: haze.colour * tint,
        ..haze
    }
}

/// The moods of all worlds, each as far as it is here.
fn blend(here: &Here, weights: Weights) -> (Mood, Vec3) {
    let mut sum = Mood {
        sun: Vec3::ZERO,
        way: Vec3::ZERO,
        beams: 0.0,
        sky: Vec3::ZERO,
        ground: Vec3::ZERO,
        haze: Haze {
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
        sum.haze.colour += mood.haze.colour * much;
        sum.haze.density += mood.haze.density * much;
        sum.haze.height += mood.haze.height * much;
        sum.glow += mood.glow * much;
        sum.spill += mood.spill * much;
    }
    let glow = sum.glow;
    (sum, glow)
}

impl Scene for Ride {
    fn shader(&self) -> Cow<'static, str> {
        shader::source(&Kind::ALL.map(shader::part)).into()
    }

    fn props(&self) -> &Props {
        &BUILT
    }

    fn air(&self) -> f32 {
        AIR
    }

    fn waters(&self) -> &[Water] {
        static SEA: LazyLock<[Water; 1]> = LazyLock::new(coast::sea);
        &*SEA
    }

    fn step(&mut self, seconds: f32, sound: &Sound) -> Setting {
        let seconds = sound::sane(seconds);
        self.track.go(&self.line, sound.swell, self.motion, seconds);
        self.time = (self.time + seconds) % TURN;
        if self.motion == Motion::Full {
            self.wind += f64::from(seconds * DRAUGHT);
        }
        self.lean += (self.leans_to - self.lean) * (1.0 - (-seconds * 4.0).exp());
        self.light_up(sound.drop, seconds);

        let track = &self.track;
        let here = Here {
            at: track.at,
            time: self.time,
            sound,
            glory: self.glory,
            dawns: track.dawns(0.0),
        };
        let (mood, glow) = blend(&here, track.weights(0.0));
        let tint = tint(sound.mood);
        let halls = track
            .platforms()
            .map(|p| p.map(|p| (p.at - track.at) as f32));
        let mut lamps = Vec::new();
        // In a station the hall is lit, not the track beside it.
        let in_hall = |x: f32| {
            halls
                .iter()
                .flatten()
                .any(|at| (x - at).abs() < platform::HALF)
        };
        let spill = if in_hall(0.0) { 0.0 } else { mood.spill };
        carriage::lamps(sound, self.glory, glow * tint, spill, &mut lamps);
        for x in halls.into_iter().flatten() {
            platform::lamps(x, sound.level, &mut lamps);
        }
        let outside = lamps.len();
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
        for lamp in &mut lamps[outside..] {
            lamp.colour *= tint;
        }

        // Against the low sun: developed darker, spilling less.
        let coast = track.weights(0.0)[Kind::Coast as usize];
        Setting {
            sun: Sun {
                way: mood.way.normalize_or(Vec3::Y),
                colour: mood.sun * tint,
                beams: mood.beams,
                about: vec3(0.0, 0.0, -14.0),
                radius: 26.0,
            },
            sky: mood.sky * tint,
            ground: mood.ground * tint,
            lamps,
            own: self.own(tint),
            hidden: self.hidden(),
            // The sea is the coast's alone: nowhere else is it looked for.
            dry: self.hidden() >> Kind::Coast.part() & 1,
            sparks: SPARKS,
            close: self.close(),
            exposure: 1.0 - 0.16 * coast,
            bloom: (0.075 + 0.015 * sound.low) * (1.0 - 0.55 * coast),
            air: Air {
                haze: tinted(mood.haze, tint),
                ..self.air(sound)
            },
        }
    }
}

#[cfg(test)]
mod mist_test;
#[cfg(test)]
mod tests {
    use super::track::Stop;
    use super::*;
    use crate::sound::Ear;

    #[test]
    fn a_world_mostly_gone_has_no_lamps() {
        let mut aboard = Vec::new();
        carriage::lamps(&Ear::default().sound, 0.0, Vec3::ZERO, 0.0, &mut aboard);
        for kind in [Kind::City, Kind::Mine] {
            // The standing picture melts into the hole, which has no lamps of its own.
            let mut ride = Ride {
                motion: Motion::Reduced,
                ..Default::default()
            };
            ride.line.stops = vec![
                Stop {
                    key: 0,
                    kind,
                    dawn: Default::default(),
                },
                Stop {
                    key: 1,
                    kind: Kind::Hole,
                    dawn: Default::default(),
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

    #[test]
    fn a_broken_step_does_not_stay() {
        let sound = Ear::default().sound;
        let stop = Stop {
            key: 0,
            kind: Kind::City,
            dawn: Default::default(),
        };
        let line = Line {
            stops: vec![stop],
            current: Some(0),
            running: true,
            ..Default::default()
        };
        let mut ride = Ride {
            line,
            ..Default::default()
        };
        for seconds in [1.0, f32::NAN, f32::INFINITY, -5.0, 1.0] {
            let own = ride.step(seconds, &sound).own;
            assert!(
                own.iter().all(|v| v.is_finite()) && own[0].w >= 0.0,
                "after a step of {seconds} s: {}",
                own[0]
            );
        }
        let (at, time) = (ride.track.at, ride.time);
        ride.step(1.0, &sound);
        assert!(ride.track.at > at && ride.time > time, "it stands");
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
                    glory: 0.0,
                    dawns: Default::default(),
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
