//! What the engine plays: one scene, a set of sources. Each source is a track with a level,
//! a moment it begins and, for a mix, curves for its level, speed and EQ. The caller says
//! what should sound; the engine works out how to get there.
//!
//! ```text
//!  set([a, b])     a ━━━━━━━━━━━━━━━━━━━━━━━━━  (a source already sounding keeps its deck)
//!  set([a, c])     b ━━━━━━━╲______           (left out: glides out, then gone)
//!                  c       ╱━━━━━━━━━━━━━━━━   (new: glides in from silence)
//!  c: begin At { source: a, at_s: 90 }        (waits, then begins on the exact frame)
//! ```

use klang_dsp::{Place, Plan, Strip, WayBack};

use crate::Track;

/// Everything that should sound; levels glide over `glide_s` seconds (0 cuts).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Scene {
    pub sources: Vec<Source>,
    pub glide_s: f32,
    /// Only for "next": its own times for what goes and what stays. `None`: every source
    /// already leaving keeps its glide, whatever `glide_s` says.
    pub hurry: Option<Hurry>,
}

/// A scene in a hurry.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hurry {
    /// Seconds within which the sources left out are gone, those already leaving too.
    pub out_s: f32,
    /// Seconds a source whose curve this scene drops takes to its level, its EQ gliding
    /// to flat; `None`: as ever.
    pub in_s: Option<f32>,
}

/// One track in the scene.
#[derive(Debug, Clone, PartialEq)]
pub struct Source {
    /// The caller's name for this source, unique in the scene, handed back in events.
    /// Kept across scenes: the same id is the same source, still playing.
    pub id: String,
    pub track: Track,
    /// Linear level, 1 = as the track is.
    pub gain: f32,
    /// Seconds into the track where it begins.
    pub start_s: f64,
    pub ending: Ending,
    pub begin: Begin,
    /// Curves of mix plans this source follows, each from the moment its clock begins: at
    /// most one leading it in and one leading it out, which may overlap.
    pub ramps: Vec<Ramp>,
    /// Its tempo coming back to its own, counted from when it began: beside the ramps,
    /// whose speed it multiplies.
    pub way_back: Option<WayBack>,
    /// Its pitch coming back to its own, counted the same, apart from its tempo: a factor
    /// on its frequencies.
    pub pitch_back: Option<WayBack>,
    /// Its own effects, before level and place.
    pub strip: Strip,
    /// Its own stereo, or a point around the listener.
    pub place: Place,
}

/// What a source does at the end of its track.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Ending {
    /// Ends and leaves the scene.
    Once,
    /// Starts over from the beginning.
    Loop,
}

/// When a new source begins to sound.
#[derive(Debug, Clone, PartialEq)]
pub enum Begin {
    Now,
    /// When `source` reaches `at_s` seconds into its track.
    At {
        source: String,
        at_s: f64,
    },
    /// `seconds` before `source` ends (its length known from the file).
    BeforeEnd {
        source: String,
        seconds: f64,
    },
    /// The frame after `source` ends: gapless.
    AfterEnd(String),
}

/// A source following one side of a mix plan. The plan's time runs from the moment the
/// source named `clock` begins (the incoming one of the mix).
#[derive(Debug, Clone, PartialEq)]
pub struct Ramp {
    pub plan: Plan,
    pub side: Side,
    pub clock: String,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Side {
    /// Its curves lead out; when the plan is over the source ends.
    Outgoing,
    /// Its curves lead in; when the plan is over it plays on at its gain.
    Incoming,
}

impl Source {
    /// A track at full level from its start, once, now: the plain case.
    pub fn new(id: &str, track: Track) -> Source {
        Source {
            id: id.to_string(),
            track,
            gain: 1.0,
            start_s: 0.0,
            ending: Ending::Once,
            begin: Begin::Now,
            ramps: Vec::new(),
            way_back: None,
            pitch_back: None,
            strip: Strip::default(),
            place: Place::Flat,
        }
    }
}
