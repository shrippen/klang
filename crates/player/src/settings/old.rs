//! Builds between 0.1 and 0.2 wrote a headphone profile into the equalizer and named it
//! (`eq-profile`, `profile` of a device). Read as the headphones' curve it is:
//!
//! ```text
//!  dsp: { preamp-db: -4, eq: {bands} }     dsp: { preamp-db: 0, eq: off,
//!  eq-profile: Maker · Model          ─▶          headphone-curve: {name, preamp-db: -4, bands} }
//! ```

use serde_norway::{Mapping, Value};

const PROFILE: &str = "eq-profile";
const DEVICE_PROFILE: &str = "profile";
const EQ: &str = "eq";
const PREAMP: &str = "preamp-db";

/// `text` with each named equalizer as a curve; none where it names no profile.
pub(super) fn curves_apart(text: &str) -> Option<String> {
    let mut all: Mapping = serde_norway::from_str(text).ok()?;
    let mut moved = false;

    if let Some(name) = all.remove(PROFILE).filter(Value::is_string) {
        let dsp = all.entry("dsp".into()).or_insert_with(empty);
        moved |= apart(dsp.as_mapping_mut()?, name);
    }
    if let Some(Value::Mapping(devices)) = all.get_mut("device-eqs") {
        for device in devices.values_mut() {
            let Some(sound) = device.as_mapping_mut() else {
                continue;
            };
            if let Some(name) = sound.remove(DEVICE_PROFILE).filter(Value::is_string) {
                moved |= apart(sound, name);
            }
        }
    }

    moved.then(|| serde_norway::to_string(&all).ok()).flatten()
}

fn empty() -> Value {
    Value::Mapping(Mapping::new())
}

/// The bands and preamp of `sound` become its curve; its equalizer is flat and off.
fn apart(sound: &mut Mapping, name: Value) -> bool {
    let mut curve = match sound.remove(EQ) {
        Some(Value::Mapping(eq)) => eq,
        _ => Mapping::new(),
    };
    curve.insert("name".into(), name);
    if let Some(preamp) = sound.remove(PREAMP) {
        curve.insert(PREAMP.into(), preamp);
    }
    sound.insert("headphone-curve".into(), Value::Mapping(curve));
    true
}
