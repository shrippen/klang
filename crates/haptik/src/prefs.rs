//! What the person set: the master switch and strength, what to follow, and
//! the same per device. Devices are known only once connected, so their values
//! are kept by key (the device name) whether or not that device is present.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::follow::Follow;

pub const DEFAULT_MASTER: f32 = 0.5;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", default)]
pub struct DevicePrefs {
    pub on: bool,
    /// A cap from 0 to 1, on top of the master.
    pub device_cap: f32,
    /// `None` follows the overall choice.
    #[serde(deserialize_with = "klang_dsp::known_some")]
    pub follow: Option<Follow>,
}

impl Default for DevicePrefs {
    fn default() -> Self {
        DevicePrefs {
            on: true,
            device_cap: 1.0,
            follow: None,
        }
    }
}

impl DevicePrefs {
    fn sanitized(self) -> Self {
        DevicePrefs {
            device_cap: unit(self.device_cap),
            ..self
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", default)]
pub struct Prefs {
    pub active: bool,
    /// From 0 to 1.
    pub master: f32,
    #[serde(deserialize_with = "klang_dsp::known")]
    pub follow: Follow,
    /// By device key: its name, or `name#index` when two devices share a name.
    devices: BTreeMap<String, DevicePrefs>,
}

impl Default for Prefs {
    fn default() -> Self {
        Prefs {
            active: true,
            master: DEFAULT_MASTER,
            follow: Follow::Level,
            devices: BTreeMap::new(),
        }
    }
}

/// `value` held to 0..=1; NaN counts as 0.
fn unit(value: f32) -> f32 {
    match value.is_nan() {
        true => 0.0,
        false => value.clamp(0.0, 1.0),
    }
}

impl Prefs {
    /// A device's settings; the defaults for one never set.
    pub fn device(&self, key: &str) -> DevicePrefs {
        self.devices.get(key).copied().unwrap_or_default()
    }

    /// What a device follows: its own choice, else the overall one.
    pub fn follows(&self, key: &str) -> Follow {
        self.device(key).follow.unwrap_or(self.follow)
    }

    /// Keeps a device's settings, present or not; strengths are held to 0..=1. Only tests
    /// set devices; the app reads them from the settings file.
    #[cfg(test)]
    pub(crate) fn set_device(&mut self, key: &str, prefs: DevicePrefs) {
        self.devices.insert(key.to_string(), prefs.sanitized());
    }

    /// The same with every strength held to 0..=1, as read back from a store.
    pub fn sanitized(mut self) -> Self {
        self.master = unit(self.master);
        self.devices = self
            .devices
            .into_iter()
            .map(|(key, prefs)| (key, prefs.sanitized()))
            .collect();
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_defaults_are_on_half_strength_and_the_loudness() {
        let prefs = Prefs::default();
        assert!(prefs.active);
        assert_eq!(prefs.master, 0.5);
        assert_eq!(prefs.follows("any"), Follow::Level);
        assert_eq!(prefs.device("any"), DevicePrefs::default());
    }

    #[test]
    fn a_device_setting_is_kept_before_the_device_exists() {
        let mut prefs = Prefs::default();
        let toy = DevicePrefs {
            device_cap: 0.4,
            follow: Some(Follow::Beat),
            ..DevicePrefs::default()
        };
        prefs.set_device("Toy", toy);
        assert_eq!(prefs.device("Toy").device_cap, 0.4);
        assert_eq!(prefs.follows("Toy"), Follow::Beat);
        assert_eq!(prefs.follows("Other"), Follow::Level);

        prefs.set_device(
            "Toy",
            DevicePrefs {
                follow: None,
                ..toy
            },
        );
        assert_eq!(prefs.follows("Toy"), Follow::Level);
    }

    #[test]
    fn bad_strengths_are_held_to_the_range() {
        let mut prefs = Prefs::default();
        for (given, held) in [(1.2, 1.0), (-1.0, 0.0), (f32::NAN, 0.0)] {
            let device = DevicePrefs {
                device_cap: given,
                ..DevicePrefs::default()
            };
            prefs.set_device("Toy", device);
            assert_eq!(prefs.device("Toy").device_cap, held);
        }

        prefs.master = 7.0;
        assert_eq!(prefs.sanitized().master, 1.0);
    }

    #[test]
    fn prefs_round_trip_in_kebab_case_and_fill_gaps() {
        let mut prefs = Prefs::default();
        prefs.set_device(
            "Toy",
            DevicePrefs {
                device_cap: 0.25,
                follow: Some(Follow::Low),
                on: false,
            },
        );
        let text = serde_json::to_string(&prefs).unwrap();
        assert!(text.contains("\"device-cap\":0.25"), "{text}");
        assert_eq!(serde_json::from_str::<Prefs>(&text).unwrap(), prefs);

        let sparse: Prefs = serde_json::from_str(r#"{"master":0.8}"#).unwrap();
        assert_eq!(sparse.master, 0.8);
        assert!(sparse.active);
    }
}
