//! Internet radio: a station stands where a song would, without end, and the queue waits at
//! its second until the station is left.
//!
//! ```text
//!            tune                  news: playing
//!  queue ──────────▶ connecting ───────────────────▶ playing ◀─▶ retrying (says why, goes on)
//!    ▲                  ▲   │ gave up, or the stream      │ pause
//!    │ toQueue, stop    │   ▼ lost thrice                 ▼
//!    └──────────────────┴─ failed ◀──── resume ────▶  paused     (disconnected; with a tape
//!                                                                 only after two hours)
//!
//!  a mode's scene takes the station's place; its end connects anew
//! ```
//! Each connection has a take, a stream and a source of its own; news of an older take is
//! dropped. What the station sends never passes through here: the runner's receiver fills
//! its tape, and a reader the stream. With a tape, a pause keeps the reception (`rewind`).

use klang_engine::{STREAM_LOST, Source, Stream};
use klang_navidrome::{InternetRadio, Song};

use super::ambience::Before;
use super::{Core, Effect, Input, Owed, Pause, Piece, Sleep, Timer, Want};
use crate::{Event, Start};

mod rewind;

#[cfg(test)]
pub(crate) use rewind::PAUSE_MOST;
use rewind::{Rewind, track};
pub use rewind::{Taped, TitleMark};

/// Streams lost in a row before the station counts as failed.
const LOST_MOST: u32 = 3;
/// Tries in a row without that much sound at a stretch before the reason is told.
const TRIES_UNTOLD: u32 = 3;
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
    /// The station and its title stay; disconnected unless a tape holds it.
    Paused,
    /// Disconnected for good, until the person asks again.
    Failed,
}

/// Where an internet radio comes from.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum RadioOrigin {
    /// The server keeps it: the person entered it.
    #[default]
    Server,
    /// It is in the list of the world's radios, at the place with this id.
    Listed { place: String },
}

/// What the status shows of the station. Its stream's address is not among it.
#[derive(Debug, Clone, PartialEq)]
pub struct OnAir {
    pub id: String,
    pub origin: RadioOrigin,
    pub name: String,
    pub cover: Option<String>,
    pub home_page: Option<String>,
    pub state: AirState,
    /// What runs, as the station names it; empty: nothing.
    pub title: String,
    /// The same song in the library.
    pub song: Option<Song>,
    /// Why nothing more comes; empty while all is well. Without the address.
    pub why: String,
    /// How far it can be wound back; none without a tape.
    pub tape: Option<Taped>,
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

/// The library's song of a station's `title`, asked through `search`: by artist and title,
/// and by the title alone where that finds nothing.
pub(crate) fn find_song<E>(
    title: &str,
    mut search: impl FnMut(&str) -> Result<Vec<Song>, E>,
) -> Result<Option<Song>, E> {
    let Some((artist, song)) = split_title(title) else {
        return Ok(None);
    };
    if let Some(found) = same_song(title, search(&format!("{artist} {song}"))?) {
        return Ok(Some(found));
    }
    Ok(same_song(title, search(song)?))
}

/// The hit that is the song of `title`: the same title by the same artist, else none.
pub(super) fn same_song(title: &str, hits: Vec<Song>) -> Option<Song> {
    let (artist, song) = split_title(title)?;
    let same = |one: &str, other: &str| one.trim().to_lowercase() == other.to_lowercase();
    hits.into_iter()
        .find(|hit| same(&hit.title, song) && same(&hit.artist, artist))
}

/// The station tuned to.
pub(super) struct Air {
    radio: InternetRadio,
    origin: RadioOrigin,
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
    /// Why nothing more comes; empty while all is well.
    why: String,
    /// Tries in a row that brought no stretch of sound.
    tries: u32,
    /// The second of the source the last try ended at.
    tried_at: f64,
    /// The reason was told, and nothing played long since.
    complained: bool,
    /// The connection's take and source id; none while disconnected.
    link: Option<(u64, String)>,
    rewind: Rewind,
}

impl Air {
    /// Not connected yet.
    fn new(
        radio: InternetRadio,
        origin: RadioOrigin,
        before: Before,
        owed: Owed,
        state: AirState,
    ) -> Air {
        Air {
            radio,
            origin,
            before,
            owed,
            state,
            title: String::new(),
            told: String::new(),
            song: None,
            losses: 0,
            why: String::new(),
            tries: 0,
            tried_at: 0.0,
            complained: false,
            link: None,
            rewind: Rewind::default(),
        }
    }

    /// What the status shows of it.
    fn shown(&self, state: AirState) -> OnAir {
        OnAir {
            id: self.radio.id.clone(),
            origin: self.origin.clone(),
            name: self.radio.name.clone(),
            cover: self.radio.cover.clone(),
            home_page: self.radio.home_page.clone(),
            state,
            title: self.title.clone(),
            song: self.song.clone(),
            why: self.why.clone(),
            tape: None,
        }
    }
}

impl Core {
    /// The station plays from now on; the queue waits where it is.
    pub(super) fn tune_live(&mut self, radio: InternetRadio, origin: RadioOrigin) {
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
        let state = AirState::Connecting;
        self.air = Some(Air::new(radio, origin, before, owed, state));
        // Out of a pause, at the person's volume.
        self.resume = true;
        self.connect(0.0);
    }

    /// The station of the run before. A mode's ambience or scene, which its window asked for
    /// by itself, keeps its place: the station waits under it for the way back.
    pub(super) fn bring_back_air(&mut self, radio: InternetRadio, origin: RadioOrigin) {
        // A station there already was chosen meanwhile.
        if self.air.is_some() {
            return;
        }
        if !matches!(self.want, Want::Scene { .. }) {
            return self.tune_live(radio, origin);
        }
        // So was a song of the queue that still sounds under the scene.
        if self.lead.is_some() {
            return;
        }
        let before = self.before_air();
        let (owed, state) = (Owed::Nothing, AirState::Paused);
        self.air = Some(Air::new(radio, origin, before, owed, state));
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
        let track = track(&piece, &stream);
        air.link = Some((take, id.clone()));
        air.state = AirState::Connecting;
        air.why = String::new();
        air.tried_at = 0.0;
        let radio = air.radio.clone();
        let origin = air.origin.clone();

        self.names.insert(id.clone(), piece);
        self.effects.push(Effect::Tune {
            take,
            radio,
            origin,
            stream,
        });
        self.set_scene(vec![Source::new(&id, track)], glide_s);
    }

    /// Half a minute of sound since the last try ends the row of tries, and its reason may
    /// be told again. Asked before the source's seconds are gone.
    fn note_stretch(&mut self, id: &str) -> f64 {
        let second = self.heard.get(id).copied().unwrap_or(0.0);
        let Some(air) = self.air.as_mut() else {
            return second;
        };
        if second - air.tried_at >= HELD_S {
            air.tries = 0;
            air.complained = false;
        }
        second
    }

    /// Disconnects; the station stays.
    fn unplug(&mut self) {
        let Some((_, id)) = self.air.as_mut().and_then(|air| air.link.take()) else {
            return;
        };
        self.effects.push(Effect::Untune);
        self.note_stretch(&id);
        if let Some(air) = self.air.as_mut() {
            air.rewind = Rewind::default();
        }
        self.heard.remove(&id);
        let sources = self.scene.len();
        self.scene.retain(|source| source.id != id);
        self.dirty |= self.scene.len() != sources;
    }

    /// The person or the timer paused: without a tape nothing is received while it lasts.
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
        if self.rewinds() {
            return self.leave_edge();
        }
        self.unplug();
        if let Some(air) = self.air.as_mut() {
            air.state = AirState::Paused;
        }
    }

    /// Play again, after a pause or a failure: the place held, else the current broadcast.
    pub(super) fn resume_air(&mut self) {
        let Some(air) = self.air.as_mut() else {
            return;
        };
        if air.link.is_some() {
            return self.resume_tape();
        }
        air.losses = 0;
        air.tries = 0;
        self.connect(0.0);
    }

    /// A failed station is to be tried again as it comes back: the person asked to play.
    pub(super) fn retry_air(&mut self) {
        let failed = |air: &&mut Air| air.state == AirState::Failed;
        if let Some(air) = self.air.as_mut().filter(failed) {
            air.state = AirState::Paused;
            air.losses = 0;
            air.tries = 0;
        }
    }

    /// The connection is lost and asked again. After a few tries without a stretch of sound
    /// the reason is told, once until one played.
    fn air_broke(&mut self, why: klang_live::Broke) {
        let Some(id) = self.air_source().map(str::to_string) else {
            return;
        };
        let second = self.note_stretch(&id);
        let Some(air) = self.air.as_mut() else {
            return;
        };
        air.tried_at = second;
        air.tries += 1;
        air.state = AirState::Retrying;
        air.why = why.to_string();

        if air.tries < TRIES_UNTOLD || air.complained {
            return;
        }
        air.complained = true;
        let told = format!("{}: {why}", air.radio.name);
        self.emit(Event::Trouble(told));
    }

    fn give_up(&mut self, why: &str) {
        self.unplug();
        let Some(air) = self.air.as_mut() else {
            return;
        };
        air.state = AirState::Failed;
        air.why = why.to_string();
        let told = format!("{}: {why}", air.radio.name);
        self.emit(Event::Trouble(told));
    }

    /// The engine could not play source `id`. A stream that lost its thread is connected
    /// anew, a few times; of a station gone, the tape is read anew while some is left.
    pub(super) fn air_failed(&mut self, id: &str, why: &str) {
        let at_end = self.air_at_end();
        if at_end && self.air_over(id) {
            return;
        }
        let held = self.heard.get(id).is_some_and(|heard| *heard >= HELD_S);
        let Some(air) = self.air.as_mut() else {
            return;
        };
        if air.link.as_ref().is_none_or(|(_, source)| source != id) {
            return;
        }
        let gone = air.rewind.gone();
        if why != STREAM_LOST && gone.is_none() {
            return self.give_up(why);
        }
        air.losses = if held { 1 } else { air.losses + 1 };
        if air.losses >= LOST_MOST {
            return self.give_up(gone.as_deref().unwrap_or(KEEPS_BREAKING));
        }
        if self.reread() {
            return;
        }
        self.unplug();
        self.connect(0.0);
    }

    /// What the station and the library say of it.
    pub(super) fn air_fact(&mut self, input: Input) {
        match input {
            Input::OnAir { take, news } => self.air_news(take, news),
            Input::Found { radio, title, song } => self.air_found(&radio, &title, song),
            Input::Tape { take, held } => self.air_tape(take, held),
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
        match news {
            // Named once it is heard: `settle_title`.
            News::Title(title) => air.rewind.arrived(title),
            News::State(klang_live::State::GaveUp(why)) => self.air_gone(why.to_string()),
            News::State(klang_live::State::Retrying(why)) => self.air_broke(why),
            News::State(klang_live::State::Connecting) => {
                // Trying again is still retrying.
                if air.state != AirState::Retrying {
                    air.state = AirState::Connecting;
                }
            }
            News::State(klang_live::State::Playing) => {
                air.state = AirState::Playing;
                air.why = String::new();
            }
        }
    }

    /// The station names `title` from now on.
    fn name_title(&mut self, title: String) {
        let Some(air) = self.air.as_mut() else {
            return;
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
        self.seek_song();
        if new {
            self.emit(Event::Title { radio, name, title });
        }
    }

    /// Looks for the title running now, one search at a time: a slow server is not asked
    /// for every title gone by.
    fn seek_song(&mut self) {
        let Some(air) = self.air.as_ref() else {
            return;
        };
        if self.seeking || split_title(&air.title).is_none() {
            return;
        }
        self.seeking = true;
        self.effects.push(Effect::Search {
            radio: air.radio.id.clone(),
            title: air.title.clone(),
        });
    }

    fn air_found(&mut self, radio: &str, title: &str, song: Option<Song>) {
        self.seeking = false;
        let current = |air: &&mut Air| air.radio.id == radio && air.title == title;
        match self.air.as_mut().filter(current) {
            Some(air) => air.song = song,
            // Another title runs by now.
            None => self.seek_song(),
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
            // A station has no song to end at, also one back from a mode.
            Want::Live => {
                if matches!(self.sleep, Timer::SongEnd) {
                    self.sleep = Timer::Off;
                }
                self.settle_title();
            }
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

    /// The station that waits under a mode, disconnected.
    pub(crate) fn air_waits(&self) -> Option<OnAir> {
        let under = matches!(self.want, Want::Scene { .. });
        let air = self
            .air
            .as_ref()
            .filter(|air| under && air.link.is_none())?;
        Some(air.shown(air.state))
    }

    /// The station, while it is what is wanted or still sounds.
    pub(crate) fn on_air(&self, heard: Heard) -> Option<OnAir> {
        let air = self.air.as_ref()?;
        if !matches!(self.want, Want::Live) && air.link.is_none() {
            return None;
        }
        let (state, why) = self.air_shows(air, heard);
        let mut shown = air.shown(state);
        shown.why = why;
        shown.tape = self.air_taped();
        Some(shown)
    }
}
