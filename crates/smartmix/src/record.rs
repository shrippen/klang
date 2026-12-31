//! The analysis of one track end, for the player to keep (as YAML).

use serde::{Deserialize, Serialize};

use crate::key::Key;

/// The beat grid at one end of a track.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EndBeats {
    pub bpm: f32,
    pub confidence: f32,
    pub residual_ms: f32,
    /// 0..=1, how sure the bar's first beat is; see `beat::Beats`.
    pub downbeat_confidence: f32,
    pub key: Option<Key>,
    /// How far `key` fits ahead of the best key it does not mix with; 0 without a key.
    #[serde(default)]
    pub key_margin: f32,
    /// Seconds into the track, ascending.
    pub downbeats: Vec<f64>,
    /// RMS in dBFS of each bar, from one downbeat to the next.
    pub loudness_db: Vec<f32>,
}

#[cfg(test)]
impl EndBeats {
    /// A plain grid for tests to vary with `..`: 120 bpm, sure, no key,
    /// no bars.
    pub fn fixture() -> EndBeats {
        EndBeats {
            bpm: 120.,
            confidence: 1.,
            residual_ms: 5.,
            downbeat_confidence: 1.,
            key: None,
            key_margin: 0.,
            downbeats: vec![],
            loudness_db: vec![],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::key::Mode;

    #[test]
    fn beats_round_trip_as_yaml() {
        let beats = EndBeats {
            bpm: 127.5,
            confidence: 0.75,
            residual_ms: 4.25,
            downbeat_confidence: 0.5,
            key: Some(Key {
                tonic: 9,
                mode: Mode::Minor,
            }),
            key_margin: 0.25,
            downbeats: vec![10.5, 12.375, 14.25],
            loudness_db: vec![-14.5, -12.],
        };
        let text = serde_norway::to_string(&beats).expect("serialises");
        let back: EndBeats = serde_norway::from_str(&text).expect("parses");
        assert_eq!(back, beats);
    }
}
