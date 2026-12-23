//! Onsets: a band that rises against its own recent past is being struck.
//!
//! ```text
//!  band ──► minus what it was a moment ago ──► mean over low / mid / high = rise
//!  rise above the usual rise of late? ──► onset jumps up, then fades
//! ```
//!
//! The bands are decibels, so a rise is the same in a quiet song as in a loud one.

use super::{BANDS, follow};

/// Low (below about 180 Hz), mid, high (above about 2 kHz), as bands of the spectrum.
pub(super) const RANGES: [std::ops::Range<usize>; 3] = [0..9, 9..22, 22..BANDS];
/// How fast what a band was "a moment ago" follows it, up and down, in s.
const PAST: (f32, f32) = (0.06, 0.1);
/// Over how long the usual rise is taken, in s.
const USUAL: f32 = 1.0;
/// A rise counts from this much (about 3 dB over a whole range) ...
const LEAST: f32 = 0.045;
/// ... and from this many times the usual rise.
const ABOVE_USUAL: f32 = 2.0;
/// The strongest rise of late fades over this long, in s.
const STRONGEST_FADES: f32 = 4.0;
/// The weakest onset that counts.
const WEAKEST: f32 = 0.5;
/// How an onset fades, in s.
const FADE: f32 = 0.12;

pub(super) struct Onsets {
    past: [f32; BANDS],
    usual: [f32; 3],
    strongest: [f32; 3],
}

impl Default for Onsets {
    fn default() -> Self {
        Self {
            past: [0.0; BANDS],
            usual: [0.0; 3],
            strongest: [LEAST; 3],
        }
    }
}

impl Onsets {
    /// Sets `onsets` (low, mid, high) by the `bands` heard `seconds` after the last.
    pub(super) fn hear(&mut self, bands: &[f32; BANDS], seconds: f32, onsets: &mut [f32; 3]) {
        for (i, range) in RANGES.into_iter().enumerate() {
            let count = range.len() as f32;
            let rise: f32 = range.map(|b| (bands[b] - self.past[b]).max(0.0)).sum();
            let rise = rise / count;

            let faded = self.strongest[i] * (-seconds / STRONGEST_FADES).exp();
            self.strongest[i] = rise.max(faded).max(LEAST);
            onsets[i] *= (-seconds / FADE).exp();
            if rise > LEAST.max(self.usual[i] * ABOVE_USUAL) {
                let much = (rise / self.strongest[i]).clamp(WEAKEST, 1.0);
                onsets[i] = onsets[i].max(much);
            }
            follow(&mut self.usual[i], rise, seconds, USUAL, USUAL);
        }

        for (past, now) in self.past.iter_mut().zip(bands) {
            follow(past, *now, seconds, PAST.0, PAST.1);
        }
    }
}
