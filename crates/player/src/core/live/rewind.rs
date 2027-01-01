//! A station held on tape: where on it the person listens.
//!
//! ```text
//!  oldest held ●────────────────▲───────────────● live
//!   `from`                   position          `to`
//!               following: position = to; else second the source began at + heard of it
//! ```
//! The tape itself is the runner's; the core knows only its two ends and the titles by the
//! second they arrived. Without a tape a station is as live as it comes.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

use klang_engine::{Source, Stream, Track};

use super::{AirState, Core, Effect, Piece};
use crate::tape::{Gone, TapeSpot};

/// Within this of the end counts as live.
const LIVE_SNAP_S: f64 = 2.0;
/// A pause this long ends the reception.
pub(crate) const PAUSE_MOST: Duration = Duration::from_secs(2 * 60 * 60);

/// Titles closer than this are one, the newest: a station may send them without end.
const TITLE_STEP_S: f64 = 1.0;
/// So many titles are held, the newest: over two hours about four a minute.
const TITLES_MOST: usize = 500;

/// A title, and the seconds after the oldest held at which it began.
#[derive(Debug, Clone, PartialEq)]
pub struct TitleMark {
    pub at_s: f64,
    pub title: String,
}

/// How far a station can be wound back, and how far it is.
#[derive(Debug, Clone, PartialEq)]
pub struct Taped {
    /// The second of the tape the oldest held is.
    pub from_s: f64,
    pub held_s: f64,
    pub behind_s: f64,
    pub marks: Vec<TitleMark>,
}

#[derive(Debug, Default)]
pub(super) struct Rewind {
    /// The first and last second on the tape; none without one.
    held: Option<(f64, f64)>,
    /// The second the source began at, while it does not follow the live sound.
    began: Option<f64>,
    paused_since: Option<Instant>,
    /// The reception was ended by a long pause.
    hung: bool,
    /// The place the person chose during the pause.
    chosen: Option<TapeSpot>,
    /// Why the station gave up while the tape had more to play.
    gone: Option<String>,
    titles: VecDeque<(f64, String)>,
}

impl Rewind {
    /// The second heard, `heard` seconds into the source.
    fn position(&self, heard: f64) -> Option<f64> {
        let (from, to) = self.held?;
        Some(match self.began {
            None => to,
            Some(began) => (began + heard).clamp(from, to),
        })
    }

    /// Why the station gave up for good.
    pub(super) fn gone(&self) -> Option<String> {
        self.gone.clone()
    }

    /// A title arrived, at the end of the tape.
    pub(super) fn arrived(&mut self, title: String) {
        if self.titles.back().is_some_and(|(_, last)| *last == title) {
            return;
        }
        let now = self.held.map_or(0.0, |(_, to)| to);
        let close = |(last, _): &mut (f64, String)| now - *last < TITLE_STEP_S;
        // The newer one takes the place of the older: so the next may come a second later.
        let at = self.titles.pop_back_if(close).map_or(now, |(at, _)| at);
        if self.titles.back().is_some_and(|(_, last)| *last == title) {
            return;
        }
        self.titles.push_back((at, title));
        if self.titles.len() > TITLES_MOST {
            self.titles.pop_front();
        }
    }

    /// The title of the place heard.
    fn title(&self, heard: f64) -> Option<&str> {
        let position = self.position(heard);
        let past = |(at, _): &&(f64, String)| position.is_none_or(|position| *at <= position);
        let found = self.titles.iter().rev().find(past);
        found
            .or(self.titles.front())
            .map(|(_, title)| title.as_str())
    }

    fn holds(&mut self, held: Option<(f64, f64)>) {
        self.held = held;
        let from = held.map_or(f64::MAX, |(from, _)| from);
        // The title running at the oldest held stays.
        while self.titles.len() > 1 && self.titles[1].0 <= from {
            self.titles.pop_front();
        }
    }

    fn shown(&self, heard: f64) -> Option<Taped> {
        let (from, to) = self.held?;
        let position = self.position(heard)?;
        let named = self.titles.iter().filter(|(_, title)| !title.is_empty());
        let marks = named.map(|(at, title)| TitleMark {
            at_s: (at - from).max(0.0),
            title: title.clone(),
        });
        Some(Taped {
            from_s: from,
            held_s: to - from,
            behind_s: to - position,
            marks: marks.collect(),
        })
    }
}

impl Core {
    /// Seconds heard of the station's source.
    fn air_heard(&self) -> f64 {
        let id = self.air_source();
        id.and_then(|id| self.heard.get(id)).copied().unwrap_or(0.0)
    }

    /// The second of the tape that is heard, and its two ends; none without a tape.
    fn air_place(&self) -> Option<(f64, f64, f64)> {
        let heard = self.air_heard();
        let air = self.air.as_ref().filter(|air| air.link.is_some())?;
        let (from, to) = air.rewind.held?;

        Some((air.rewind.position(heard)?, from, to))
    }

    /// Whether the station is connected and held on tape.
    pub(super) fn rewinds(&self) -> bool {
        self.air_place().is_some()
    }

    /// The tape's ends, as reception `take` has them.
    pub(super) fn air_tape(&mut self, take: u64, held: Option<(f64, f64)>) {
        let paused = self.paused;
        let Some(air) = self.air.as_mut() else {
            return;
        };
        if air.link.as_ref().is_none_or(|(linked, _)| *linked != take) {
            return;
        }
        // Lost in a pause: as without a tape, nothing is received while it lasts.
        let lost = paused && held.is_none() && air.rewind.held.is_some();
        air.rewind.holds(held);
        if !lost {
            return;
        }
        self.unplug();
        if let Some(air) = self.air.as_mut() {
            air.state = AirState::Paused;
        }
    }

    /// From now on the live sound runs ahead.
    pub(super) fn leave_edge(&mut self) {
        let heard = self.air_heard();
        let Some(air) = self.air.as_mut() else {
            return;
        };
        if let Some((_, to)) = air.rewind.held {
            air.rewind.began.get_or_insert(to - heard);
        }
    }

    /// The person goes to `seconds` after the oldest held.
    pub(in crate::core) fn air_sought(&mut self, seconds: f64) {
        let Some((_, from, to)) = self.air_place() else {
            return;
        };
        let target = from + seconds.clamp(0.0, to - from);
        let live = to - target < LIVE_SNAP_S;
        let paused = self.paused;
        let spot = match live {
            true => TapeSpot::Live,
            false => TapeSpot::At(target),
        };

        let Some(air) = self.air.as_mut() else {
            return;
        };
        // Paused, the live sound runs away from the place.
        air.rewind.began = match (live, paused) {
            (true, false) => None,
            (true, true) => Some(to),
            (false, _) => Some(target),
        };
        air.rewind.chosen = paused.then_some(spot);
        self.replay(spot);
    }

    /// Reads the tape anew from `spot`: a new stream and source on the same reception.
    fn replay(&mut self, spot: TapeSpot) {
        let Some(old) = self.air_source().map(str::to_string) else {
            return;
        };
        self.note_stretch(&old);
        self.heard.remove(&old);
        let Some(air) = self.air.as_mut() else {
            return;
        };
        self.takes += 1;
        let piece = Piece::live(&air.radio);
        let id = format!("{}#{}", piece.id(), self.takes);
        let stream = Stream::new();
        if let Some((_, source)) = air.link.as_mut() {
            *source = id.clone();
        }
        air.tried_at = 0.0;
        let track = track(&piece, &stream);

        self.names.insert(id.clone(), piece);
        self.effects.push(Effect::Replay { stream, spot });
        self.set_scene(vec![Source::new(&id, track)], 0.0);
    }

    /// The decoder lost its way: the place heard is read anew. False without a tape.
    pub(super) fn reread(&mut self) -> bool {
        let Some((position, ..)) = self.air_place() else {
            return false;
        };
        let Some(air) = self.air.as_mut() else {
            return false;
        };
        let spot = match air.rewind.began {
            Some(_) => {
                air.rewind.began = Some(position);
                TapeSpot::At(position)
            }
            None => TapeSpot::Live,
        };
        self.replay(spot);
        true
    }

    /// Play again: on from the place held or chosen. From the oldest where that is gone, or
    /// after a long pause with none chosen.
    pub(super) fn resume_tape(&mut self) {
        let heard = self.air_heard();
        let Some((_, from, _)) = self.air_place() else {
            return;
        };
        let Some(air) = self.air.as_mut() else {
            return;
        };
        air.rewind.paused_since = None;
        let hung = std::mem::take(&mut air.rewind.hung);
        let chosen = air.rewind.chosen.take();
        let dropped = air.rewind.began.is_some_and(|began| began + heard < from);

        if hung && air.rewind.gone.is_none() {
            self.takes += 1;
            if let Some((take, _)) = air.link.as_mut() {
                *take = self.takes;
            }
            air.state = AirState::Connecting;
            self.effects.push(Effect::Redial {
                take: self.takes,
                radio: air.radio.clone(),
                origin: air.origin.clone(),
            });
        }
        // Live was chosen, and the old tape's end is not: what comes now.
        if hung && chosen == Some(TapeSpot::Live) {
            air.rewind.began = None;
            return self.replay(TapeSpot::Next);
        }
        if dropped || (hung && chosen.is_none()) {
            air.rewind.began = Some(from);
            self.replay(TapeSpot::At(from));
        }
    }

    /// Whether nothing is left to hear of a tape.
    pub(super) fn air_at_end(&self) -> bool {
        let place = self.air_place();
        place.is_none_or(|(position, _, to)| to - position < LIVE_SNAP_S)
    }

    /// The station gave up: the tape is played to its end first.
    pub(super) fn air_gone(&mut self, why: String) {
        let taped = self.rewinds();
        let Some(air) = self.air.as_mut().filter(|_| taped) else {
            return self.give_up(&why);
        };
        air.rewind.gone = Some(why);
        self.effects.push(Effect::Hangup(Gone::ForGood));
    }

    /// Source `id` is through, or does not play: whether that ends a station gone, which
    /// then fails with its own reason.
    pub(in crate::core) fn air_over(&mut self, id: &str) -> bool {
        if self.air_source() != Some(id) {
            return false;
        }
        let Some(why) = self.air.as_mut().and_then(|air| air.rewind.gone.take()) else {
            return false;
        };
        self.give_up(&why);
        true
    }

    /// Time passed: a long pause ends the reception.
    pub(in crate::core) fn air_tick(&mut self, now: Instant) {
        let paused = self.paused;
        let taped = self.rewinds();
        let Some(air) = self.air.as_mut().filter(|_| taped) else {
            return;
        };
        if !paused {
            air.rewind.paused_since = None;
            return;
        }
        let since = *air.rewind.paused_since.get_or_insert(now);
        if !air.rewind.hung && now.duration_since(since) >= PAUSE_MOST {
            air.rewind.hung = true;
            self.effects.push(Effect::Hangup(Gone::ForNow));
        }
    }

    /// The title of the place heard is the station's.
    pub(super) fn settle_title(&mut self) {
        let heard = self.air_heard();
        let Some(air) = self.air.as_ref() else {
            return;
        };
        if let Some(title) = air.rewind.title(heard).map(str::to_string) {
            self.name_title(title);
        }
    }

    /// What the status says of the station. A pause goes first; then what is heard is
    /// playing; else the reception has the word.
    pub(super) fn air_shows(&self, air: &super::Air, heard: super::Heard) -> (AirState, String) {
        let kept = || air.why.clone();
        // Disconnected, nothing of it can be heard.
        if air.state == AirState::Failed || air.link.is_none() {
            return (air.state, kept());
        }
        if self.paused {
            return (AirState::Paused, kept());
        }
        if heard == super::Heard::Sound {
            return (AirState::Playing, String::new());
        }
        // Of a station gone what is left of the tape may be opening still.
        if let Some(why) = &air.rewind.gone {
            return match self.air_at_end() {
                true => (AirState::Failed, why.clone()),
                false => (AirState::Buffering, String::new()),
            };
        }
        match air.state {
            AirState::Playing => (AirState::Buffering, kept()),
            state => (state, kept()),
        }
    }

    /// How far the station can be wound back; none without a tape.
    pub(super) fn air_taped(&self) -> Option<super::Taped> {
        let air = self.air.as_ref().filter(|air| air.link.is_some())?;
        air.rewind.shown(self.air_heard())
    }
}

/// The track of a station's stream.
pub(super) fn track(piece: &Piece, stream: &Stream) -> Track {
    Track {
        id: piece.id().to_string(),
        path: Default::default(),
        gain_db: 0.0,
        length_s: None,
        growing: None,
        stream: Some(stream.clone()),
    }
}
