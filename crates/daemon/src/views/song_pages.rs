//! What the pages of a single song get: its words, waveform and bar grid.

use klang_player::{FineWave, Line, Lyrics, SongBeats};
use serde_json::{Value, json};

/// dB for ten times the amplitude.
const DB_PER_TENFOLD: f32 = 20.0;

/// {id, lines: [{at, text, words, also}]}: the words of song `id`; `at` is null in a text
/// without times. `words` [{text, at, end}] joined are `text`, empty where only the line is
/// timed. `also` {translations: [{lang, text}], pronunciation or null}.
pub(crate) fn lyrics(id: &str, of: &Lyrics) -> Value {
    let lines: Vec<_> = of.lines.iter().map(lyrics_line).collect();
    json!({"id": id, "lines": lines})
}

fn lyrics_line(line: &Line) -> Value {
    let words = line.words.iter();
    let words = words.map(|w| json!({"text": w.text, "at": w.at_s, "end": w.end_s}));
    let translations = line.also.translations.iter();
    let translations = translations.map(|t| json!({"lang": t.lang, "text": t.text}));

    json!({
        "at": line.at_s,
        "text": line.text,
        "words": words.collect::<Vec<_>>(),
        "also": {
            "translations": translations.collect::<Vec<_>>(),
            "pronunciation": line.also.pronunciation,
        },
    })
}

/// {id, points: [0..1]}: the loudness of song `id` over its length.
pub(crate) fn wave(id: &str, points: &[f32]) -> Value {
    json!({"id": id, "points": points})
}

/// {id, rate, low, mid, high}: the loudness of song `id` in three bands, `rate` values a
/// second, each string a character a value (see `klang_player::FineWave`); empty strings
/// for a song without.
pub(crate) fn fine_wave(id: &str, fine: Option<&FineWave>) -> Value {
    let Some(fine) = fine else {
        return json!({"id": id, "rate": 0, "low": "", "mid": "", "high": ""});
    };
    json!({"id": id, "rate": fine.rate, "low": fine.low, "mid": fine.mid, "high": fine.high})
}

/// {id, bpm, bars: [seconds], loudness: [0..1], unsure: [index]}: where each bar of song `id`
/// begins and how loud it is, the loudest 1; no bars without a grid. The count slipped around
/// the bars named in `unsure`: they are beats, no bar starts to go by.
pub(crate) fn grid(id: &str, beats: Option<&SongBeats>) -> Value {
    let Some(beats) = beats else {
        return json!({"id": id, "bpm": 0, "bars": [], "loudness": [], "unsure": []});
    };
    let loudest = beats.loudness_db.iter().copied().fold(f32::MIN, f32::max);
    // Amplitude, as the waveform shows it: -6 dB is half as tall.
    let share = |db: &f32| 10f32.powf((db - loudest) / DB_PER_TENFOLD);
    let loudness: Vec<f32> = beats.loudness_db.iter().map(share).collect();

    json!({
        "id": id,
        "bpm": beats.bpm,
        "bars": beats.downbeats,
        "loudness": loudness,
        "unsure": beats.doubted,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lyrics_name_their_song_and_keep_the_times() {
        let line = |at_s, text: &str| klang_player::Line {
            at_s,
            text: text.into(),
            ..Default::default()
        };
        let mut first = line(Some(1.5), "One");
        first.words = vec![klang_player::Word {
            text: "One".into(),
            at_s: 1.5,
            end_s: None,
        }];
        first.also.translations = vec![klang_player::Translation {
            lang: "deu".into(),
            text: "Eins".into(),
        }];
        first.also.pronunciation = Some("wan".into());

        let words = Lyrics {
            lines: vec![first, line(None, "")],
        };
        assert_eq!(
            super::lyrics("a", &words),
            json!({"id": "a", "lines": [
                {"at": 1.5, "text": "One", "words": [{"text": "One", "at": 1.5, "end": null}],
                    "also": {"translations": [{"lang": "deu", "text": "Eins"}], "pronunciation": "wan"}},
                {"at": null, "text": "", "words": [],
                    "also": {"translations": [], "pronunciation": null}},
            ]})
        );
    }

    #[test]
    fn a_wave_names_its_song() {
        assert_eq!(
            super::wave("a", &[0.5, 1.0]),
            json!({"id": "a", "points": [0.5, 1.0]})
        );
    }

    #[test]
    fn a_grid_names_its_song_and_scales_its_bars_to_the_loudest() {
        let beats = SongBeats {
            bpm: 120.0,
            confidence: 0.9,
            downbeats: vec![0.5, 2.5],
            loudness_db: vec![-32.0, -12.0],
            doubted: vec![1],
            keys: Vec::new(),
        };
        assert_eq!(
            super::grid("a", Some(&beats)),
            json!({"id": "a", "bpm": 120.0, "bars": [0.5, 2.5], "loudness": [0.1_f32, 1.0], "unsure": [1]})
        );
        assert_eq!(
            super::grid("a", None),
            json!({"id": "a", "bpm": 0, "bars": [], "loudness": [], "unsure": []})
        );
    }
}
