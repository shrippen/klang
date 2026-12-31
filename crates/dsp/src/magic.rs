//! Klangzauber: fixed sounds with one amount from 0 (untouched, bit for bit) to 1.
//!
//! ```text
//!  stereo ─▶ colour ─▶ clipper ─▶ width ─┬─▶ direct ──────────┬─▶ make-up ─▶ out
//!            (EQ gains × amount)         └─▶ reverb ─▶ wet ───┘
//! ```
//! Colour, clipper and width act on the direct sound itself, at a strength that grows with
//! the amount: no coloured copy is mixed beside the dry one, so nothing cancels in between.
//! Only the reverb is added, late and unlike the direct sound. Meant to sit before the
//! limiter; no delay of its own, no allocation while processing. The make-up follows the
//! loudness of what goes in (see `level`).

mod level;
mod recipes;
mod reverb;
#[cfg(test)]
mod tests;

pub use recipes::Variant;

use crate::biquad::{Biquad, design};
use crate::db;
use crate::util::Glide;
use crate::width::Width;
use level::Level;
use recipes::Recipe;
use reverb::Reverb;

/// How long a turned control or another variant takes to arrive.
const GLIDE_SECONDS: f32 = 0.05;
/// How long the reverb fades out before it takes another room.
const SWAP_SECONDS: f32 = 0.03;
/// From this amount on the make-up counts in full; below, it fades out to nothing.
const FULL_MAKE_UP: f32 = 0.125;
/// Output below this counts as silence (-80 dB).
const SILENCE: f32 = 1e-4;
/// This long silent and nothing rings any more: longer than any pre-delay and the gap
/// between two echoes.
const REST_SECONDS: f32 = 0.2;
/// Steepness of the soft clipper: a full-scale sample comes out at about half.
const CLIP: f32 = 2.0;
/// The largest sample taken in (+24 dBFS): a broken file's huge value would overflow the
/// loudness measure for good.
const MOST_INPUT: f32 = 16.0;

pub struct Magic {
    rate: u32,
    variant: Variant,
    /// The variant of the room the reverb is in.
    room: Variant,
    amount: f32,
    bands: [Biquad<2>; 4],
    width: Width,
    drive: Glide,
    direct: Glide,
    wet: Glide,
    level: Level,
    /// How much of the make-up counts.
    makeup: Glide,
    /// 1, or on its way to 0 while another room is waiting.
    gate: Glide,
    reverb: Reverb,
    /// Nothing to do and nothing ringing.
    off: bool,
    /// Frames of silent output in a row.
    silent: usize,
}

/// What the amount makes of a recipe.
struct Levels {
    width: f32,
    drive: f32,
    direct: f32,
    wet: f32,
    makeup: f32,
}

impl Levels {
    fn new(recipe: &Recipe, amount: f32) -> Levels {
        Levels {
            width: 1.0 + amount * (recipe.width - 1.0),
            drive: amount * recipe.drive,
            direct: db(amount * recipe.direct_db),
            wet: amount * db(recipe.wet_db),
            makeup: (amount / FULL_MAKE_UP).min(1.0),
        }
    }
}

impl Magic {
    /// Starts at `variant` and `amount`, without a glide.
    pub fn new(rate: u32, variant: Variant, amount: f32) -> Magic {
        let mut magic = Magic {
            rate,
            variant,
            room: variant,
            amount: 0.0,
            bands: std::array::from_fn(|_| Biquad::new()),
            width: Width::new(rate, 1.0),
            drive: Glide::new(0.0),
            direct: Glide::new(1.0),
            wet: Glide::new(0.0),
            level: Level::new(rate),
            makeup: Glide::new(0.0),
            gate: Glide::new(1.0),
            reverb: Reverb::new(rate),
            off: true,
            silent: usize::MAX,
        };
        magic.reverb.load(&variant.recipe().room);
        magic.aim(variant, amount, 0);
        magic
    }

    /// Glides to `variant` at `amount` (0..1) while playing; nothing clicks.
    pub fn set(&mut self, variant: Variant, amount: f32) {
        self.aim(variant, amount, (self.rate as f32 * GLIDE_SECONDS) as usize);
    }

    fn aim(&mut self, variant: Variant, amount: f32, frames: usize) {
        let amount = if amount.is_finite() {
            amount.clamp(0.0, 1.0)
        } else {
            0.0
        };
        if variant == self.variant && amount == self.amount {
            return;
        }
        // The make-up of one sound is wrong for another.
        if variant != self.variant {
            self.level.renew();
        }
        self.variant = variant;
        self.amount = amount;
        // Off, nothing rings: another room is taken at once.
        if self.off && self.room != variant {
            self.room = variant;
            self.reverb.load(&variant.recipe().room);
        }
        self.off = self.off && amount == 0.0;
        if self.off {
            return;
        }

        let recipe = variant.recipe();
        for (filter, band) in self.bands.iter_mut().zip(&recipe.bands) {
            let gain = amount * band.gain_db;
            filter.set(design(band.kind, self.rate, band.hz, gain, band.q), frames);
        }
        let levels = Levels::new(recipe, amount);
        match frames {
            0 => self.width = Width::new(self.rate, levels.width),
            _ => self.width.set(levels.width),
        }
        self.drive.set(levels.drive, frames);
        self.direct.set(levels.direct, frames);
        self.wet.set(levels.wet, frames);
        self.makeup.set(levels.makeup, frames);
    }

    /// Whether something is heard of it: the music through it, or its tail after.
    pub fn rings(&self) -> bool {
        !self.off && self.silent < (self.rate as f32 * REST_SECONDS) as usize
    }

    /// Processes interleaved stereo frames in place.
    pub fn process(&mut self, stereo: &mut [f32]) {
        if self.off {
            return;
        }
        self.swap_room();
        for frame in stereo.as_chunks_mut::<2>().0 {
            self.tick(frame);
        }
        self.rest();
    }

    /// Takes the wished room as soon as the old one has faded.
    fn swap_room(&mut self) {
        let frames = (self.rate as f32 * SWAP_SECONDS) as usize;
        if self.room == self.variant {
            self.gate.set(1.0, frames);
            return;
        }
        if self.gate.settled() && self.gate.value() == 0.0 {
            self.room = self.variant;
            self.reverb.load(&self.room.recipe().room);
            self.gate.set(1.0, frames);
            return;
        }
        self.gate.set(0.0, frames);
    }

    fn tick(&mut self, frame: &mut [f32; 2]) {
        // A sample that is no number would stay in the filters and the reverb for good.
        let dry = frame.map(|s| match s.is_finite() {
            true => s.clamp(-MOST_INPUT, MOST_INPUT),
            false => 0.0,
        });
        let mut x = dry;
        for filter in &mut self.bands {
            x = filter.tick(x);
            filter.flush();
        }
        self.clip(&mut x);
        self.width.process(&mut x);

        let tail = self.reverb.tick(x);
        let (direct, wet) = (self.direct.next(), self.wet.next() * self.gate.next());
        let out = [0, 1].map(|c| x[c] * direct + tail[c] * wet);
        let gain = self.level.tick(dry, out);
        let gain = 1.0 + self.makeup.next() * (gain - 1.0);
        *frame = out.map(|s| s * gain);
        self.silent = match frame.iter().any(|s| s.abs() > SILENCE) {
            true => 0,
            false => self.silent.saturating_add(1),
        };
    }

    /// The soft clipper's share: warmer, the loud parts rounded.
    fn clip(&mut self, x: &mut [f32; 2]) {
        let drive = self.drive.next();
        if drive == 0.0 {
            return;
        }
        for sample in x {
            *sample += drive * ((CLIP * *sample).tanh() / CLIP - *sample);
        }
    }

    /// Turned down and arrived: forgets the tail, so the next start is clean.
    fn rest(&mut self) {
        let glides = [&self.drive, &self.direct, &self.wet, &self.makeup];
        if self.amount != 0.0 || !glides.iter().all(|g| g.settled()) {
            return;
        }
        if !self.bands.iter().all(Biquad::idle) {
            return;
        }
        self.off = true;
        self.reverb.clear();
        self.level.reset();
        self.gate.set(1.0, 0);
        self.silent = usize::MAX;
    }
}
