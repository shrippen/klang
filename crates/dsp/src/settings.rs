//! What the person sets for the sound, shared by every mode. Stored as YAML by the player.

use serde::{Deserialize, Serialize};

use crate::layout::Layout;
use crate::magic::Variant;
use crate::{known, known_some};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct DspSettings {
    /// Gain before everything else, e.g. -3 to leave room for EQ boosts.
    pub preamp_db: f32,
    pub eq: EqSettings,
    /// A stage of its own beside `eq`, heard on headphones only.
    pub headphone_curve: HeadphoneCurve,
    pub compressor: CompressorSettings,
    /// Stereo width: 0 mono, 1 unchanged, 2 twice as wide.
    pub width: f32,
    #[serde(deserialize_with = "known")]
    pub crossfeed: Crossfeed,
    #[serde(deserialize_with = "known")]
    pub hearing: Hearing,
    pub upmix: UpmixSettings,
    pub limiter: LimiterSettings,
    pub magic: MagicSettings,
}

impl Default for DspSettings {
    fn default() -> Self {
        DspSettings {
            preamp_db: 0.0,
            eq: EqSettings::default(),
            headphone_curve: HeadphoneCurve::default(),
            compressor: CompressorSettings::default(),
            width: 1.0,
            crossfeed: Crossfeed::Off,
            hearing: Hearing::Speakers,
            upmix: UpmixSettings::default(),
            limiter: LimiterSettings::default(),
            magic: MagicSettings::default(),
        }
    }
}

/// Where each variant's control starts.
const MAGIC_AMOUNT: f32 = 0.5;

/// Klangzauber: one of the fixed sounds over everything, or none. Each keeps its own
/// amount, 0 to 1.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct MagicSettings {
    /// None: off.
    #[serde(deserialize_with = "known_some")]
    pub variant: Option<Variant>,
    pub room: f32,
    pub hall: f32,
    pub old_record: f32,
    pub dream: f32,
}

impl Default for MagicSettings {
    fn default() -> Self {
        MagicSettings {
            variant: None,
            room: MAGIC_AMOUNT,
            hall: MAGIC_AMOUNT,
            old_record: MAGIC_AMOUNT,
            dream: MAGIC_AMOUNT,
        }
    }
}

impl MagicSettings {
    /// The variant and amount that are heard: amount 0 while off.
    pub fn heard(&self) -> (Variant, f32) {
        match self.variant {
            None => (Variant::Room, 0.0),
            Some(Variant::Room) => (Variant::Room, self.room),
            Some(Variant::Hall) => (Variant::Hall, self.hall),
            Some(Variant::OldRecord) => (Variant::OldRecord, self.old_record),
            Some(Variant::Dream) => (Variant::Dream, self.dream),
        }
    }

    /// Whether it changes the sound.
    pub fn on(&self) -> bool {
        self.heard().1 > 0.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum FilterKind {
    #[default]
    Peak,
    LowShelf,
    HighShelf,
    LowPass,
    HighPass,
    Notch,
}

/// One parametric EQ band.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub struct Band {
    #[serde(deserialize_with = "known")]
    pub kind: FilterKind,
    pub hz: f32,
    /// Ignored by pass and notch filters.
    pub gain_db: f32,
    pub q: f32,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct EqSettings {
    pub enabled: bool,
    pub bands: Vec<Band>,
}

/// The correction of the headphones: filters and a preamp of their own, named after the
/// profile they come from.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct HeadphoneCurve {
    /// "Model · Author"; empty: none chosen, or changed by hand.
    pub name: String,
    pub preamp_db: f32,
    #[serde(flatten)]
    pub filters: EqSettings,
}

impl DspSettings {
    /// The crossfeed as heard: none on speakers, which reach both ears by themselves.
    pub fn crossfeed_heard(&self) -> Crossfeed {
        match self.hearing {
            Hearing::Headphones => self.crossfeed,
            Hearing::Speakers => Crossfeed::Off,
        }
    }

    /// The headphones' curve as heard and its preamp in dB: flat on speakers and while off.
    pub fn curve_heard(&self) -> (&EqSettings, f32) {
        static FLAT: EqSettings = EqSettings {
            enabled: false,
            bands: Vec::new(),
        };
        let curve = &self.headphone_curve;

        match self.hearing == Hearing::Headphones && curve.filters.enabled {
            true => (&curve.filters, curve.preamp_db),
            false => (&FLAT, 0.0),
        }
    }
}

/// A slow compressor for quiet listening ("night mode"), off by default.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct CompressorSettings {
    pub enabled: bool,
    pub threshold_db: f32,
    pub ratio: f32,
    pub attack_ms: f32,
    pub release_ms: f32,
    pub makeup_db: f32,
}

impl Default for CompressorSettings {
    fn default() -> Self {
        CompressorSettings {
            enabled: false,
            threshold_db: -24.0,
            ratio: 3.0,
            attack_ms: 20.0,
            release_ms: 250.0,
            makeup_db: 6.0,
        }
    }
}

/// Headphone crossfeed after Bauer: a little of each side, delayed and darkened, into the other.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Crossfeed {
    #[default]
    Off,
    Light,
    Medium,
    Strong,
}

/// How sources at a point are heard.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Hearing {
    /// Panned between the speakers.
    #[default]
    Speakers,
    /// Binaural: around the head, also behind and above.
    Headphones,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum UpmixMethod {
    /// Fixed matrix: centre from the sum, surrounds from the difference.
    Matrix,
    /// Frequency domain: per bin, what both sides share goes to the centre, what they do
    /// not share goes to the surrounds, decorrelated.
    #[default]
    Spectral,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct UpmixSettings {
    #[serde(deserialize_with = "known")]
    /// The layout to fill. Stereo means no upmix.
    pub layout: Layout,
    #[serde(deserialize_with = "known")]
    pub method: UpmixMethod,
    /// How much of the shared signal moves to the centre, 0 to 1.
    pub center: f32,
    /// Level of the surrounds in dB.
    pub surround_db: f32,
    /// Delay of the surrounds, which keeps sound in front (precedence effect).
    pub surround_delay_ms: f32,
    /// Corner of the LFE low-pass; no LFE signal when the layout has none.
    pub lfe_hz: f32,
    pub lfe_db: f32,
}

impl Default for UpmixSettings {
    fn default() -> Self {
        UpmixSettings {
            layout: Layout::Stereo,
            method: UpmixMethod::Spectral,
            center: 0.7,
            surround_db: -3.0,
            surround_delay_ms: 12.0,
            lfe_hz: 120.0,
            lfe_db: 0.0,
        }
    }
}

/// A look-ahead peak limiter at the end, so boosts and mixes never clip.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct LimiterSettings {
    pub enabled: bool,
    pub ceiling_db: f32,
    pub release_ms: f32,
}

impl Default for LimiterSettings {
    fn default() -> Self {
        LimiterSettings {
            enabled: true,
            ceiling_db: -1.0,
            release_ms: 80.0,
        }
    }
}
