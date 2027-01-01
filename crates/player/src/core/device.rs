//! Each output device its own equalizer and preamp. `dsp` holds what is heard,
//! `eq_device` which device that belongs to, `device_eqs` what each was last heard with.
//!
//! ```text
//!  open device changes:  dsp ─▶ device_eqs[eq_device]    device_eqs[new] ─▶ dsp
//!                        (a device never heard takes dsp as it is)
//!  not known what is open: eq_device none, eq_left the last one. A change then stays
//!                          where that one returns, and is dropped where another does
//! ```
//! A change on the device open is no news: the save keeps it (`Settings::save`). One made
//! without a player is in `dsp`, so it stays with `eq_device`.

use crate::settings::Settings;

/// Whether the device the sound belongs to changed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Sync {
    Same,
    Changed,
}

/// `open` is the device heard on; none while that is not known.
pub(crate) fn follow(settings: &mut Settings, open: Option<&str>) -> Sync {
    // Off, the sound is no device's: nothing to tell, the person said so.
    if !settings.eq_per_device {
        settings.eq_device = None;
        settings.eq_left = None;
        return Sync::Same;
    }
    let heard = settings.device_eq();
    // Kept up to date for the switch, and quietly: the change itself is saved already.
    if settings.eq_device.as_deref() == open {
        settings.keep_device_eq();
        return Sync::Same;
    }

    if let Some(left) = settings.eq_device.take() {
        settings.device_eqs.insert(left.clone(), heard.clone());
        settings.eq_left = Some(left);
    }
    if let Some(open) = open {
        // Back after it was unknown: what was changed meanwhile is its own.
        let back = settings.eq_left.take().is_some_and(|left| left == open);
        match settings.device_eqs.get(open).cloned() {
            Some(known) if !back => settings.hear(known),
            _ => {
                settings.device_eqs.insert(open.to_string(), heard);
            }
        }
        settings.eq_device = Some(open.to_string());
    }
    Sync::Changed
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
        let mut settings = Settings::default();
        set(&mut settings, -1.0);
        assert_eq!(follow(&mut settings, DAC), Sync::Changed);
        assert_eq!(follow(&mut settings, DAC), Sync::Same);

        // A new device takes the sound there is; then it goes its own way.
        follow(&mut settings, PHONES);
        assert_eq!(heard(&settings), -1.0);
        set(&mut settings, -6.0);
        assert_eq!(follow(&mut settings, PHONES), Sync::Same);

        assert_eq!(follow(&mut settings, DAC), Sync::Changed);
        assert_eq!(heard(&settings), -1.0);
        assert_eq!(settings.dsp.eq.bands[0].gain_db, -1.0);
        follow(&mut settings, PHONES);
        assert_eq!(heard(&settings), -6.0);
    }

    #[test]
    fn a_headphone_curve_stays_with_its_device() {
        let mut settings = Settings::default();
        follow(&mut settings, DAC);
        settings.dsp.headphone_curve.name = "Example · Anna".into();
        follow(&mut settings, PHONES);
        settings.dsp.headphone_curve = Default::default();
        follow(&mut settings, DAC);
        assert_eq!(settings.dsp.headphone_curve.name, "Example · Anna");
        follow(&mut settings, PHONES);
        assert_eq!(settings.dsp.headphone_curve.name, "");
    }

    #[test]
    fn a_change_just_before_the_switch_stays_with_the_device_left() {
        let mut settings = Settings::default();
        follow(&mut settings, DAC);
        follow(&mut settings, PHONES);
        follow(&mut settings, DAC);
        set(&mut settings, -3.0);

        follow(&mut settings, PHONES);
        assert_eq!(heard(&settings), 0.0);
        follow(&mut settings, DAC);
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

        follow(&mut settings, PHONES);
        assert_eq!(heard(&settings), -4.0);
    }

    /// Nothing is said of a change from the window: it is heard and saved already.
    #[test]
    fn a_change_on_the_device_open_is_no_news() {
        let mut settings = Settings::default();
        follow(&mut settings, DAC);
        set(&mut settings, -3.0);
        assert_eq!(follow(&mut settings, DAC), Sync::Same);
    }

    /// While it is not known what is open, a change is not the last device's.
    #[test]
    fn a_change_while_the_device_is_unknown_stays_off_the_last_one() {
        let mut settings = Settings::default();
        set(&mut settings, -1.0);
        follow(&mut settings, DAC);
        follow(&mut settings, None);
        set(&mut settings, -9.0);
        follow(&mut settings, PHONES);
        follow(&mut settings, DAC);
        assert_eq!(heard(&settings), -1.0);
    }

    #[test]
    fn a_change_while_unknown_is_kept_where_the_same_device_returns() {
        let mut settings = Settings::default();
        set(&mut settings, -1.0);
        follow(&mut settings, DAC);
        follow(&mut settings, None);
        set(&mut settings, -9.0);
        follow(&mut settings, None);
        follow(&mut settings, DAC);
        assert_eq!(heard(&settings), -9.0);
        follow(&mut settings, PHONES);
        follow(&mut settings, DAC);
        assert_eq!(heard(&settings), -9.0);
    }

    /// As at a start after the sound was changed without a player.
    #[test]
    fn a_change_without_a_player_stays_with_its_device() {
        let mut settings = Settings::default();
        set(&mut settings, -4.0);
        let kept = settings.device_eq();
        settings.device_eqs.insert(PHONES.unwrap().into(), kept);
        settings.eq_device = PHONES.map(String::from);
        set(&mut settings, -8.0);

        follow(&mut settings, PHONES);
        assert_eq!(heard(&settings), -8.0);
    }

    #[test]
    fn a_device_not_yet_known_changes_nothing() {
        let mut settings = Settings::default();
        assert_eq!(follow(&mut settings, None), Sync::Same);
        assert!(settings.device_eqs.is_empty());
    }

    #[test]
    fn switched_off_one_sound_is_for_all() {
        let mut settings = Settings::default();
        set(&mut settings, -2.0);
        follow(&mut settings, DAC);
        follow(&mut settings, PHONES);
        set(&mut settings, -7.0);
        follow(&mut settings, PHONES);

        settings.eq_per_device = false;
        set(&mut settings, -5.0);
        assert_eq!(follow(&mut settings, DAC), Sync::Same);
        assert_eq!(heard(&settings), -5.0);
        // Kept for when it is switched on again.
        assert_eq!(settings.device_eqs[PHONES.unwrap()].preamp_db, -7.0);

        settings.eq_per_device = true;
        follow(&mut settings, DAC);
        assert_eq!(heard(&settings), -2.0);
    }
}
