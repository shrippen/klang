//! How a mix sounds. A missing field takes the default.

use std::fmt;

use serde::de::{EnumAccess, IgnoredAny, MapAccess, VariantAccess, Visitor};
use serde::{Deserialize, Deserializer, Serialize};

const LIGHT_SWEEP_HZ: f32 = 300.;
const DEFAULT_MID_DIP_DB: f32 = -6.;

/// Whose mids make room: B's until the swap, or A's while B comes in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum MidDip {
    #[default]
    Incoming,
    Outgoing,
}

/// Whether A's highs fade out in the second half, leaving B's hats alone.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum HighSwap {
    #[default]
    On,
    Off,
}

/// Whether the mix starts where A's outro starts and lasts as long as B's intro.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Phrases {
    #[default]
    Follow,
    Ignore,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Bars {
    /// Chosen from the two tracks' loudness.
    #[default]
    Auto,
    Fixed(usize),
}

/// Read by hand, because `known` cannot read the YAML tag of `!fixed 8`: a later klang's
/// word or tag reads as `Auto`. Also reads JSON's `{"fixed": 8}`.
impl<'de> Deserialize<'de> for Bars {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Bars, D::Error> {
        from.deserialize_any(BarsWord)
    }
}

const FIXED: &str = "fixed";

struct BarsWord;

impl<'de> Visitor<'de> for BarsWord {
    type Value = Bars;

    fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str("a length of the mix")
    }

    /// `auto`, or a word this klang does not know.
    fn visit_str<E>(self, _: &str) -> Result<Bars, E> {
        Ok(Bars::Auto)
    }

    fn visit_enum<A: EnumAccess<'de>>(self, data: A) -> Result<Bars, A::Error> {
        let (name, value) = data.variant::<String>()?;
        if name == FIXED {
            return value.newtype_variant().map(Bars::Fixed);
        }

        value.newtype_variant::<IgnoredAny>()?;
        Ok(Bars::Auto)
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Bars, A::Error> {
        let mut bars = Bars::Auto;
        while let Some(name) = map.next_key::<String>()? {
            if name == FIXED {
                bars = Bars::Fixed(map.next_value()?);
                continue;
            }

            map.next_value::<IgnoredAny>()?;
        }
        Ok(bars)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum KeyRule {
    #[default]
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
    #[serde(deserialize_with = "klang_dsp::known")]
    pub mid_dip: MidDip,
    #[serde(deserialize_with = "klang_dsp::known")]
    pub high_swap: HighSwap,
    #[serde(deserialize_with = "klang_dsp::known")]
    pub phrases: Phrases,
    pub bars: Bars,
    #[serde(deserialize_with = "klang_dsp::known")]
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
        // Sweep light, mid-dip -6 on the next track, high swap on,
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
