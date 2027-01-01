//! Pure signal processing for klang. Values in, values out: no I/O, no threads, no clock.
//!
//! ```text
//!  deck A ─▶ DeckFilter (plan curves) ─┐
//!                                      ├─▶ sum ─▶ Chain ─▶ output channels
//!  deck B ─▶ DeckFilter (plan curves) ─┘          │
//!                                                 └─▶ Analyzer ─▶ Levels (haptics, modes)
//!
//!  Chain:  preamp ─▶ curve ─▶ EQ ─▶ width ─▶ crossfeed ─▶ compressor ─▶ magic ─▶ upmix ─▶ limiter
//!
//!  curve, crossfeed: on headphones only
//! ```
//!
//! Every block works on interleaved `f32` frames. Everything before the upmix is stereo;
//! the upmix turns stereo into the output [`Layout`].

pub mod ambience;
pub mod ambisonics;
pub mod analysis;
pub mod biquad;
pub mod chain;
pub mod compressor;
pub mod crossfeed;
pub mod eq;
pub mod head;
mod known;
pub mod layout;
pub mod limiter;
pub mod loudness;
pub mod magic;
pub mod makeup;
pub mod mix;
pub mod place;
pub mod predict;
pub mod settings;
pub mod strip;
pub mod upmix;
pub mod way_back;

pub use known::{Loose, known, known_some, left_aside, quietly};
mod util;
pub mod waveform;
pub mod width;

pub use analysis::{Analyzer, Levels, WAVE_FRAMES, Wave};
pub use chain::Chain;
pub use head::Head;
pub use layout::Layout;
pub use mix::{Bands, DeckCurves, DeckFilter, DeckState, End, Plan};
pub use place::{Panner, Place, Position};
pub use settings::DspSettings;
pub use settings::Hearing;
pub use settings::MagicSettings;
pub use strip::{Strip, StripFilter};
pub use way_back::WayBack;

/// Stereo, the layout of everything before the upmix.
pub const STEREO: usize = 2;

/// Decibels to a linear gain: `db(-6.0)` ≈ 0.5.
pub fn db(gain_db: f32) -> f32 {
    10f32.powf(gain_db / 20.0)
}

/// A linear gain to decibels, floored at -120 dB for silence.
pub fn to_db(gain: f32) -> f32 {
    const FLOOR_DB: f32 = -120.0;
    if gain <= 0.0 {
        return FLOOR_DB;
    }
    (20.0 * gain.log10()).max(FLOOR_DB)
}
