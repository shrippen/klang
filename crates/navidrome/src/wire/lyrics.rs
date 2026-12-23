//! `getLyricsBySongId` with `enhanced`: texts of several kinds, lines and their words.

use serde::Deserialize;

use super::MS_PER_S;
use crate::model::{Line, Lyrics, Translation, Word};

/// Kinds of text; one without a kind is the song's own.
const MAIN: &str = "main";
const TRANSLATION: &str = "translation";
const PRONUNCIATION: &str = "pronunciation";

/// Lines of two texts this close in time say the same.
const NEAR_S: f64 = 0.5;

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(crate) struct RawLyrics {
    kind: String,
    lang: String,
    synced: bool,
    /// Milliseconds the times come earlier than they say.
    offset: f64,
    line: Vec<RawLine>,
    cue_line: Vec<RawCueLine>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct RawLine {
    /// Milliseconds into the song.
    start: Option<f64>,
    end: Option<f64>,
    value: String,
}

/// The words of one voice in one line.
#[derive(Deserialize, Default)]
#[serde(default)]
struct RawCueLine {
    /// Into `line`.
    index: Option<usize>,
    end: Option<f64>,
    value: String,
    cue: Vec<RawCue>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct RawCue {
    start: Option<f64>,
    end: Option<f64>,
    /// First and last byte of the word in the cue line's `value`.
    byte_start: Option<i64>,
    byte_end: Option<i64>,
}

impl RawLyrics {
    fn has_words(&self) -> bool {
        self.line.iter().any(|line| !line.value.trim().is_empty())
    }

    fn is_timed(&self) -> bool {
        self.synced && self.line.iter().all(|line| line.start.is_some())
    }

    fn is_main(&self) -> bool {
        self.kind.is_empty() || self.kind == MAIN
    }

    /// Second of the song for a time of this text.
    fn second(&self, ms: f64) -> f64 {
        ((ms - self.offset) / MS_PER_S).max(0.0)
    }

    fn lines(&self) -> Vec<Line> {
        let timed = self.is_timed();
        let one = |(index, raw): (usize, &RawLine)| {
            let line = Line {
                at_s: raw.start.filter(|_| timed).map(|ms| self.second(ms)),
                text: raw.value.clone(),
                ..Line::default()
            };

            if !timed {
                return line;
            }
            self.with_words(line, index, raw.end)
        };

        self.line.iter().enumerate().map(one).collect()
    }

    /// The line with its words' times, if the server has them and their offsets hold. Of
    /// several voices the first is the main one: its text is the line, the others are left
    /// out.
    fn with_words(&self, mut line: Line, index: usize, end: Option<f64>) -> Line {
        let mut voices = self.cue_line.iter().filter(|c| c.index == Some(index));
        let Some(voice) = voices.next() else {
            return line;
        };
        // With one voice a text other than the line's is not to be trusted.
        if voice.value != line.text && voices.next().is_none() {
            return line;
        }
        let Some(words) = self.words(voice, voice.end.or(end)) else {
            return line;
        };

        line.text = voice.value.clone();
        line.words = words;
        line
    }

    /// The voice's text cut where each cue begins; text between cues goes with the word
    /// before it, text before the first with that one. None if an offset is off.
    fn words(&self, voice: &RawCueLine, end: Option<f64>) -> Option<Vec<Word>> {
        let mut cuts = Vec::with_capacity(voice.cue.len());
        let mut free = 0;
        for cue in &voice.cue {
            let from = usize::try_from(cue.byte_start?).ok()?;
            let past = usize::try_from(cue.byte_end?).ok()?.checked_add(1)?;
            let text = &voice.value;
            if from < free || past <= from {
                return None;
            }
            if !text.is_char_boundary(from) || !text.is_char_boundary(past) {
                return None;
            }

            cuts.push((from, cue.start?, cue.end));
            free = past;
        }

        let mut words = Vec::with_capacity(cuts.len());
        for (at, &(from, start, cue_end)) in cuts.iter().enumerate() {
            let from = if at == 0 { 0 } else { from };
            let next = cuts.get(at + 1);
            let to = next.map_or(voice.value.len(), |cut| cut.0);
            // The last word ends with its line at the latest.
            let cue_end = cue_end.or(end.filter(|_| next.is_none()));

            words.push(Word {
                text: voice.value[from..to].to_string(),
                at_s: self.second(start),
                end_s: cue_end.map(|ms| self.second(ms)),
            });
        }

        Some(words).filter(|words| !words.is_empty())
    }
}

/// The line of `other` that says what line `index` of `count` says: the nearest in time;
/// where a text has no times the one at the same place, if both have as many lines.
fn beside<'a>(line: &Line, index: usize, count: usize, other: &'a [Line]) -> Option<&'a str> {
    let gap = |o: &Line| Some((o.at_s? - line.at_s?).abs());
    let near = other
        .iter()
        .filter_map(|o| Some((gap(o)?, o)))
        .filter(|(gap, _)| *gap <= NEAR_S)
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, o)| o);
    let by_place = |o: &&Line| other.len() == count && gap(o).is_none();
    let found = near.or_else(|| other.get(index).filter(by_place));

    let text = found?.text.as_str();
    Some(text).filter(|text| !text.trim().is_empty())
}

/// Puts translations and transcription beside the lines of the text they belong to.
fn add_also(lines: &mut [Line], others: &[RawLyrics]) {
    let count = lines.len();
    for other in others {
        let theirs = other.lines();
        for (index, line) in lines.iter_mut().enumerate() {
            // Nothing is sung: nothing to translate.
            if line.text.trim().is_empty() {
                continue;
            }
            let Some(text) = beside(line, index, count, &theirs) else {
                continue;
            };

            match other.kind.as_str() {
                TRANSLATION => line.also.translations.push(Translation {
                    lang: other.lang.clone(),
                    text: text.to_string(),
                }),
                PRONUNCIATION if line.also.pronunciation.is_none() => {
                    line.also.pronunciation = Some(text.to_string());
                }
                _ => {}
            }
        }
    }
}

/// The first timed text with words, else the first with words, else none; other kinds of
/// text stand beside its lines.
pub(crate) fn best_lyrics(mut raw: Vec<RawLyrics>) -> Lyrics {
    raw.retain(RawLyrics::has_words);
    let (main, others): (Vec<_>, Vec<_>) = raw.into_iter().partition(RawLyrics::is_main);
    let timed = main.iter().position(RawLyrics::is_timed).unwrap_or(0);
    let Some(best) = main.get(timed) else {
        return Lyrics::default();
    };

    let mut lines = best.lines();
    add_also(&mut lines, &others);
    Lyrics { lines }
}
