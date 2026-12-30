//! Each output device its own equalizer and preamp. `dsp` holds what is heard;
//! `device_eqs` what each device was last heard with.
//!
//! ```text
//!  open device changes:  dsp ─▶ device_eqs[left]    device_eqs[new] ─▶ dsp
//!                        (a device never heard takes dsp as it is)
//!  same device:          dsp ─▶ device_eqs[open]
//! ```

use crate::settings::Settings;

/// Whether the settings were changed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Sync {
    Same,
    Changed,
}

#[derive(Default)]
pub(crate) struct DeviceSounds {
    /// The device `dsp` belongs to; none while each device has no sound of its own.
    held: Option<String>,
}

impl DeviceSounds {
    /// `open` is the device heard on; none while that is not known.
    pub(crate) fn follow(&mut self, settings: &mut Settings, open: Option<&str>) -> Sync {
        if !settings.eq_per_device {
            self.held = None;
            return Sync::Same;
        }
        let Some(open) = open else {
            return Sync::Same;
        };
        let heard = settings.device_eq();

        if self.held.as_deref() != Some(open) {
            // Changed since the last look, it is still the sound of the one left.
            if let Some(left) = self.held.replace(open.to_string()) {
                settings.device_eqs.insert(left, heard.clone());
            }
            if let Some(known) = settings.device_eqs.get(open).cloned() {
                settings.hear(known);
                return Sync::Changed;
            }
        }
        if settings.device_eqs.get(open) == Some(&heard) {
            return Sync::Same;
        }
        settings.device_eqs.insert(open.to_string(), heard);
        Sync::Changed
    }
}

#[cfg(test)]
mod tests {
    use klang_dsp::settings::{Band, FilterKind};

    use super::*;

    const DAC: Option<&str> = Some("alsa:front:CARD=Dac,DEV=0");
    const PHONES: Option<&str> = Some("sink:example:headphones");

    fn set(settings: &mut Settings, preamp: f32) {
        settings.dsp.preamp_db = preamp;
        settings.dsp.eq.enabled = true;
        settings.dsp.eq.bands = vec![Band {
            kind: FilterKind::Peak,
            hz: 100.0 - preamp,
            gain_db: preamp,
            q: 1.0,
        }];
    }

    fn heard(settings: &Settings) -> f32 {
        settings.dsp.preamp_db
    }

    #[test]
    fn each_device_comes_back_with_its_own_sound() {
        let mut sounds = DeviceSounds::default();
        let mut settings = Settings::default();
        set(&mut settings, -1.0);
        assert_eq!(sounds.follow(&mut settings, DAC), Sync::Changed);
        assert_eq!(sounds.follow(&mut settings, DAC), Sync::Same);

        // A new device takes the sound there is; then it goes its own way.
        sounds.follow(&mut settings, PHONES);
        assert_eq!(heard(&settings), -1.0);
        set(&mut settings, -6.0);
        assert_eq!(sounds.follow(&mut settings, PHONES), Sync::Changed);

        assert_eq!(sounds.follow(&mut settings, DAC), Sync::Changed);
        assert_eq!(heard(&settings), -1.0);
        assert_eq!(settings.dsp.eq.bands[0].gain_db, -1.0);
        sounds.follow(&mut settings, PHONES);
        assert_eq!(heard(&settings), -6.0);
    }

    #[test]
    fn a_change_just_before_the_switch_stays_with_the_device_left() {
        let mut sounds = DeviceSounds::default();
        let mut settings = Settings::default();
        sounds.follow(&mut settings, DAC);
        sounds.follow(&mut settings, PHONES);
        sounds.follow(&mut settings, DAC);
        set(&mut settings, -3.0);

        sounds.follow(&mut settings, PHONES);
        assert_eq!(heard(&settings), 0.0);
        sounds.follow(&mut settings, DAC);
        assert_eq!(heard(&settings), -3.0);
    }

    /// As at a start: what the file holds for the device wins over what `dsp` says.
    #[test]
    fn a_device_known_from_the_file_is_heard_with_it() {
        let mut settings = Settings::default();
        set(&mut settings, -4.0);
        let kept = settings.device_eq();
        settings.device_eqs.insert(PHONES.unwrap().into(), kept);
        set(&mut settings, 0.0);

        DeviceSounds::default().follow(&mut settings, PHONES);
        assert_eq!(heard(&settings), -4.0);
    }

    #[test]
    fn a_device_not_yet_known_changes_nothing() {
        let mut sounds = DeviceSounds::default();
        let mut settings = Settings::default();
        assert_eq!(sounds.follow(&mut settings, None), Sync::Same);
        assert!(settings.device_eqs.is_empty());
    }

    #[test]
    fn switched_off_one_sound_is_for_all() {
        let mut sounds = DeviceSounds::default();
        let mut settings = Settings::default();
        set(&mut settings, -2.0);
        sounds.follow(&mut settings, DAC);
        sounds.follow(&mut settings, PHONES);
        set(&mut settings, -7.0);
        sounds.follow(&mut settings, PHONES);

        settings.eq_per_device = false;
        set(&mut settings, -5.0);
        assert_eq!(sounds.follow(&mut settings, DAC), Sync::Same);
        assert_eq!(heard(&settings), -5.0);
        // Kept for when it is switched on again.
        assert_eq!(settings.device_eqs[PHONES.unwrap()].preamp_db, -7.0);

        settings.eq_per_device = true;
        sounds.follow(&mut settings, DAC);
        assert_eq!(heard(&settings), -2.0);
    }
}
