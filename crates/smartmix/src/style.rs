//! How a mix sounds. A missing field takes the default.

use serde::{Deserialize, Serialize};

const LIGHT_SWEEP_HZ: f32 = 300.;
const DEFAULT_MID_DIP_DB: f32 = -6.;

/// Whose mids make room: B's until the swap, or A's while B comes in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum MidDip {
    Incoming,
    Outgoing,
}

/// Whether A's highs fade out in the second half, leaving B's hats alone.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum HighSwap {
    On,
    Off,
}

/// Whether the mix starts where A's outro starts and lasts as long as B's intro.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Phrases {
    Follow,
    Ignore,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Bars {
    /// Chosen from the two tracks' loudness.
    Auto,
    Fixed(usize),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum KeyRule {
    Ignore,
    /// Only mix keys next to each other on the Camelot wheel.
    Match,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", default)]
pub struct Style {
    /// Where A's high-pass ends, `None` for no sweep.
    pub sweep_hz: Option<f32>,
    /// The mid cut; 0 for none.
    pub mid_dip_db: f32,
    pub mid_dip: MidDip,
    pub high_swap: HighSwap,
    pub phrases: Phrases,
    pub bars: Bars,
    pub key_rule: KeyRule,
}

impl Default for Style {
    fn default() -> Self {
        Style {
            sweep_hz: Some(LIGHT_SWEEP_HZ),
            mid_dip_db: DEFAULT_MID_DIP_DB,
            mid_dip: MidDip::Incoming,
            high_swap: HighSwap::On,
            phrases: Phrases::Follow,
            bars: Bars::Auto,
            key_rule: KeyRule::Ignore,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_defaults_are_the_manifests() {
        // kopuz-plugin.toml: sweep light, mid-dip -6 on the next track, high swap on,
        // phrases on, bars auto, any key.
        assert_eq!(
            Style::default(),
            Style {
                sweep_hz: Some(LIGHT_SWEEP_HZ),
                mid_dip_db: DEFAULT_MID_DIP_DB,
                mid_dip: MidDip::Incoming,
                high_swap: HighSwap::On,
                phrases: Phrases::Follow,
                bars: Bars::Auto,
                key_rule: KeyRule::Ignore,
            }
        );
        assert_eq!(LIGHT_SWEEP_HZ, 300.);
        assert_eq!(DEFAULT_MID_DIP_DB, -6.);
    }

    #[test]
    fn no_fields_are_the_defaults() {
        let style: Style = serde_norway::from_str("{}").expect("parses");
        assert_eq!(style, Style::default());
    }

    #[test]
    fn every_field_is_read_by_its_kebab_name() {
        let text = "sweep-hz: 800\nmid-dip-db: -9\nmid-dip: outgoing\nhigh-swap: off\n\
                    phrases: ignore\nbars: !fixed 16\nkey-rule: match\n";
        let style: Style = serde_norway::from_str(text).expect("parses");
        assert_eq!(
            style,
            Style {
                sweep_hz: Some(800.),
                mid_dip_db: -9.,
                mid_dip: MidDip::Outgoing,
                high_swap: HighSwap::Off,
                phrases: Phrases::Ignore,
                bars: Bars::Fixed(16),
                key_rule: KeyRule::Match,
            }
        );
    }

    #[test]
    fn a_style_round_trips_as_yaml() {
        let style = Style {
            sweep_hz: None,
            bars: Bars::Fixed(8),
            ..Style::default()
        };
        let text = serde_norway::to_string(&style).expect("serialises");
        assert_eq!(
            serde_norway::from_str::<Style>(&text).expect("parses"),
            style
        );
    }
}
