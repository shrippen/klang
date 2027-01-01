//! The JSON of AudioMuse-AI and its mapping to the public types.

use klang_dsp::{Bands, DeckCurves, Plan};
use serde::Deserialize;

use crate::error::Error;

/// How AudioMuse-AI's Smart Fade mixes one pair (the `type` of its answer).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FadeStyle {
    BeatMix,
    BeatRise,
    PercussionMix,
    EqBlend,
    FilterRise,
    VocalHandoff,
    Crossfade,
    /// A name this client does not know, e.g. from a newer server.
    Other,
}

impl FadeStyle {
    fn named(name: &str) -> FadeStyle {
        match name {
            "beat_mix" => FadeStyle::BeatMix,
            "beat_rise" => FadeStyle::BeatRise,
            "percussion_mix" => FadeStyle::PercussionMix,
            "eq_blend" => FadeStyle::EqBlend,
            "filter_rise" => FadeStyle::FilterRise,
            "vocal_handoff" => FadeStyle::VocalHandoff,
            "crossfade" => FadeStyle::Crossfade,
            _ => FadeStyle::Other,
        }
    }

    /// The server's name for it; "other" for an unknown style.
    pub fn name(self) -> &'static str {
        match self {
            FadeStyle::BeatMix => "beat_mix",
            FadeStyle::BeatRise => "beat_rise",
            FadeStyle::PercussionMix => "percussion_mix",
            FadeStyle::EqBlend => "eq_blend",
            FadeStyle::FilterRise => "filter_rise",
            FadeStyle::VocalHandoff => "vocal_handoff",
            FadeStyle::Crossfade => "crossfade",
            FadeStyle::Other => "other",
        }
    }
}

/// The server's plan for a pair, with what it says about it.
#[derive(Debug, Clone, PartialEq)]
pub struct ServerPlan {
    pub plan: Plan,
    pub style: FadeStyle,
    /// Beats per minute of the outgoing song at the mix, as the server measured.
    pub tempo_from: Option<f64>,
    /// The same for the incoming song.
    pub tempo_to: Option<f64>,
}

/// A song AudioMuse-AI called close, with its distance (smaller is closer).
#[derive(Debug, Clone, PartialEq)]
pub struct Neighbour {
    pub id: String,
    pub distance: f32,
}

/// What AudioMuse-AI heard in one song. Labels come strongest first, as sent.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Score {
    pub id: String,
    /// Beats per minute.
    pub tempo: Option<f32>,
    pub energy: Option<f32>,
    pub key: Option<String>,
    pub scale: Option<String>,
    /// The six moods: danceable, sad, ...
    pub moods: Vec<(String, f32)>,
    /// Genre and style tags.
    pub genres: Vec<(String, f32)>,
}

pub(crate) fn read<'a, T: Deserialize<'a>>(body: &'a [u8]) -> Result<T, Error> {
    serde_json::from_slice(body).map_err(|_| Error::Malformed)
}

#[derive(Deserialize)]
struct FoundPath {
    path: Vec<Step>,
}

#[derive(Deserialize)]
struct Step {
    item_id: String,
}

/// The song ids of a `find_path` answer, both ends among them.
pub(crate) fn found_path(body: &[u8]) -> Result<Vec<String>, Error> {
    let found: FoundPath = read(body)?;

    Ok(found.path.into_iter().map(|step| step.item_id).collect())
}

/// Whether the body is an error AudioMuse-AI words itself: `{"error": ...}`.
pub(crate) fn is_error(body: &[u8]) -> bool {
    read::<serde_json::Value>(body).is_ok_and(|value| value.get("error").is_some())
}

/// Whether such an error's words hold `part`.
pub(crate) fn error_says(body: &[u8], part: &str) -> bool {
    let value = read::<serde_json::Value>(body);
    value.is_ok_and(|value| {
        value["error"]
            .as_str()
            .is_some_and(|why| why.contains(part))
    })
}

#[derive(Deserialize)]
struct Hit {
    item_id: String,
}

#[derive(Deserialize)]
struct Described {
    results: Vec<Hit>,
}

#[derive(Deserialize)]
struct RawNeighbour {
    item_id: String,
    distance: f32,
}

#[derive(Deserialize)]
struct RawScore {
    tempo: Option<f32>,
    energy: Option<f32>,
    key: Option<String>,
    scale: Option<String>,
    mood_vector: Option<String>,
    other_features: Option<String>,
}

pub(crate) fn text_hits(body: &[u8]) -> Result<Vec<String>, Error> {
    let found: Described = read(body)?;

    Ok(found.results.into_iter().map(|hit| hit.item_id).collect())
}

pub(crate) fn neighbours(body: &[u8]) -> Result<Vec<Neighbour>, Error> {
    let found: Vec<RawNeighbour> = read(body)?;

    Ok(found
        .into_iter()
        .map(|hit| Neighbour {
            id: hit.item_id,
            distance: hit.distance,
        })
        .collect())
}

/// `"metal:0.647,heavy metal:0.542"` as label and value pairs; a piece that is not one is skipped.
pub(crate) fn labelled(text: &str) -> Vec<(String, f32)> {
    text.split(',')
        .filter_map(|piece| {
            let (label, value) = piece.rsplit_once(':')?;
            let label = label.trim();
            if label.is_empty() {
                return None;
            }
            Some((label.to_string(), value.trim().parse().ok()?))
        })
        .collect()
}

pub(crate) fn score(id: &str, body: &[u8]) -> Result<Score, Error> {
    let raw: RawScore = read(body)?;

    Ok(Score {
        id: id.to_string(),
        // Zero stands for "not measured".
        tempo: raw.tempo.filter(|tempo| *tempo > 0.),
        energy: raw.energy,
        key: raw.key,
        scale: raw.scale,
        moods: labelled(raw.other_features.as_deref().unwrap_or_default()),
        genres: labelled(raw.mood_vector.as_deref().unwrap_or_default()),
    })
}

#[derive(Deserialize)]
struct RawFade {
    item_id: String,
    fade_in_seconds: Option<f64>,
    fade_out_seconds: Option<f64>,
}

#[derive(Deserialize)]
struct FadeAnswer {
    results: Vec<RawFade>,
}

/// Where `from` may fade out and `to` in, in seconds.
pub(crate) fn fade_points(body: &[u8], from: &str, to: &str) -> Result<(f64, f64), Error> {
    let found: FadeAnswer = read(body)?;
    let find = |id: &str| found.results.iter().find(|row| row.item_id == id);
    let out = find(from).and_then(|row| row.fade_out_seconds);
    let enter = find(to).and_then(|row| row.fade_in_seconds);

    out.zip(enter).ok_or(Error::Unknown)
}

#[derive(Deserialize)]
struct RawBands {
    high_hz: f32,
    mid_hz: f32,
    mid_q: f32,
    bass_hz: f32,
}

#[derive(Deserialize)]
struct Curves {
    speed: Vec<f32>,
    volume: Vec<f32>,
    high_db: Vec<f32>,
    mid_db: Vec<f32>,
    bass_db: Vec<f32>,
}

#[derive(Deserialize)]
struct Outgoing {
    #[serde(flatten)]
    curves: Curves,
}

#[derive(Deserialize)]
struct Incoming {
    start: f64,
    #[serde(flatten)]
    curves: Curves,
    #[serde(default)]
    highpass_hz: Option<Vec<f32>>,
}

#[derive(Deserialize, Default)]
struct Info {
    tempo_from: Option<f64>,
    tempo_to: Option<f64>,
}

#[derive(Deserialize)]
struct RawTransition {
    // Only for the report: null or missing must not cost the plan.
    #[serde(rename = "type", default)]
    style: Option<String>,
    #[serde(default)]
    info: Option<Info>,
    start: f64,
    duration: f64,
    step: f64,
    filters: RawBands,
    from: Outgoing,
    to: Incoming,
}

impl Curves {
    fn deck(self, highpass_hz: Option<Vec<f32>>) -> DeckCurves {
        DeckCurves {
            volume: self.volume,
            speed: self.speed,
            high_db: self.high_db,
            mid_db: self.mid_db,
            bass_db: self.bass_db,
            highpass_hz,
        }
    }

    /// Every curve as long as the first; at least one sample.
    fn aligned(&self, highpass_hz: Option<&Vec<f32>>) -> bool {
        let mut lengths = vec![
            self.volume.len(),
            self.high_db.len(),
            self.mid_db.len(),
            self.bass_db.len(),
        ];
        lengths.extend(highpass_hz.map(Vec::len));

        !self.speed.is_empty() && lengths.iter().all(|length| *length == self.speed.len())
    }
}

/// The plan in the player's terms. AudioMuse-AI's gains are left out, as
/// ReplayGain levels the songs.
pub(crate) fn plan(body: &[u8]) -> Result<ServerPlan, Error> {
    let raw: RawTransition = read(body)?;
    let highpass = raw.to.highpass_hz.as_ref();
    let aligned = raw.from.curves.aligned(None) && raw.to.curves.aligned(highpass);
    if !(raw.step > 0. && raw.step.is_finite() && aligned) {
        return Err(Error::Malformed);
    }

    let info = raw.info.unwrap_or_default();
    let plan = Plan {
        pitch: None,
        start: raw.start,
        length: raw.duration,
        entry: raw.to.start,
        step: raw.step,
        bands: Bands {
            high_hz: raw.filters.high_hz,
            mid_hz: raw.filters.mid_hz,
            mid_q: raw.filters.mid_q,
            bass_hz: raw.filters.bass_hz,
        },
        outgoing: raw.from.curves.deck(None),
        incoming: raw.to.curves.deck(raw.to.highpass_hz),
    };

    Ok(ServerPlan {
        plan,
        style: FadeStyle::named(raw.style.as_deref().unwrap_or_default()),
        tempo_from: info.tempo_from,
        tempo_to: info.tempo_to,
    })
}
