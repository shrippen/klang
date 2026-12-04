//! The one seam to spatial audio: sources at a point are heard from there. Today through
//! two speakers (pan and fall-off); binaural through Steam Audio joins here (step 7).
//!
//! ```text
//!  source at a point ─▶ mono ─▶ Spatial::place(spot) ─▶ stereo bus (added to the mix)
//! ```

use klang_dsp::Position;

/// How points are heard.
pub(crate) enum Spatial {
    /// Constant-power pan and distance fall-off on two speakers.
    Speakers,
}

/// One source's state in the spatial renderer: the gains it was heard with last, so a
/// move glides instead of jumping.
#[derive(Default)]
pub(crate) struct Spot {
    gains: Option<[f32; 2]>,
}

impl Spatial {
    /// Adds `mono`, heard from `position`, to the stereo `out`. The gains glide from
    /// where the spot was across the block.
    pub(crate) fn place(
        &mut self,
        spot: &mut Spot,
        position: Position,
        mono: &[f32],
        out: &mut [f32],
    ) {
        match self {
            Spatial::Speakers => speakers(spot, position, mono, out),
        }
    }
}

fn speakers(spot: &mut Spot, position: Position, mono: &[f32], out: &mut [f32]) {
    let target = position.speaker_gains();
    let from = spot.gains.unwrap_or(target);
    spot.gains = Some(target);

    let frames = mono.len().max(1) as f32;
    for (index, (frame, sample)) in out.as_chunks_mut::<2>().0.iter_mut().zip(mono).enumerate() {
        let t = (index + 1) as f32 / frames;
        frame[0] += sample * (from[0] + (target[0] - from[0]) * t);
        frame[1] += sample * (from[1] + (target[1] - from[1]) * t);
    }
}
