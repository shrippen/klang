//! Internet radio: a station stands where a song would, without end, and the queue waits at
//! its second until the station is left.
//!
//! ```text
//!            tune                  news: playing
//!  queue ──────────▶ connecting ───────────────────▶ playing ◀─▶ retrying
//!    ▲                  ▲   │ gave up, or the stream      │ pause
//!    │ toQueue, stop    │   ▼ lost thrice                 ▼
//!    └──────────────────┴─ failed ◀──── resume ────▶  paused     (both disconnected)
//!
//!  a mode's scene takes the station's place; its end connects anew
//! ```
//! Each connection has a take, a stream and a source of its own; news of an older take is
//! dropped. What the station sends never passes through here: the runner's receiver fills
//! the stream.

use klang_engine::{STREAM_LOST, Source, Stream, Track};
use klang_navidrome::{InternetRadio, Song};

use super::ambience::Before;
use super::{Core, Effect, Input, Owed, Pause, Piece, Sleep, Timer, Want};
use crate::{Event, Start};

/// Streams lost in a row before the station counts as failed.
const LOST_MOST: u32 = 3;
/// A connection heard this long ends the row.
const HELD_S: f64 = 30.0;
/// Said once the row is full.
const KEEPS_BREAKING: &str = "the stream keeps breaking off";

/// Where the station stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AirState {
    Connecting,
    Playing,
    /// Connected, and nothing to play yet or for a moment.
    Buffering,
    /// The connection is lost: asked again.
    Retrying,
    /// Disconnected: the station and its last title stay.
    Paused,
    /// Disconnected for good, until the person asks again.
    Failed,
}

/// What the status shows of the station. Its stream's address is not among it.
#[derive(Debug, Clone, PartialEq)]
pub struct OnAir {
    pub id: String,
    pub name: String,
    pub cover: Option<String>,
    pub home_page: Option<String>,
    pub state: AirState,
    /// What runs, as the station names it; empty: nothing.
    pub title: String,
    /// The same song in the library.
    pub song: Option<Song>,
}

/// What a reception says.
pub(crate) enum News {
    Title(String),
    State(klang_live::State),
}

/// Whether the engine has sound of the station.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Heard {
    Sound,
    Nothing,
}

/// "Artist - Title" as most stations name it.
fn split_title(title: &str) -> Option<(&str, &str)> {
    let (artist, song) = title.split_once(" - ")?;
    let (artist, song) = (artist.trim(), song.trim());
    (!artist.is_empty() && !song.is_empty()).then_some((artist, song))
}

/// What to search the library for, to find the song of `title`.
pub(crate) fn sought_song(title: &str) -> Option<&str> {
    split_title(title).map(|(_, song)| song)
}

/// The hit that is the song of `title`: the same title by the same artist, else none.
pub(crate) fn same_song(title: &str, hits: Vec<Song>) -> Option<Song> {
    let (artist, song) = split_title(title)?;
    let same = |one: &str, other: &str| one.trim().to_lowercase() == other.to_lowercase();
    hits.into_iter()
        .find(|hit| same(&hit.title, song) && same(&hit.artist, artist))
}

/// The station tuned to.
pub(super) struct Air {
    radio: InternetRadio,
    /// How the queue was before the station, and what it still had coming.
    before: Before,
    owed: Owed,
    state: AirState,
    title: String,
    /// The last title told: named again after a reconnect, it is no news.
    told: String,
    song: Option<Song>,
    /// Streams lost in a row.
    losses: u32,
    /// The connection's take and source id; none while disconnected.
    link: Option<(u64, String)>,
}

impl Core {
    /// The station plays from now on; the queue waits where it is.
    pub(super) fn tune_live(&mut self, radio: InternetRadio) {
        let (before, owed) = match &self.air {
            Some(air) => (air.before, air.owed),
            None => (self.before_air(), self.owed_at_air()),
        };
        self.unplug();
        self.park();
        self.log_cut();
        self.drop_next();
        self.leave_scene();
        self.parts.clear();
        self.lead = None;
        self.owed = Owed::Nothing;
        self.skip = false;
        self.wake = false;
        self.failed_picks = 0;
        self.aside.undo = None;

        self.want = Want::Live;
        self.air = Some(Air {
            radio,
            before,
            owed,
            state: AirState::Connecting,
            title: String::new(),
            told: String::new(),
            song: None,
            losses: 0,
            link: None,
        });
        // Out of a pause, at the person's volume.
        self.resume = true;
        self.connect(0.0);
    }

    /// How the queue is as a station comes; in a mode, how it was before the mode.
    fn before_air(&self) -> Before {
        if let Some(before) = self.before {
            return before;
        }
        // Not sounding yet, a song may be on its way: the one asked for, or the chooser's.
        let called = self.skip || self.called_song();
        if called && self.wake {
            return Before::Playing;
        }
        match self.music() {
            Before::Silent if called && self.paused => Before::Paused,
            Before::Silent if called => Before::Playing,
            music => music,
        }
    }

    /// What the queue still has coming as a station takes its place.
    fn owed_at_air(&self) -> Owed {
        if !matches!(self.owed, Owed::Nothing) {
            return self.owed;
        }
        let pause = match self.wake {
            true => Pause::End,
            false => Pause::Keep,
        };
        if self.skip {
            return Owed::Next(pause);
        }
        match self.queue.playing() {
            Some(key) if self.called_song() => Owed::Asked(key, pause),
            _ => Owed::Nothing,
        }
    }

    /// Whether a song was asked for and is not placed yet: its file on the way, or here
    /// already (the chooser named it too).
    fn called_song(&self) -> bool {
        let Want::Single(song) = &self.want else {
            return false;
        };
        let here = self.fetches.path(&song.id).is_some() && !self.queue.heard_out();
        !self.leads(&song.id) && (self.coming() || here)
    }

    /// A new connection: its own take, stream and source.
    fn connect(&mut self, glide_s: f32) {
        let Some(air) = self.air.as_mut() else {
            return;
        };
        self.takes += 1;
        let take = self.takes;
        let piece = Piece::live(&air.radio);
        let id = format!("{}#{take}", piece.id());
        let stream = Stream::new();
        let track = Track {
            id: piece.id().to_string(),
            path: Default::default(),
            gain_db: 0.0,
            length_s: None,
            growing: None,
            stream: Some(stream.clone()),
        };
        air.link = Some((take, id.clone()));
        air.state = AirState::Connecting;
        let radio = air.radio.clone();

        self.names.insert(id.clone(), piece);
        self.effects.push(Effect::Tune {
            take,
            radio,
            stream,
        });
        self.set_scene(vec![Source::new(&id, track)], glide_s);
        // A station has no song to end at.
        if matches!(self.sleep, Timer::SongEnd) {
            self.sleep = Timer::Off;
        }
    }

    /// Disconnects; the station stays.
    fn unplug(&mut self) {
        let Some((_, id)) = self.air.as_mut().and_then(|air| air.link.take()) else {
            return;
        };
        self.effects.push(Effect::Untune);
        self.heard.remove(&id);
        let sources = self.scene.len();
        self.scene.retain(|source| source.id != id);
        self.dirty |= self.scene.len() != sources;
    }

    /// The person or the timer paused: nothing is received while it lasts.
    pub(super) fn hold_air(&mut self) {
        // A song to come does not end this pause.
        if let Some(air) = self.air.as_mut()
            && let Owed::Asked(_, pause) | Owed::Next(pause) = &mut air.owed
        {
            *pause = Pause::Keep;
        }
        let linked = self.air.as_ref().is_some_and(|air| air.link.is_some());
        if !linked {
            return;
        }
        self.unplug();
        if let Some(air) = self.air.as_mut() {
            air.state = AirState::Paused;
        }
    }

    /// Play again, after a pause or a failure: the current broadcast.
    pub(super) fn resume_air(&mut self) {
        let Some(air) = self.air.as_mut().filter(|air| air.link.is_none()) else {
            return;
        };
        air.losses = 0;
        self.connect(0.0);
    }

    fn give_up(&mut self, why: &str) {
        self.unplug();
        let Some(air) = self.air.as_mut() else {
            return;
        };
        air.state = AirState::Failed;
        let told = format!("{}: {why}", air.radio.name);
        self.emit(Event::Trouble(told));
    }

    /// The engine could not play source `id`. A stream that lost its thread is connected
    /// anew, a few times.
    pub(super) fn air_failed(&mut self, id: &str, why: &str) {
        let held = self.heard.get(id).is_some_and(|heard| *heard >= HELD_S);
        let Some(air) = self.air.as_mut() else {
            return;
        };
        if air.link.as_ref().is_none_or(|(_, source)| source != id) {
            return;
        }
        if why != STREAM_LOST {
            return self.give_up(why);
        }
        air.losses = if held { 1 } else { air.losses + 1 };
        if air.losses >= LOST_MOST {
            return self.give_up(KEEPS_BREAKING);
        }
        self.unplug();
        self.connect(0.0);
    }

    /// What the station and the library say of it.
    pub(super) fn air_fact(&mut self, input: Input) {
        match input {
            Input::OnAir { take, news } => self.air_news(take, news),
            Input::Found { radio, title, song } => self.air_found(&radio, &title, song),
            _ => {}
        }
    }

    fn air_news(&mut self, take: u64, news: News) {
        let Some(air) = self.air.as_mut() else {
            return;
        };
        if air.link.as_ref().is_none_or(|(linked, _)| *linked != take) {
            return;
        }
        let title = match news {
            News::Title(title) => title,
            News::State(klang_live::State::GaveUp(why)) => return self.give_up(&why.to_string()),
            News::State(klang_live::State::Connecting) => {
                air.state = AirState::Connecting;
                return;
            }
            News::State(klang_live::State::Playing) => {
                air.state = AirState::Playing;
                return;
            }
            News::State(klang_live::State::Retrying) => {
                air.state = AirState::Retrying;
                return;
            }
        };

        if title == air.title {
            return;
        }
        air.title = title.clone();
        air.song = None;
        if title.is_empty() {
            return;
        }
        let (radio, name) = (air.radio.id.clone(), air.radio.name.clone());
        let new = air.told != title;
        air.told = title.clone();
        if sought_song(&title).is_some() {
            self.effects.push(Effect::Search {
                radio: radio.clone(),
                title: title.clone(),
            });
        }
        if new {
            self.emit(Event::Title { radio, name, title });
        }
    }

    fn air_found(&mut self, radio: &str, title: &str, song: Option<Song>) {
        let current = |air: &&mut Air| air.radio.id == radio && air.title == title;
        if let Some(air) = self.air.as_mut().filter(current) {
            air.song = song;
        }
    }

    /// The queue is wanted instead: it plays if it played before the station, is back
    /// paused if it was paused, else waits.
    pub(super) fn off_air(&mut self) {
        self.unplug();
        self.want = Want::Nothing;
        let Some(air) = self.air.take() else {
            return;
        };
        // What was asked for comes, also over a queue that was silent.
        if air.before == Before::Silent && matches!(air.owed, Owed::Nothing) {
            return;
        }
        let pause = match air.owed {
            Owed::Asked(_, pause) | Owed::Next(pause) => pause,
            Owed::Nothing => Pause::Keep,
        };
        let repause = air.before == Before::Paused && pause == Pause::Keep;
        let key = match air.owed {
            Owed::Asked(key, _) => Some(key),
            Owed::Next(_) => self.queue.next().map(|entry| entry.key),
            Owed::Nothing => self.queue.waits().and(self.queue.playing()),
        };

        if let Some(key) = key.filter(|key| self.queue.song(*key).is_some()) {
            if matches!(air.owed, Owed::Next(_)) {
                self.queue_mut().go(key);
            }
            self.repause = repause;
            return self.call(key, Start::Cut, pause);
        }
        // The queue was at its end: the chooser's song was coming.
        if matches!(air.owed, Owed::Next(_)) {
            self.repause = repause;
            self.owed = air.owed;
            self.wake = pause == Pause::End;
            self.skip = true;
            self.ask();
        }
    }

    /// A mode's scene over the station is over: the station is back.
    pub(super) fn back_on_air(&mut self, fade_s: f32) {
        let held = self.before.take() == Some(Before::Paused);
        self.parts.clear();
        self.leave_scene();
        self.owed = Owed::Nothing;
        self.want = Want::Live;
        let Some(air) = self.air.as_mut() else {
            return;
        };

        // The scene never came to sound: the station plays on.
        if let Some((_, id)) = &air.link {
            self.scene.retain(|source| &source.id == id);
            self.dirty = true;
            return;
        }
        if air.state == AirState::Failed {
            return self.set_scene(Vec::new(), fade_s);
        }
        if self.paused || held {
            air.state = AirState::Paused;
            self.repause = held && !self.paused;
            return self.set_scene(Vec::new(), fade_s);
        }
        self.connect(fade_s);
    }

    /// After every input: other music ends the station, a scene's sound disconnects it.
    pub(super) fn settle_air(&mut self) {
        match self.want {
            Want::Live => {}
            Want::Scene { .. } => {
                let link = self.air.as_ref().and_then(|air| air.link.as_ref());
                let sounds =
                    link.is_some_and(|(_, id)| self.scene.iter().any(|source| &source.id == id));
                if !sounds {
                    self.unplug();
                }
            }
            Want::Nothing | Want::Single(_) => {
                self.unplug();
                self.air = None;
            }
        }
    }

    /// How the station is, for a mode that opens over it.
    pub(super) fn air_music(&self) -> Before {
        match self.air.as_ref().map(|air| air.state) {
            None | Some(AirState::Failed) => Before::Silent,
            Some(AirState::Paused) => Before::Paused,
            Some(_) if self.paused => Before::Paused,
            Some(_) => Before::Playing,
        }
    }

    /// Whether a mode's scene over the station would give way to silence; none without a
    /// station.
    pub(super) fn air_rests(&self) -> Option<bool> {
        let air = self.air.as_ref()?;
        let held = self.before == Some(Before::Paused);
        Some(held || air.state == AirState::Failed)
    }

    /// Whether the station is the music, also while paused.
    pub(super) fn airing(&self) -> bool {
        let failed = |air: &Air| air.state == AirState::Failed;
        matches!(self.want, Want::Live) && !self.air.as_ref().is_none_or(failed)
    }

    /// Whether the queue waits behind the station for more than its second.
    pub(super) fn air_owes(&self) -> bool {
        let owes = |air: &Air| !matches!(air.owed, Owed::Nothing);
        self.air.as_ref().is_some_and(owes)
    }

    /// A station has no song to end at, so none to sleep after.
    pub(super) fn refuses(&self, wish: Sleep) -> bool {
        wish == Sleep::SongEnd && matches!(self.want, Want::Live)
    }

    /// The source the station sounds under.
    pub(crate) fn air_source(&self) -> Option<&str> {
        let link = self.air.as_ref()?.link.as_ref()?;
        Some(&link.1)
    }

    /// The station, while it is what is wanted or still sounds.
    pub(crate) fn on_air(&self, heard: Heard) -> Option<OnAir> {
        let air = self.air.as_ref()?;
        if !matches!(self.want, Want::Live) && air.link.is_none() {
            return None;
        }
        let state = match (air.state, heard) {
            (AirState::Playing, Heard::Nothing) => AirState::Buffering,
            (state, _) => state,
        };
        Some(OnAir {
            id: air.radio.id.clone(),
            name: air.radio.name.clone(),
            cover: air.radio.cover.clone(),
            home_page: air.radio.home_page.clone(),
            state,
            title: air.title.clone(),
            song: air.song.clone(),
        })
    }
}
