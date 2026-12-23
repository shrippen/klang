//! One ride as a window's item sees it: what QML says, taken into the engine's words, and
//! whether a new picture is due. No Qt, no card.
//!
//! ```text
//!  stops, line, spectrum (JSON), levels ──► Journey ──► Ride (line, motion, lean)
//!                                              └──────► Ear  (what is heard)
//! ```

use std::collections::HashMap;
use std::time::Instant;

use klang_buehne::glam::Vec2;
use klang_buehne::picture::Picture;
use klang_buehne::ride::Ride;
use klang_buehne::ride::track::{Motion, Stop};
use klang_buehne::ride::world::Kind;
use klang_buehne::scene::{Scene, Setting};
use klang_buehne::sound::{Ear, Heard};
use serde_json::Value;

use crate::worlds::{self, Song};

/// Seconds the picture still moves after the music stopped: the lights come to rest.
const SETTLE: f32 = 1.5;
/// The most one step goes on, and what the first after a rest takes, in s.
const MAX_STEP: f32 = 0.5;
const FIRST_STEP: f32 = 1.0 / 60.0;

/// The loudness QML passes on.
#[derive(Clone, Copy, Default)]
pub(crate) struct Levels {
    pub(crate) level: f32,
    pub(crate) low: f32,
    pub(crate) mid: f32,
    pub(crate) high: f32,
    pub(crate) beats: i32,
}

pub(crate) struct Journey {
    pub(crate) ride: Ride,
    pub(crate) ear: Ear,
    heard: Heard,
    /// The texts as last told: parsed only when they change.
    told: [String; 3],
    titles: HashMap<i32, String>,
    /// Pictures that wait to be put on the stage.
    pub(crate) pictures: Vec<(usize, Picture)>,
    /// Something changed that shows, music or not.
    pub(crate) dirty: bool,
    settle: f32,
    /// When the last picture was drawn, and how long that took.
    pub(crate) drawn: Option<(Instant, f32)>,
    /// The last step left something moving: the time since then counts.
    moved: bool,
    /// Pictures drawn so far.
    pub(crate) frames: u32,
}

/// Which of the three texts.
#[derive(Clone, Copy)]
pub(crate) enum Text {
    Stops,
    Line,
    Spectrum,
}

fn number(value: &Value) -> Option<f32> {
    value.as_f64().map(|n| n as f32)
}

fn key(value: &Value) -> Option<i32> {
    value.as_i64().and_then(|n| i32::try_from(n).ok())
}

fn song(value: &Value) -> Song {
    let listed = value["genres"].as_array().into_iter().flatten();
    let mut genres: Vec<String> = listed
        .chain([&value["genre"]])
        .filter_map(|g| g.as_str().map(str::to_string))
        .collect();
    // The single genre is usually one of the list: it counts once.
    genres.sort();
    genres.dedup();
    Song {
        id: value["id"].as_str().unwrap_or_default().to_string(),
        genres,
        bpm: number(&value["bpm"]).unwrap_or(0.0),
        energy: number(&value["energy"]),
        valence: number(&value["valence"]),
    }
}

impl Default for Journey {
    fn default() -> Self {
        Self {
            ride: Ride::default(),
            ear: Ear::default(),
            heard: Heard::default(),
            told: Default::default(),
            titles: HashMap::new(),
            pictures: Vec::new(),
            dirty: true,
            settle: 0.0,
            drawn: None,
            moved: false,
            frames: 0,
        }
    }
}

impl Journey {
    /// Takes a text QML told; broken JSON reads as nothing.
    pub(crate) fn tell(&mut self, which: Text, text: &str) {
        if self.told[which as usize] == text {
            return;
        }
        self.told[which as usize] = text.to_string();
        let value: Value = serde_json::from_str(text).unwrap_or_default();
        match which {
            Text::Stops => self.stops(&value),
            Text::Line => self.line(&value),
            Text::Spectrum => self.spectrum(&value),
        }
    }

    /// `[{key, id, title, genre, genres, bpm, energy, valence}]`
    fn stops(&mut self, value: &Value) {
        let entries = value.as_array().into_iter().flatten();
        let known: Vec<(i32, &Value)> =
            entries.filter_map(|e| Some((key(&e["key"])?, e))).collect();
        let songs: Vec<Song> = known.iter().map(|(_, e)| song(e)).collect();

        self.titles = known
            .iter()
            .map(|(key, e)| (*key, e["title"].as_str().unwrap_or_default().to_string()))
            .collect();
        self.ride.line.stops = known
            .iter()
            .zip(worlds::assign(&songs))
            .map(|((key, _), kind)| Stop { key: *key, kind })
            .collect();
        self.dirty = true;
    }

    /// `{current, left, again, bpm}`
    fn line(&mut self, value: &Value) {
        let line = &mut self.ride.line;
        let current = key(&value["current"]);
        let again = value["again"].as_bool().unwrap_or(false);
        // `left` runs all the time: it alone shows nothing new on a standing picture.
        self.dirty |= (current, again) != (line.current, line.again);

        (line.current, line.again) = (current, again);
        line.left = number(&value["left"]);
        line.bpm = number(&value["bpm"]);
    }

    fn spectrum(&mut self, value: &Value) {
        self.heard.bands.fill(0.0);
        let values = value.as_array().into_iter().flatten();
        for (band, value) in self.heard.bands.iter_mut().zip(values) {
            *band = number(value).unwrap_or(0.0);
        }
    }

    pub(crate) fn hears(&mut self, levels: Levels, running: bool) {
        if self.heard.running && !running {
            self.settle = SETTLE;
        }
        self.heard.level = levels.level;
        self.heard.low = levels.low;
        self.heard.mid = levels.mid;
        self.heard.high = levels.high;
        self.heard.beats = levels.beats;
        self.heard.running = running;
        self.ride.line.running = running;
    }

    /// Whether the person wants motion, and where they lean.
    pub(crate) fn looks(&mut self, motion: Motion, lean: Vec2) {
        self.dirty |= motion != self.ride.motion;
        self.ride.motion = motion;
        self.ride.leans_to = match motion {
            Motion::Full => lean.clamp(Vec2::splat(-0.5), Vec2::splat(0.5)),
            Motion::Reduced => Vec2::ZERO,
        };
    }

    /// Another picture will be due after this one, without anybody saying anything.
    pub(crate) fn alive(&self) -> bool {
        let playing = self.heard.running || self.settle > 0.0;
        (playing && self.ride.motion == Motion::Full) || self.ride.restless()
    }

    /// A picture taken now would differ from the last.
    pub(crate) fn due(&self) -> bool {
        self.dirty || self.alive()
    }

    /// How far to go on, `since` s after the last picture: after a rest there is no time to
    /// make up for.
    pub(crate) fn pace(&self, since: Option<f32>) -> f32 {
        let since = since.filter(|_| self.moved);
        since.map_or(FIRST_STEP, |since| since.min(MAX_STEP))
    }

    /// Nobody sees the picture: the time until somebody does is not made up for.
    pub(crate) fn rest(&mut self) {
        self.moved = false;
    }

    /// Goes on by `seconds`.
    pub(crate) fn step(&mut self, seconds: f32) -> Setting {
        if self.heard.running {
            let left = &mut self.ride.line.left;
            *left = left.map(|l| (l - seconds).max(0.0));
        }
        self.settle = (self.settle - seconds).max(0.0);
        self.dirty = false;
        self.ear.hear(&self.heard, seconds);
        let setting = self.ride.step(seconds, &self.ear.sound);
        self.moved = self.alive();
        setting
    }

    /// The name to paint on a sign, once: its slot and the song's title.
    pub(crate) fn sign(&mut self) -> Option<(usize, &str)> {
        let (slot, key) = self.ride.sign_wanted()?;
        Some((slot, self.titles.get(&key).map_or("", String::as_str)))
    }

    /// The world of the song heard.
    pub(crate) fn world(&self) -> Option<Kind> {
        let line = &self.ride.line;
        let heard = line.stops.iter().find(|s| Some(s.key) == line.current);
        heard.map(|s| s.kind)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const STOPS: &str = r#"[
        {"key": 1, "id": "a", "title": "One", "genre": "Metal", "genres": ["Metal"]},
        {"key": 2, "id": "b", "title": "Two", "genre": "Ambient", "bpm": 70}
    ]"#;
    const FRAME: f32 = 1.0 / 60.0;

    fn told(line: &str) -> Journey {
        let mut journey = Journey::default();
        journey.tell(Text::Stops, STOPS);
        journey.tell(Text::Line, line);
        journey
    }

    /// Steps until nothing moves any more; false after a minute.
    fn comes_to_rest(journey: &mut Journey) -> bool {
        (0..3600).any(|_| {
            journey.step(FRAME);
            !journey.due()
        })
    }

    #[test]
    fn the_queue_becomes_stops_with_worlds() {
        let journey = told(r#"{"current": 2, "left": 40.5, "again": true, "bpm": 70}"#);
        let line = &journey.ride.line;
        let kinds: Vec<Kind> = line.stops.iter().map(|s| s.kind).collect();
        assert_eq!(kinds, [Kind::Mine, Kind::Hole]);
        assert_eq!((line.current, line.left), (Some(2), Some(40.5)));
        assert!(line.again && line.bpm == Some(70.0));
        assert_eq!(journey.world(), Some(Kind::Hole));
    }

    #[test]
    fn broken_texts_read_as_nothing() {
        let mut journey = told(r#"{"current": 1}"#);
        for text in [
            "",
            "{",
            "null",
            "7",
            r#"[{"id": "no key"}, 3, {"key": 9e99}]"#,
        ] {
            journey.tell(Text::Stops, text);
            journey.tell(Text::Line, text);
            journey.tell(Text::Spectrum, text);
            assert!(journey.ride.line.stops.is_empty(), "{text}");
            assert_eq!(journey.ride.line.current, None, "{text}");
            journey.step(FRAME);
        }
        journey.tell(Text::Spectrum, r#"[0.5, "x", 1]"#);
        assert_eq!(journey.heard.bands[..4], [0.5, 0.0, 1.0, 0.0]);
    }

    #[test]
    fn paused_the_picture_comes_to_rest() {
        let mut journey = told(r#"{"current": 1, "left": 100}"#);
        journey.hears(Levels::default(), true);
        journey.step(FRAME);
        assert!(journey.alive());

        journey.hears(Levels::default(), false);
        assert!(comes_to_rest(&mut journey));
    }

    #[test]
    fn a_rest_is_not_made_up_for() {
        let mut journey = told(r#"{"current": 1, "left": 100}"#);
        journey.hears(Levels::default(), true);
        journey.step(FRAME);
        assert_eq!(journey.pace(Some(3.0)), MAX_STEP);

        journey.hears(Levels::default(), false);
        assert!(comes_to_rest(&mut journey));
        journey.hears(Levels::default(), true);
        assert_eq!(journey.pace(Some(3.0)), FIRST_STEP);
    }

    #[test]
    fn unseen_time_is_not_made_up_for() {
        let mut journey = told(r#"{"current": 1, "left": 100}"#);
        journey.hears(Levels::default(), true);
        journey.step(FRAME);

        journey.rest();
        assert_eq!(journey.pace(Some(3.0)), FIRST_STEP);
    }

    #[test]
    fn with_reduced_motion_only_a_change_is_drawn() {
        let mut journey = told(r#"{"current": 1, "left": 100}"#);
        journey.looks(Motion::Reduced, Vec2::ONE);
        journey.hears(Levels::default(), true);
        assert!(comes_to_rest(&mut journey));

        // Time going by is no change; another song is.
        journey.tell(Text::Line, r#"{"current": 1, "left": 99}"#);
        assert!(!journey.due());
        journey.tell(Text::Line, r#"{"current": 2, "left": 99}"#);
        assert!(journey.due());
        assert!(comes_to_rest(&mut journey));
    }
}
