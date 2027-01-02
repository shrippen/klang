//! The worlds the train rides through. What a new one needs, `ARCHITECTURE.md` lists under
//! "Where new things go".

use crate::air::{Haze, Mist, Over};
use glam::Vec3;

use crate::light::Lamp;
use crate::props::Props;
use crate::sound::Sound;

/// The kinds, and `Kind::ALL` with every one of them.
macro_rules! kinds {
    ($($kind:ident),*) => {
        /// The numbers are the shader's.
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub enum Kind {
            $($kind),*
        }

        impl Kind {
            pub const ALL: [Kind; [$(Kind::$kind),*].len()] = [$(Kind::$kind),*];
        }
    };
}

kinds!(City, Mine, Hole, Coast);

/// The morning a coast shows: the song's, and the song's for as long as it plays.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Dawn {
    /// The sun just over the sea.
    #[default]
    Gold,
    /// Before sunrise, fog on the water.
    Pastel,
    /// A cool clear morning with high clouds.
    Clear,
}

impl Dawn {
    pub const COUNT: usize = 3;

    /// The shares of a place where this is all there is, by the mornings' numbers.
    pub fn only(self) -> Dawns {
        let mut only = Dawns::default();
        only[self as usize] = 1.0;
        only
    }
}

/// How much there is of each morning.
pub type Dawns = [f32; Dawn::COUNT];

/// How much there is of each world, by the kinds' numbers.
pub type Weights = [f32; Kind::ALL.len()];

impl Kind {
    /// The weights of a place where this is all there is.
    pub fn only(self) -> Weights {
        let mut only = Weights::default();
        only[self as usize] = 1.0;
        only
    }

    /// The group of props (`Group::part`) of this world.
    pub fn part(self) -> u32 {
        FIRST_PART + self as u32
    }
}

/// Parts before the worlds': the carriage, the track with its platforms.
pub const CARRIAGE: u32 = 0;
pub const TRACK: u32 = 1;
const FIRST_PART: u32 = 2;

/// Every world repeats after so many metres, and nothing of it is seen that far.
pub const PERIOD: f32 = 420.0;

/// Light of a world where the train is.
pub struct Mood {
    pub sun: Vec3,
    /// Towards the sun.
    pub way: Vec3,
    pub beams: f32,
    pub sky: Vec3,
    pub ground: Vec3,
    pub haze: Haze,
    /// Light of the world that falls into the carriage.
    pub glow: Vec3,
    /// How much of the carriage's own light reaches what passes by, 0..1: where it is dark
    /// outside, a flood from the viewer's side would flatten everything.
    pub spill: f32,
}

/// Where the train is when a world is asked for its light.
pub struct Here<'a> {
    pub at: f64,
    pub time: f32,
    pub sound: &'a Sound,
    /// How far a drop lights the world, 0..1.
    pub glory: f32,
    /// The mornings of the coasts at the train (`Track::dawns`).
    pub dawns: Dawns,
}

impl Here<'_> {
    /// Things of a world stand every `step` metres (which divides `PERIOD`), the first at
    /// `first`: where the `count` nearest are, seen from the train.
    pub fn every(&self, first: f32, step: f32, count: i32) -> impl Iterator<Item = f32> {
        let (step, first) = (f64::from(step), f64::from(first));
        let near = ((self.at - first) / step).round() as i64;
        let at = self.at;
        (0..i64::from(count)).map(move |i| {
            let n = near + i - i64::from(count) / 2;
            (n as f64 * step + first - at) as f32
        })
    }

    /// Metres along the track, within `PERIOD`, of what is seen `x` metres from the train.
    pub fn along(&self, x: f32) -> f32 {
        (self.at + f64::from(x)).rem_euclid(f64::from(PERIOD)) as f32
    }

    /// How far from the train what stands at `place` of the track is, the shorter way round.
    pub fn nearest(&self, place: f32) -> f32 {
        let period = f64::from(PERIOD);
        let x = f64::from(place) - self.at;
        ((x / period + 0.5).rem_euclid(1.0) * period - period * 0.5) as f32
    }

    /// Which of the lamps in a row take their turn on this beat: every second one, the
    /// others on the next. So a hit moves the light about and in sum hardly changes it.
    /// `takes_turn` of `ride.wgsl` picks the same ones.
    pub fn takes_turn(&self, place: f32) -> bool {
        (place + self.sound.count.round()).rem_euclid(2.0) < 1.0
    }
}

pub trait World {
    fn props(&self, props: &mut Props);

    fn mood(&self, here: &Here) -> Mood;

    /// Adds its lamps; `weight` tells how bright they may be at a place, 0..1.
    fn lamps(&self, here: &Here, weight: &dyn Fn(f32) -> f32, lamps: &mut Vec<Lamp>);

    /// What hangs in its air where it is all there is; none: clear.
    fn mists(&self) -> Vec<Mist> {
        Vec::new()
    }
}

/// A level layer of a world's mist, white until told otherwise.
pub fn layer(low: f32, high: f32, density: f32, ragged: f32, billow: f32) -> Mist {
    Mist {
        over: Over::World,
        low,
        high,
        density,
        ragged,
        billow,
        colour: Vec3::ONE,
        reach: 0.0,
    }
}
