//! The way of the train, made from a song's course and laid behind the way of the song
//! before. Pure: no land, no clock, no files.
//!
//! ```text
//!  Course ─► hear ─► script ─► pace ─► turns ─► lay ─► Leg: at(t), posts, events, end
//!            how     sections  speed,  heading  integrated            │
//!            full    and what  slope   by piece  over time            └─► plan() of the next
//!                    happens
//! ```
//!
//! The way never crosses itself, by construction: all legs share one `axis`, the heading
//! never leaves it by more than `SWING`, so every metre travelled brings the train forward:
//!
//! ```text
//!          SWING ╲   ╱‾╲      ╱‾‾╲
//!   axis ─────────╲─╱───╲────╱────╲────►   two points `NEAR` apart along the way are
//!                  ‾     ╲__╱      ╲__     at least NEAR · cos(SWING) apart on the map
//! ```

use glam::DVec3;

mod curve;
mod hear;
mod lay;
mod pace;
mod script;
#[cfg(test)]
pub(crate) mod tests;
mod turns;

use curve::{Rng, sample, smooth_step};
/// The land before any song's, and beyond a way's ends.
pub(crate) use script::CALM;

/// Values of a `Course`'s loudness in one second.
pub const LOUD_RATE: f64 = 10.0;
/// Samples of a leg in one second.
const RATE: f64 = 20.0;
const STEP: f64 = 1.0 / RATE;
/// Metres along the way between two posts.
pub const POST_APART: f64 = 2.0;
/// The most the heading leaves the axis, either way.
const SWING: f64 = 72.0 * std::f64::consts::PI / 180.0;
/// Points farther apart than this along the way never come nearer than `APART` on the map.
#[cfg(test)]
const NEAR: f64 = 650.0;
#[cfg(test)]
const APART: f64 = 200.0;
/// Seconds over which the land's shape goes over from the last leg's.
const SEAM: f64 = 4.0;

/// What is known of a song.
#[derive(Clone, Debug, Default)]
pub struct Course {
    /// `LOUD_RATE` values a second: linear level, 0..1.
    pub loud: Vec<f32>,
    /// Where the bars begin, in seconds. May be empty.
    pub bars: Vec<f64>,
    /// 0 (calm) to 1 (as wild as the ride gets).
    pub energy: f32,
}

/// The shape of the land along the way.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Form {
    /// How deep it falls on the left, metres.
    pub deep: f32,
    /// How far off the wall on the left stands.
    pub away: f32,
    /// How high it is.
    pub wall: f32,
    /// How the land rises on the right; below 0 it falls.
    pub rise: f32,
    /// 0..1.
    pub woods: f32,
}

impl Form {
    const fn new(deep: f32, away: f32, wall: f32, rise: f32, woods: f32) -> Self {
        Self {
            deep,
            away,
            wall,
            rise,
            woods,
        }
    }

    fn list(self) -> [f32; 5] {
        [self.deep, self.away, self.wall, self.rise, self.woods]
    }

    fn of([deep, away, wall, rise, woods]: [f32; 5]) -> Self {
        Self::new(deep, away, wall, rise, woods)
    }

    fn toward(self, other: Self, share: f32) -> Self {
        let (a, b) = (self.list(), other.list());
        Self::of(std::array::from_fn(|i| a[i] + (b[i] - a[i]) * share))
    }
}

/// Where a leg ends and the next one begins. The slope is level there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct End {
    pub at: DVec3,
    /// The direction all legs of one ride travel towards.
    pub axis: f64,
    pub heading: f64,
    /// Metres a second.
    pub speed: f64,
    /// Metres travelled since the ride began.
    pub odo: f64,
    pub form: Form,
}

impl End {
    /// A ride that has not begun: at rest at the origin, headed along `axis`.
    pub fn start(axis: f64) -> Self {
        Self {
            at: DVec3::ZERO,
            axis,
            heading: axis,
            speed: 0.0,
            odo: 0.0,
            form: CALM,
        }
    }
}

/// Where the train is at one moment. x and z are the map (heading 0 is +x, a quarter turn is
/// +z, to the right), y is up.
#[derive(Clone, Copy, Debug)]
pub struct Moment {
    pub at: DVec3,
    /// Radians, grows to the right; not wrapped.
    pub heading: f32,
    /// Radians, above 0 uphill.
    pub pitch: f32,
    /// Radians, above 0 leans right.
    pub bank: f32,
    /// Metres a second over the map.
    pub speed: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct Post {
    pub at: DVec3,
    pub heading: f32,
    /// Seconds into the leg.
    pub t: f32,
    pub form: Form,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Gorge,
    /// The great turn to the left around a place. `nth` counts them within the song.
    Turn {
        centre: DVec3,
        radius: f32,
        nth: u32,
    },
    Plateau,
    /// The train flies; nothing lies under it.
    Leap,
    Lookout,
    /// Ends in the open.
    Tunnel,
    Bridge,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Event {
    pub kind: Kind,
    /// Seconds into the leg.
    pub from: f64,
    pub to: f64,
}

/// The way of one song.
#[derive(Clone, Debug)]
pub struct Leg {
    at: Vec<DVec3>,
    heading: Vec<f64>,
    pitch: Vec<f64>,
    bank: Vec<f64>,
    speed: Vec<f64>,
    seconds: f64,
    posts: Vec<Post>,
    events: Vec<Event>,
    end: End,
}

impl Leg {
    pub fn seconds(&self) -> f64 {
        self.seconds
    }

    /// The train `t` seconds into the song; before and after it, at the ends.
    pub fn at(&self, t: f64) -> Moment {
        let x = (t.clamp(0.0, self.seconds)) * RATE;
        let part = |list: &[f64]| sample(list, x) as f32;
        Moment {
            at: sample(&self.at, x),
            heading: part(&self.heading),
            pitch: part(&self.pitch),
            bank: part(&self.bank),
            speed: part(&self.speed),
        }
    }

    pub fn posts(&self) -> &[Post] {
        &self.posts
    }

    pub fn events(&self) -> &[Event] {
        &self.events
    }

    pub fn end(&self) -> End {
        self.end
    }
}

/// The way of `course` from `from` on. The same input and seed give the same way.
pub fn plan(course: &Course, from: &End, seed: u64) -> Leg {
    let mut rng = Rng::new(seed);
    let energy = f64::from(course.energy.clamp(0.0, 1.0));
    let heard = hear::hear(course);
    let script = script::write(course, &heard, energy, &mut rng);
    let pace = pace::pace(&heard, &script, energy, from);
    let turns = turns::turns(&script, &pace, energy, from, &mut rng);
    lay::lay(&script, &pace, &turns, energy, from)
}

/// 0 before `from`, 1 after `to`, without a kink.
fn fade(from: f64, to: f64, t: f64) -> f64 {
    smooth_step((t - from) / (to - from))
}
