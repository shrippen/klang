//! What both beat analyses share: what goes in, and what is said of it.

use std::fmt::Display;

use klang_engine::Excerpt;
use klang_navidrome::Song;
use klang_smartmix::{Clip, Doubt};
use serde::{Deserialize, Serialize};

/// An analysis as kept on disk: the beats, or why there are none worth trusting.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum Verdict<B> {
    Beats(B),
    /// The beats are sure, which of them is a bar's first is not.
    Pulse(B),
    Untrusted(String),
}

impl<B> Verdict<B> {
    pub(crate) fn of(analysed: Result<B, impl Display>) -> Verdict<B> {
        match analysed {
            Ok(beats) => Verdict::Beats(beats),
            Err(why) => Verdict::Untrusted(why.to_string()),
        }
    }

    /// The beats, or why there are none.
    pub(crate) fn result(self) -> Result<B, String> {
        match self {
            Verdict::Beats(beats) => Ok(beats),
            Verdict::Pulse(_) => Err(Doubt::One.to_string()),
            Verdict::Untrusted(why) => Err(why),
        }
    }
}

/// Decoded audio as the analysis takes it.
pub(crate) fn clip(audio: Excerpt) -> Clip {
    Clip {
        mono: audio.mono,
        rate: audio.rate,
        start: audio.start,
    }
}

/// The tempo the file's tags give; 0 is none.
pub(crate) fn tempo_tag(song: &Song) -> Option<f32> {
    song.bpm.filter(|bpm| *bpm > 0).map(|bpm| bpm as f32)
}
