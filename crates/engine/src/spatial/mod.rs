//! The one seam to spatial audio: each source is heard from its place. On speakers by pan
//! and fall-off; on headphones, points go onto an ambisonic bus that Steam Audio decodes
//! binaurally once per block.
//!
//! ```text
//!  source (stereo, at its level) ─▶ Spatial::place(spot) ─┬─▶ stereo mix
//!                                                          └─▶ bus (9 ch) ─▶ binaural ─▶ mix
//! ```

mod binaural;

use klang_dsp::ambisonics::CHANNELS;
use klang_dsp::{Hearing, Panner, Place};

use crate::mix::BLOCK;
use binaural::Binaural;

/// Blocks decoded from the last one with sound on the bus on: that one and the next, which
/// holds the HRTF's tail (measured at 44.1 and 48 kHz, the only rates Steam Audio's HRTF
/// takes: the block after it is silent).
const TAIL_BLOCKS: u8 = 2;

pub(crate) struct Spatial {
    /// As wanted; heard on speakers while the decoder is missing.
    hearing: Hearing,
    binaural: Option<Binaural>,
    /// One block of the ambisonic bus, interleaved.
    bus: Vec<f32>,
    /// The frame of the block the next source mixes from.
    at: usize,
    /// Blocks the decoder still runs.
    ringing: u8,
}

/// One source's state in the spatial renderer: where it was heard last, so a move glides
/// instead of jumping.
pub(crate) struct Spot {
    panner: Panner,
}

impl Spatial {
    /// Loads the binaural decoder at once, so a switch to headphones costs nothing later.
    /// Above 48 kHz Steam Audio has no HRTF: points are heard on speakers.
    /// Steam Audio's library itself is linked: without it klang does not start.
    pub(crate) fn new(rate: u32, hearing: Hearing) -> Spatial {
        let binaural = Binaural::new(rate)
            .inspect_err(|why| {
                // Only worth a word to someone who wants headphones.
                if hearing == Hearing::Headphones {
                    log::warn!("no binaural sound, speakers only: {why}");
                }
            })
            .ok();
        Spatial {
            hearing,
            binaural,
            bus: vec![0.0; CHANNELS * BLOCK],
            at: 0,
            ringing: 0,
        }
    }

    pub(crate) fn hear(&mut self, hearing: Hearing) {
        self.hearing = hearing;
    }

    /// Steam Audio decodes at this rate.
    pub(crate) fn binaural(&self) -> bool {
        self.binaural.is_some()
    }

    /// How places were asked to be heard.
    pub(crate) fn wanted(&self) -> Hearing {
        self.hearing
    }

    /// How places are heard now.
    pub(crate) fn hearing(&self) -> Hearing {
        match self.binaural {
            Some(_) => self.hearing,
            None => Hearing::Speakers,
        }
    }

    /// A source heard from `place` from its first frame.
    pub(crate) fn spot(&self, rate: u32, place: Place) -> Spot {
        Spot {
            panner: Panner::new(rate, place, self.hearing()),
        }
    }

    /// The next sources mix from frame `at` of the block.
    pub(crate) fn seek(&mut self, at: usize) {
        self.at = at.min(BLOCK);
    }

    /// Adds `stereo`, heard from `place`, to the stereo `out` and the bus.
    pub(crate) fn place(&mut self, spot: &mut Spot, place: Place, stereo: &[f32], out: &mut [f32]) {
        spot.panner.set(place, self.hearing());
        // Asked before adding: the block a glide off the bus ends in still wrote to it.
        if spot.panner.on_bus() {
            self.ringing = TAIL_BLOCKS;
        }
        spot.panner
            .add(stereo, out, &mut self.bus[self.at * CHANNELS..]);
    }

    /// Writes what the ears hear of the block's bus into the stereo `ears` (silence when
    /// nothing is on it), and empties the bus.
    pub(crate) fn finish(&mut self, ears: &mut [f32]) {
        self.at = 0;
        ears.fill(0.0);
        if self.ringing == 0 {
            return;
        }
        self.ringing -= 1;
        if let Some(binaural) = &mut self.binaural {
            binaural.decode(&self.bus, ears);
        }
        self.bus.fill(0.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tail_is_decoded_to_its_end_at_each_rate() {
        for rate in [44_100, 48_000] {
            let mut spatial = Spatial::new(rate, Hearing::Headphones);
            let mut mix = vec![0.0; 2 * BLOCK];
            spatial.bus.fill(0.3);
            spatial.ringing = TAIL_BLOCKS;
            for _ in 0..16 {
                spatial.finish(&mut mix);
            }

            // What the decoder still holds once the stage stopped asking for it.
            let mut rest = vec![0.0; 2 * BLOCK];
            let binaural = spatial.binaural.as_mut().expect("Steam Audio decodes");
            binaural.decode(&spatial.bus, &mut rest);
            let left = rest.iter().fold(0.0f32, |peak, x| peak.max(x.abs()));
            assert!(left < 1e-6, "at {rate} Hz a tail of {left} was left");
        }
    }

    #[test]
    fn a_point_gliding_off_the_bus_is_decoded_to_its_end() {
        let rate = 48_000;
        let mut spatial = Spatial::new(rate, Hearing::Headphones);
        let ahead = Place::At(klang_dsp::Position {
            x: 0.0,
            y: 1.0,
            z: 0.0,
        });
        let mut spot = spatial.spot(rate, ahead);
        let stereo = vec![0.3; 2 * BLOCK];
        let mut out = vec![0.0; 2 * BLOCK];
        let mut mix = vec![0.0; 2 * BLOCK];
        for block in 0..8 {
            let place = if block < 2 { ahead } else { Place::Flat };
            spatial.place(&mut spot, place, &stereo, &mut out);
            spatial.finish(&mut mix);
        }

        let mut rest = vec![0.0; 2 * BLOCK];
        let binaural = spatial.binaural.as_mut().expect("Steam Audio decodes");
        binaural.decode(&spatial.bus, &mut rest);
        let left = rest.iter().fold(0.0f32, |peak, x| peak.max(x.abs()));
        assert!(left < 1e-6, "a tail of {left} was left");
    }

    #[test]
    fn above_48_khz_points_are_heard_on_speakers() {
        let spatial = Spatial::new(96_000, Hearing::Headphones);
        assert_eq!(spatial.hearing(), Hearing::Speakers);
    }
}
