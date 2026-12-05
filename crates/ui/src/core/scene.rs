//! What the modes say of a scene: a part's JSON read into the player's `Part`.

use klang_player::{Ending, Part, Place, Position, Song, Strip};
use serde_json::Value;

/// A part of `song` as `value` says; what it leaves out makes a looping, flat voice at
/// full level.
pub(super) fn part(song: Song, value: &Value) -> Part {
    let ending = match value["once"].as_bool() {
        Some(true) => Ending::Once,
        _ => Ending::Loop,
    };
    Part {
        song,
        gain: value["gain"].as_f64().unwrap_or(1.0) as f32,
        start_s: value["start"].as_f64().unwrap_or(0.0),
        ending,
        place: place(&value["place"]),
        strip: strip(&value["strip"]),
    }
}

/// `{x, y, z}` in metres (the listener faces +y, +x is right); missing: flat.
pub(super) fn place(value: &Value) -> Place {
    if !value.is_object() {
        return Place::Flat;
    }
    let metres = |axis: &str| value[axis].as_f64().unwrap_or(0.0) as f32;
    Place::At(Position {
        x: metres("x"),
        y: metres("y"),
        z: metres("z"),
    })
}

/// `{bass, mid, high}` in dB, `highpass`, `lowpass` in Hz; missing: neutral.
pub(super) fn strip(value: &Value) -> Strip {
    let db = |band: &str| value[band].as_f64().unwrap_or(0.0) as f32;
    let hz = |pass: &str| value[pass].as_f64().map(|hz| hz as f32);
    Strip {
        bass_db: db("bass"),
        mid_db: db("mid"),
        high_db: db("high"),
        highpass_hz: hz("highpass"),
        lowpass_hz: hz("lowpass"),
    }
}
