//! Output channel layouts and their channel order (the ALSA/WAVE order).

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Layout {
    /// L R
    #[default]
    Stereo,
    /// L R LFE
    Stereo21,
    /// L R SL SR
    Quad,
    /// L R C LFE SL SR
    Surround51,
    /// L R C LFE BL BR SL SR
    Surround71,
}

impl Layout {
    pub fn channels(self) -> usize {
        match self {
            Layout::Stereo => 2,
            Layout::Stereo21 => 3,
            Layout::Quad => 4,
            Layout::Surround51 => 6,
            Layout::Surround71 => 8,
        }
    }

    /// The layout for a device's channel count; a count without a layout falls back to stereo.
    pub fn for_channels(channels: usize) -> Layout {
        match channels {
            3 => Layout::Stereo21,
            4 => Layout::Quad,
            6 => Layout::Surround51,
            8 => Layout::Surround71,
            _ => Layout::Stereo,
        }
    }
}
