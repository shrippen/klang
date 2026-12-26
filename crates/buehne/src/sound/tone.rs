//! The colour of the sound now, and the mood of the whole song.

use super::{BANDS, follow};

/// Decibels of a band's whole way (0..1), as the player measures them.
const BAND_DB: f32 = 70.0;
/// Below this nothing is heard and there is no colour.
const HEARD: f32 = 0.02;
/// Over how long the colour is taken and how fast the mood moves, in s.
const COLOUR: f32 = 0.8;
/// With less sound than this over that time, the colour fades.
const WEIGHT_LEAST: f32 = 0.005;
const GLIDE: f32 = 3.0;
const MIDDLE: f32 = 0.5;

/// The mood of a song, 0..1 each, as whoever knows the song says it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mood {
    pub energy: f32,
    /// Warmth: dark and sad to bright and happy.
    pub valence: f32,
    /// Slow to fast.
    pub tempo: f32,
}

impl Default for Mood {
    fn default() -> Self {
        Self {
            energy: MIDDLE,
            valence: MIDDLE,
            tempo: MIDDLE,
        }
    }
}

impl Mood {
    /// Out of range or unknown becomes what can be shown.
    pub(super) fn cleaned(self) -> Self {
        let clean = |v: f32| {
            if v.is_finite() {
                v.clamp(0.0, 1.0)
            } else {
                MIDDLE
            }
        };
        Self {
            energy: clean(self.energy),
            valence: clean(self.valence),
            tempo: clean(self.tempo),
        }
    }

    pub(super) fn glide(&mut self, to: Self, seconds: f32) {
        follow(&mut self.energy, to.energy, seconds, GLIDE, GLIDE);
        follow(&mut self.valence, to.valence, seconds, GLIDE, GLIDE);
        follow(&mut self.tempo, to.tempo, seconds, GLIDE, GLIDE);
    }
}

/// Where the weight of the spectrum lies (0 lows, 1 highs), and how even it is: single tones
/// stand out (0), a hiss fills all bands alike (1). A short gap holds them; silence fades both.
/// Each moment counts by how loud it is, so the gaps and tails between hits say little.
#[derive(Default)]
pub(super) struct Colour {
    weight: f32,
    centre: f32,
    flat: f32,
}

impl Colour {
    pub(super) fn hear(
        &mut self,
        bands: &[f32; BANDS],
        seconds: f32,
        bright: &mut f32,
        rough: &mut f32,
    ) {
        let loudest = bands.iter().copied().fold(0.0, f32::max);
        let (weight, (centre, flat)) = if loudest > HEARD {
            (loudest * loudest, measure(bands))
        } else {
            (0.0, (0.0, 0.0))
        };
        follow(&mut self.weight, weight, seconds, COLOUR, COLOUR);
        follow(&mut self.centre, weight * centre, seconds, COLOUR, COLOUR);
        follow(&mut self.flat, weight * flat, seconds, COLOUR, COLOUR);

        let all = self.weight.max(WEIGHT_LEAST);
        *bright = (self.centre / all).clamp(0.0, 1.0);
        *rough = (self.flat / all).clamp(0.0, 1.0);
    }
}

/// Where the weight of `bands` lies (0 lows, 1 highs), and how even they are: single tones
/// stand out (0), a hiss fills all bands alike (1).
fn measure(bands: &[f32; BANDS]) -> (f32, f32) {
    let (mut weight, mut moment, mut logs, mut sum) = (0.0, 0.0, 0.0, 0.0);
    let nepers = BAND_DB / 20.0 * std::f32::consts::LN_10;
    for (i, band) in bands.iter().enumerate() {
        weight += band * band;
        moment += band * band * i as f32;
        let log = (band - 1.0) * nepers;
        logs += log;
        sum += log.exp();
    }

    let count = BANDS as f32;
    let centre = moment / weight / (count - 1.0);
    let flat = (logs / count).exp() / (sum / count);
    (centre.clamp(0.0, 1.0), flat.clamp(0.0, 1.0))
}
