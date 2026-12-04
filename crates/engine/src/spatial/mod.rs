//! The one seam to spatial audio: each source is heard from its place. Today through two
//! speakers (pan and fall-off); binaural through Steam Audio joins here (step 7).
//!
//! ```text
//!  source (stereo, at its level) ─▶ Spatial::place(spot) ─▶ stereo mix
//! ```

use klang_dsp::{Panner, Place};

/// How places are heard.
pub(crate) enum Spatial {
    /// Constant-power pan and distance fall-off on two speakers.
    Speakers,
}

/// One source's state in the spatial renderer: where it was heard last, so a move glides
/// instead of jumping.
pub(crate) struct Spot {
    panner: Panner,
}

impl Spot {
    /// A source heard from `place` from its first frame.
    pub(crate) fn new(rate: u32, place: Place) -> Spot {
        Spot {
            panner: Panner::new(rate, place),
        }
    }
}

impl Spatial {
    /// Adds `stereo`, heard from `place`, to the stereo `out`.
    pub(crate) fn place(&mut self, spot: &mut Spot, place: Place, stereo: &[f32], out: &mut [f32]) {
        match self {
            Spatial::Speakers => {
                spot.panner.set(place);
                spot.panner.add(stereo, out);
            }
        }
    }
}
