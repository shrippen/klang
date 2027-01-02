//! The device a screenshot names: a demo run plays into the silent one, and no picture
//! shall say so or list this computer's cards.

use serde_json::{Value, json};

/// The made-up name, e.g. "Lautsprecher"; unset, the window is told the truth.
pub(crate) const NAMED: &str = "KLANG_DEMO_SPEAKER";

const SILENT: &str = "alsa:null";
const MADE_UP: &str = "alsa:demo";

/// Where the status or the settings name the silent device, the made-up one.
pub(crate) fn show(told: &mut Value, name: Option<&str>) {
    if name.is_none() {
        return;
    }
    for at in ["/output/id", "/output/device", "/eqFor/id", "/sound-of/id"] {
        if let Some(id) = told.pointer_mut(at).filter(|id| **id == SILENT) {
            *id = json!(MADE_UP);
        }
    }
}

/// The made-up device alone instead of this computer's.
pub(crate) fn list(outputs: &mut Value, name: Option<&str>) {
    if let Some(name) = name {
        *outputs = json!([{"id": MADE_UP, "name": name, "isDefault": true,
            "channels": 2, "exclusive": false}]);
    }
}

/// What `NAMED` holds.
pub(crate) fn name() -> Option<String> {
    std::env::var(NAMED).ok()
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    #[test]
    fn the_silent_device_shows_as_the_one_named() {
        let mut outputs = json!([{"id": "alsa:hw:0", "name": "My card"}]);
        super::list(&mut outputs, Some("Speakers"));
        assert_eq!(outputs.as_array().map(Vec::len), Some(1));
        assert_eq!(outputs[0]["name"], "Speakers");

        let mut told = json!({"output": {"id": "alsa:null", "device": "alsa:null"},
            "eqFor": {"id": "alsa:null"}, "sound-of": {"id": "alsa:null"}});
        super::show(&mut told, Some("Speakers"));
        for part in [
            &told["output"]["id"],
            &told["output"]["device"],
            &told["eqFor"]["id"],
            &told["sound-of"]["id"],
        ] {
            assert_eq!(*part, outputs[0]["id"]);
        }
    }

    /// A package with demo code is told by this name.
    #[test]
    fn the_package_check_looks_for_the_name() {
        let check = include_str!("../../../scripts/check-package.sh");
        assert!(
            check.contains(super::NAMED),
            "check-package.sh does not look for {}",
            super::NAMED
        );
    }

    #[test]
    fn unnamed_nothing_changes() {
        let mut outputs = json!([{"id": "alsa:hw:0"}]);
        super::list(&mut outputs, None);
        assert_eq!(outputs[0]["id"], "alsa:hw:0");
    }
}
