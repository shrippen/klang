//! Which layers make each mode's ambience, by theme, and the helpers to write them down.

mod air;
mod bodies;
mod machines;
mod rooms;

use super::events::{Events, Pitch, Sound, Timing};
use super::synth::{Kind, Layer};

pub(super) struct Scene {
    pub layers: &'static [Layer],
    /// Reverb time in seconds, 0 for none.
    pub rt60: f32,
}

const fn scene_of(rt60: f32, layers: &'static [Layer]) -> Scene {
    Scene { layers, rt60 }
}

/// In the order of the modes.
const SCENES: &[(&str, Scene)] = &[
    ("wetter", air::WETTER),
    ("garten", air::GARTEN),
    ("fenster", air::FENSTER),
    ("bohrkern", air::BOHRKERN),
    ("feuer", air::FEUER),
    ("satz", rooms::SATZ),
    ("puls", bodies::PULS),
    ("dieeine", machines::DIEEINE),
    ("bruecke", air::BRUECKE),
    ("klangkarte", air::KLANGKARTE),
    ("lauschen", rooms::LAUSCHEN),
    ("treppenhaus", rooms::TREPPENHAUS),
    ("flur", rooms::FLUR),
    ("funkpeilung", machines::FUNKPEILUNG),
    ("schaerfe", bodies::SCHAERFE),
    ("tusche", rooms::TUSCHE),
    ("sternbild", air::STERNBILD),
    ("pendel", machines::PENDEL),
    ("haut", bodies::HAUT),
    ("dirigent", rooms::DIRIGENT),
    ("ouija", rooms::OUIJA),
    ("warp", machines::WARP),
    ("bildhoeren", rooms::BILDHOEREN),
    ("echolot", air::ECHOLOT),
    ("bonsai", air::BONSAI),
    ("haiku", air::HAIKU),
    ("deck", machines::DECK),
    ("geiger", machines::GEIGER),
    ("webstuhl", machines::WEBSTUHL),
    ("atemzug", bodies::ATEMZUG),
    ("fahrzeit", machines::FAHRZEIT),
    ("linie", rooms::LINIE),
    ("block", rooms::BLOCK),
    ("theke", rooms::THEKE),
    ("globus", machines::GLOBUS),
];

const IDS: [&str; SCENES.len()] = {
    let mut ids = [""; SCENES.len()];
    let mut i = 0;
    while i < SCENES.len() {
        ids[i] = SCENES[i].0;
        i += 1;
    }
    ids
};

/// The modes that have an ambience.
pub const NAMES: &[&str] = &IDS;

pub(super) fn scene(mode: &str) -> Option<&'static Scene> {
    SCENES.iter().find(|s| s.0 == mode).map(|s| &s.1)
}

/// `count` sounds per loop, scattered over the stereo field.
const fn events(sound: Sound, count: u32, (attack, decay): (f32, f32), level: f32) -> Layer {
    let events = Events {
        sound,
        timing: Timing::Scattered,
        count,
        attack,
        decay,
        pan: 0.0,
        spread: 0.8,
    };
    Layer::new(Kind::Events(events), level)
}

impl Layer {
    /// Events at even gaps instead of anywhere.
    const fn steady(mut self, phase: f32, jitter: f32) -> Layer {
        if let Kind::Events(mut e) = self.kind {
            e.timing = Timing::Steady { phase, jitter };
            self.kind = Kind::Events(e);
        }
        self
    }

    /// Where events come from.
    const fn place(mut self, pan: f32, spread: f32) -> Layer {
        if let Kind::Events(mut e) = self.kind {
            e.pan = pan;
            e.spread = spread;
            self.kind = Kind::Events(e);
        }
        self
    }
}

const SINE: &[f32] = &[1.0];
/// A small bell's partials.
const BELL: &[f32] = &[1.0, 2.76, 5.4];
/// A string's or a warm pad's.
const WARM: &[f32] = &[1.0, 2.0, 3.0];

const fn tone(pitch: Pitch, glide: f32, partials: &'static [f32]) -> Sound {
    Sound::Tone {
        pitch,
        glide,
        partials,
    }
}

const fn burst(lo: f32, hi: f32, q: f32) -> Sound {
    Sound::Burst { hz: (lo, hi), q }
}
