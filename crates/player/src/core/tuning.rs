//! What the core is told of how to play: the settings it decides by, what a pause is worth.

use crate::settings::{Dj, DjMode, Loudness};

/// What a pause is worth when a song is asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pause {
    /// The song waits in it.
    Keep,
    /// The song ends it as it comes in.
    End,
}

/// How the player sounds: values from the settings the decisions need.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Tuning {
    pub(crate) loudness: Loudness,
    pub(crate) crossfade_s: f64,
    /// Modes bring an ambience of their own.
    pub(crate) ambience: bool,
    /// How often the DJ brings a guest.
    pub(crate) dj: Dj,
    /// Which one.
    pub(crate) dj_mode: DjMode,
    /// The settings offer another tempo.
    pub(crate) tempo_button: bool,
}
