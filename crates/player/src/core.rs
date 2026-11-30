//! The player's decisions, nothing else: what the person and the chooser want, what is
//! known about files and the engine, and from that the scene the engine should play. No
//! thread, no clock, no I/O: every input goes in through `step`, every wish comes out as
//! an effect for the runner to carry out. So every path can be tested in a few lines.
//!
//! ```text
//!  person: start, voices, choose, skip, stop ─┐
//!  engine: started, mixing, ended, failed ────┼─▶ Core::step ─▶ effects: scene, fetch,
//!  jobs:   file local, picked, nothing more ──┘        │        ask, emit, scrobble, listen
//!                                                      └─ the scene, edited, sent when changed
//! ```
//! Each song placed in the scene gets a source id of its own (`<song>#<take>`), so a song
//! can follow itself and a restart is a new source.

use std::collections::HashMap;
use std::path::PathBuf;
use std::time::Instant;

use klang_dsp::Plan;
use klang_engine::{Ending, Event as EngineEvent, Ramp, Scene, Side, Source, Track, Transition};
use klang_navidrome::{Scrobble, Song};

use crate::fetches::{Fetches, Unplayable};
use crate::mixer::Made;
use crate::settings::Loudness;
use crate::{Event, Start, Voice};

mod next;
mod voices;

use next::{follow, settle, waiting, waits_on};

/// A plan must start at least this far ahead of the lead's position to be taken.
const PLAN_MARGIN_S: f64 = 2.0;
/// A song counts as played after this much of it (Last.fm's rule: half, or 4 minutes).
const PLAYED_SHARE: f64 = 0.5;
const PLAYED_MAX_S: f64 = 240.0;
/// A single song after the voices, gapless, still fades this long: the voices do not end.
const GAPLESS_FADE_S: f64 = 0.05;

// One value per message; a box would only add a step for every reader.
#[allow(clippy::large_enum_variant)]
pub(crate) enum Input {
    Start {
        song: Song,
        how: Start,
    },
    Voices {
        voices: Vec<Voice>,
        fade_s: f32,
    },
    /// The chooser changed: what follows is asked again.
    Choose,
    Skip,
    Stop,
    Engine(EngineEvent),
    Local {
        song: Song,
        path: PathBuf,
    },
    FetchFailed {
        song: Song,
        why: String,
    },
    Picked {
        ask: u64,
        song: Song,
        path: PathBuf,
        transition: Transition,
        made: Made,
    },
    /// The chooser's pick could not be fetched.
    PickFailed {
        ask: u64,
        song: Song,
        why: String,
    },
    NothingMore {
        ask: u64,
    },
    /// Where a source is, seconds into its song.
    Position {
        id: String,
        seconds: f64,
    },
}

#[derive(Debug)]
// One value per message; a box would only add a step for every reader.
#[allow(clippy::large_enum_variant)]
pub(crate) enum Effect {
    Scene(Scene),
    Fetch(Song),
    /// Drop the song's file and fetch it anew.
    Refetch(Song),
    /// Ask the chooser what follows `current`, then fetch it and plan the transition.
    Ask {
        ask: u64,
        current: Option<(Song, PathBuf)>,
        history: Vec<Song>,
    },
    Emit(Event),
    Scrobble(Song, Scrobble),
    /// A song left the scene after `seconds` heard: one line in the listening log.
    Listen(Song, f64),
}

/// What should play.
// One value per message; a box would only add a step for every reader.
#[allow(clippy::large_enum_variant)]
enum Want {
    Nothing,
    /// One song after another; the song the lead should be.
    Single(Song),
    Voices {
        voices: Vec<Voice>,
        fade_s: f32,
    },
}

/// The song leading the scene.
struct Lead {
    id: String,
    song: Song,
    path: PathBuf,
    /// The engine said it began.
    sounding: bool,
}

/// What follows the lead.
// One value per message; a box would only add a step for every reader.
#[allow(clippy::large_enum_variant)]
enum Pick {
    None,
    Asking(u64),
    Ready(Next),
}

struct Next {
    ask: u64,
    id: String,
    song: Song,
    path: PathBuf,
    transition: Transition,
    made: Made,
}

/// How the player sounds: values from the settings the decisions need.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Tuning {
    pub(crate) loudness: Loudness,
    pub(crate) crossfade_s: f64,
}

pub(crate) struct Core {
    tuning: Tuning,
    want: Want,
    /// How the wanted lead comes in, used when it is placed.
    how: Start,
    lead: Option<Lead>,
    pick: Pick,
    /// Go to what follows as soon as it is there.
    skip: bool,
    scene: Vec<Source>,
    glide_s: f32,
    /// The scene changed since it was last sent.
    dirty: bool,
    /// Every source id placed, with its song: events name sources.
    names: HashMap<String, Song>,
    fetches: Fetches,
    history: Vec<Song>,
    /// The furthest position heard per source.
    heard: HashMap<String, f64>,
    /// The voice heard loudest, last told as playing.
    loudest: Option<String>,
    takes: u64,
    asks: u64,
    effects: Vec<Effect>,
}

impl Core {
    pub(crate) fn new(tuning: Tuning) -> Core {
        Core {
            tuning,
            want: Want::Nothing,
            how: Start::Cut,
            lead: None,
            pick: Pick::None,
            skip: false,
            scene: Vec::new(),
            glide_s: 0.0,
            dirty: false,
            names: HashMap::new(),
            fetches: Fetches::default(),
            history: Vec::new(),
            heard: HashMap::new(),
            loudest: None,
            takes: 0,
            asks: 0,
            effects: Vec::new(),
        }
    }

    pub(crate) fn tune(&mut self, tuning: Tuning) {
        self.tuning = tuning;
    }

    /// One input in, what to do about it out. `now` dates arrivals and failures.
    pub(crate) fn step(&mut self, input: Input, now: Instant) -> Vec<Effect> {
        match input {
            Input::Start { song, how } => self.start(song, how),
            Input::Voices { voices, fade_s } => self.sing(voices, fade_s),
            Input::Choose => self.choose(),
            Input::Skip => self.skip(),
            Input::Stop => self.stop(),
            Input::Engine(event) => self.engine(event, now),
            Input::Local { song, path } => self.local(song, path, now),
            Input::FetchFailed { song, why } => self.fetch_failed(song, why),
            Input::Picked {
                ask,
                song,
                path,
                transition,
                made,
            } => {
                self.picked(
                    Next {
                        ask,
                        id: String::new(),
                        song,
                        path,
                        transition,
                        made,
                    },
                    now,
                );
            }
            Input::PickFailed { ask, song, why } => {
                // Reported; what follows is asked again when the lead ends.
                self.emit(Event::Failed { song, why });
                self.nothing_more(ask);
            }
            Input::NothingMore { ask } => self.nothing_more(ask),
            Input::Position { id, seconds } => self.position(id, seconds),
        }
        if std::mem::take(&mut self.dirty) {
            let scene = Scene {
                sources: self.scene.clone(),
                glide_s: self.glide_s,
            };
            self.effects.push(Effect::Scene(scene));
        }
        std::mem::take(&mut self.effects)
    }

    // ── the person ───────────────────────────────────────────────────────────────────

    fn start(&mut self, song: Song, how: Start) {
        self.want = Want::Single(song.clone());
        self.how = how;
        self.drop_next();
        self.skip = false;
        self.place_or_fetch(song);
    }

    fn sing(&mut self, voices: Vec<Voice>, fade_s: f32) {
        self.drop_next();
        self.skip = false;
        for voice in &voices {
            self.fetch(&voice.song);
        }
        self.want = Want::Voices { voices, fade_s };
        self.voices_scene();
    }

    /// A new chooser: what follows is asked again. Over the voices or nothing, its first
    /// song becomes the lead as soon as it is there.
    fn choose(&mut self) {
        self.drop_next();
        self.skip = !matches!(self.want, Want::Single(_));
        // The voices sing on until then, but a voice fetched late no longer joins them.
        if matches!(self.want, Want::Voices { .. }) {
            self.want = Want::Nothing;
        }
        self.ask();
    }

    fn skip(&mut self) {
        if matches!(self.pick, Pick::Ready(_)) {
            return self.take_next();
        }
        self.skip = true;
        if matches!(self.pick, Pick::None) {
            self.ask();
        }
    }

    fn stop(&mut self) {
        self.want = Want::Nothing;
        self.lead = None;
        self.pick = Pick::None;
        self.skip = false;
        self.set_scene(Vec::new(), 0.0);
    }

    // ── files ────────────────────────────────────────────────────────────────────────

    /// Fetches `song` unless it is local, on its way or broken.
    fn fetch(&mut self, song: &Song) {
        if self.fetches.claim(&song.id) {
            self.effects.push(Effect::Fetch(song.clone()));
        }
    }

    fn place_or_fetch(&mut self, song: Song) {
        match self.fetches.path(&song.id).cloned() {
            Some(path) => self.place(song, path),
            None => self.fetch(&song),
        }
    }

    fn local(&mut self, song: Song, path: PathBuf, now: Instant) {
        self.fetches.arrived_at(song.id.clone(), path.clone(), now);
        match &self.want {
            Want::Voices { .. } => self.voices_scene(),
            Want::Single(wanted) if wanted.id == song.id && !self.leads(&song.id) => {
                self.place(song, path)
            }
            _ => {}
        }
    }

    /// Whether the lead plays `song` already.
    fn leads(&self, song: &str) -> bool {
        self.lead.as_ref().is_some_and(|lead| lead.song.id == song)
    }

    fn fetch_failed(&mut self, song: Song, why: String) {
        self.fetches.failed(&song.id);
        let waited = matches!(&self.want, Want::Single(wanted) if wanted.id == song.id)
            && !self.leads(&song.id);
        self.emit(Event::Failed { song, why });
        if waited {
            self.move_on();
        }
    }

    // ── the lead ─────────────────────────────────────────────────────────────────────

    /// `song` becomes the lead source, coming in as `how` says: cut, or faded in over
    /// what sounds (single songs lead out along a crossfade; voices glide out).
    fn place(&mut self, song: Song, path: PathBuf) {
        let id = self.name(&song);
        let lead = self.source(&id, &song, &path);
        let how = std::mem::replace(&mut self.how, Start::Cut);
        let voices = self
            .scene
            .iter()
            .any(|source| source.ending == Ending::Loop);

        match how {
            Start::Fade(seconds) if voices => self.set_scene(vec![lead], seconds as f32),
            Start::Fade(seconds) => self.fade_in(lead, seconds),
            Start::Cut => {
                self.log_cut();
                self.set_scene(vec![lead], 0.0);
            }
        }
        if let Some(old) = self.lead.take() {
            self.history.push(old.song);
        }
        self.lead = Some(Lead {
            id,
            song,
            path,
            sounding: false,
        });
    }

    /// Single songs sounding are cut away: the engine says nothing of them, so they are
    /// logged here as if they had ended.
    fn log_cut(&mut self) {
        let cut: Vec<String> = self
            .scene
            .iter()
            .filter(|source| source.ending == Ending::Once && !waiting(source))
            .map(|source| source.id.clone())
            .collect();
        for id in cut {
            if let Some(song) = self.song(&id) {
                self.listen(&id, song);
            }
        }
    }

    /// `lead` comes in over `seconds` while every single song sounding leads out.
    fn fade_in(&mut self, mut lead: Source, seconds: f64) {
        let plan = Plan::crossfade(seconds, seconds);
        let ramp = |side| Ramp {
            plan: plan.clone(),
            side,
            clock: lead.id.clone(),
        };
        let mut sources: Vec<Source> = Vec::new();
        for mut source in std::mem::take(&mut self.scene) {
            if waiting(&source) {
                continue;
            }
            source.ramps.retain(|ramp| ramp.side == Side::Incoming);
            source.ramps.push(ramp(Side::Outgoing));
            sources.push(source);
        }
        lead.ramps.push(ramp(Side::Incoming));
        sources.push(lead);
        self.set_scene(sources, 0.0);
    }

    /// The song failed or ran out without a successor in place: what follows comes now.
    fn move_on(&mut self) {
        self.lead = None;
        match self.pick {
            Pick::Ready(_) => self.take_next(),
            Pick::Asking(_) => self.skip = true,
            Pick::None => {
                self.skip = true;
                self.ask();
            }
        }
    }

    // ── what follows ─────────────────────────────────────────────────────────────────

    fn ask(&mut self) {
        self.asks += 1;
        self.pick = Pick::Asking(self.asks);
        let current = self
            .lead
            .as_ref()
            .map(|lead| (lead.song.clone(), lead.path.clone()));
        self.effects.push(Effect::Ask {
            ask: self.asks,
            current,
            history: self.history.clone(),
        });
    }

    fn picked(&mut self, mut next: Next, now: Instant) {
        self.fetches
            .arrived_at(next.song.id.clone(), next.path.clone(), now);
        let current = match &self.pick {
            Pick::Asking(ask) => *ask == next.ask,
            // The plan after the quick crossfade, for the same pick.
            Pick::Ready(ready) => ready.ask == next.ask && ready.song.id == next.song.id,
            Pick::None => false,
        };
        if !current {
            return;
        }
        self.settle(&mut next);
        next.id = match &self.pick {
            Pick::Ready(ready) => ready.id.clone(),
            _ => self.name(&next.song),
        };
        self.emit(Event::Next(next.song.clone(), next.made.clone()));
        self.pick = Pick::Ready(next);

        if std::mem::take(&mut self.skip) {
            return self.take_next();
        }
        if self.lead.as_ref().is_some_and(|lead| lead.sounding) {
            self.queue_next();
        }
    }

    fn nothing_more(&mut self, ask: u64) {
        if !matches!(self.pick, Pick::Asking(asked) if asked == ask) {
            return;
        }
        self.pick = Pick::None;
        self.skip = false;
        if self.done() {
            self.emit(Event::Idle);
        }
    }

    /// A plan whose start has (nearly) passed the lead's position becomes a crossfade.
    fn settle(&self, next: &mut Next) {
        let lead = self.lead.as_ref().map(|lead| lead.id.as_str());
        let position = lead
            .and_then(|id| self.heard.get(id))
            .copied()
            .unwrap_or(0.0);
        settle(next, position, self.tuning.crossfade_s);
    }

    /// What follows becomes the lead now: cut in, or over the voices as its transition says.
    fn take_next(&mut self) {
        let Pick::Ready(next) = std::mem::replace(&mut self.pick, Pick::None) else {
            return;
        };
        let voices = self
            .scene
            .iter()
            .any(|source| source.ending == Ending::Loop);
        self.how = match (&next.transition, voices) {
            (_, false) => Start::Cut,
            (Transition::Crossfade(seconds) | Transition::Now(seconds), true) => {
                Start::Fade(*seconds)
            }
            (Transition::Plan(plan), true) => Start::Fade(plan.length),
            (Transition::Gapless, true) => Start::Fade(GAPLESS_FADE_S),
        };
        self.drop_next();
        self.want = Want::Single(next.song.clone());
        self.place(next.song, next.path);
    }

    /// Puts what follows into the scene after the lead, as its transition says. A plan
    /// whose start has (nearly) passed becomes a crossfade.
    fn queue_next(&mut self) {
        let (Some(lead), Pick::Ready(next)) = (self.lead.as_ref(), &mut self.pick) else {
            return;
        };
        let position = self.heard.get(&lead.id).copied().unwrap_or(0.0);
        settle(next, position, self.tuning.crossfade_s);
        let (lead_id, next_id) = (lead.id.clone(), next.id.clone());
        let (begin, plan, start_s) = follow(&lead_id, &next.transition);
        let (song, path) = (next.song.clone(), next.path.clone());
        let mut source = self.source(&next_id, &song, &path);
        source.begin = begin;
        source.start_s = start_s;

        self.scene.retain(|source| source.id != next_id);
        if let Some(plan) = plan {
            let ramp = |side| Ramp {
                plan: plan.clone(),
                side,
                clock: next_id.clone(),
            };
            source.ramps.push(ramp(Side::Incoming));
            if let Some(lead) = self.scene.iter_mut().find(|source| source.id == lead_id) {
                lead.ramps.retain(|ramp| ramp.side == Side::Incoming);
                lead.ramps.push(ramp(Side::Outgoing));
            }
        }
        self.scene.push(source);
        self.dirty = true;
    }

    /// Takes what follows out of the scene; the pick itself is dropped too.
    fn drop_next(&mut self) {
        if let Pick::Ready(next) = &self.pick {
            let id = next.id.clone();
            self.scene.retain(|source| source.id != id);
            for source in &mut self.scene {
                source.ramps.retain(|ramp| ramp.clock != id);
            }
            self.dirty = true;
        }
        self.pick = Pick::None;
    }

    // ── the engine ───────────────────────────────────────────────────────────────────

    fn engine(&mut self, event: EngineEvent, now: Instant) {
        match event {
            EngineEvent::Started { id } => self.started(&id),
            EngineEvent::Mixing { from, to } => {
                if let (Some(from), Some(to)) = (self.song(&from), self.song(&to)) {
                    self.emit(Event::Mixing { from, to });
                }
            }
            EngineEvent::Ended { id } => self.ended(&id),
            EngineEvent::Failed { id, why } => self.failed(&id, why, now),
            EngineEvent::Idle => {
                if self.done() {
                    self.emit(Event::Idle);
                }
            }
            EngineEvent::DeviceLost { why } => {
                self.emit(Event::Trouble(format!("audio device: {why}")));
            }
        }
    }

    fn started(&mut self, id: &str) {
        let promoted = matches!(&self.pick, Pick::Ready(next) if next.id == id);
        if promoted && let Pick::Ready(next) = std::mem::replace(&mut self.pick, Pick::None) {
            if let Some(old) = self.lead.take() {
                self.history.push(old.song);
            }
            self.want = Want::Single(next.song.clone());
            self.lead = Some(Lead {
                id: next.id,
                song: next.song,
                path: next.path,
                sounding: false,
            });
        }
        let Some(lead) = self.lead.as_mut().filter(|lead| lead.id == id) else {
            return;
        };
        lead.sounding = true;
        let song = lead.song.clone();
        self.effects
            .push(Effect::Scrobble(song.clone(), Scrobble::NowPlaying));
        self.emit(Event::Playing(song));
        match self.pick {
            // Kept while the song was fetched again: it follows as before.
            Pick::Ready(_) => self.queue_next(),
            Pick::Asking(_) => {}
            Pick::None => self.ask(),
        }
    }

    fn ended(&mut self, id: &str) {
        // The mix it led out of is over: the song that came in plays on as it is. A song
        // waiting next keeps the curve it will come in along.
        let mix = self
            .scene
            .iter()
            .find(|source| source.id == id)
            .and_then(|source| source.ramps.iter().find(|ramp| ramp.side == Side::Outgoing))
            .map(|ramp| ramp.clock.clone());
        self.scene.retain(|source| source.id != id);
        if let Some(clock) = mix {
            for source in &mut self.scene {
                source
                    .ramps
                    .retain(|ramp| ramp.side != Side::Incoming || ramp.clock != clock);
            }
        }
        if let Some(song) = self.song(id) {
            self.listen(id, song);
        }
        // What follows is in place and begins on its own (gapless: right after this).
        let queued = matches!(&self.pick, Pick::Ready(next)
            if self.scene.iter().any(|source| source.id == next.id));
        if self.lead.as_ref().is_some_and(|lead| lead.id == id) && !queued {
            self.move_on();
        }
    }

    /// A source that would not play. The first time its file is fetched again (the
    /// source comes back with it); fresh and still unplayable the song is reported, and
    /// a lead makes way for what follows.
    fn failed(&mut self, id: &str, why: String, now: Instant) {
        let Some(song) = self.song(id) else {
            return;
        };
        // The engine dropped it, and whatever waited for it.
        self.scene
            .retain(|source| source.id != id && !waits_on(source, id));
        self.dirty = true;
        let lead = self.lead.as_ref().is_some_and(|lead| lead.id == id);
        if lead {
            self.lead = None;
        }
        match self.fetches.unplayable(&song.id, now) {
            Unplayable::Again => self.effects.push(Effect::Refetch(song)),
            Unplayable::Pending => {}
            Unplayable::Broken => {
                self.emit(Event::Failed { song, why });
                if lead {
                    self.move_on();
                }
            }
        }
    }

    /// Nothing more is coming: no lead, no song on its way, nothing being chosen.
    fn done(&self) -> bool {
        let fetching = match &self.want {
            Want::Single(song) => self.fetches.pending(&song.id),
            _ => false,
        };
        let voices = self
            .scene
            .iter()
            .any(|source| source.ending == Ending::Loop);
        self.lead.is_none() && !fetching && !voices && !matches!(self.pick, Pick::Asking(_))
    }

    fn position(&mut self, id: String, seconds: f64) {
        if !self.names.contains_key(&id) {
            return;
        }
        let heard = self.heard.entry(id).or_insert(0.0);
        *heard = heard.max(seconds);
    }

    fn listen(&mut self, id: &str, song: Song) {
        let heard = self.heard.remove(id).unwrap_or(0.0);
        let length = f64::from(song.duration_s);
        if heard >= (length * PLAYED_SHARE).min(PLAYED_MAX_S) {
            self.effects
                .push(Effect::Scrobble(song.clone(), Scrobble::Played));
        }
        self.effects.push(Effect::Listen(song, heard));
    }

    // ── helpers ──────────────────────────────────────────────────────────────────────

    /// A new source id for `song`.
    fn name(&mut self, song: &Song) -> String {
        self.takes += 1;
        let id = format!("{}#{}", song.id, self.takes);
        self.names.insert(id.clone(), song.clone());
        id
    }

    fn source(&self, id: &str, song: &Song, path: &std::path::Path) -> Source {
        let track = Track {
            id: song.id.clone(),
            path: path.to_path_buf(),
            gain_db: gain_db(song, self.tuning.loudness),
            length_s: None,
        };
        Source::new(id, track)
    }

    /// The id of a source in the scene playing `song`, if one sounds.
    fn sounding_id(&self, song: &Song) -> Option<String> {
        self.scene
            .iter()
            .find(|source| source.track.id == song.id && !waiting(source))
            .map(|source| source.id.clone())
    }

    fn song(&self, id: &str) -> Option<Song> {
        self.names.get(id).cloned()
    }

    fn set_scene(&mut self, sources: Vec<Source>, glide_s: f32) {
        self.scene = sources;
        self.glide_s = glide_s;
        self.dirty = true;
    }

    fn emit(&mut self, event: Event) {
        self.effects.push(Effect::Emit(event));
    }

    // ── what the status shows ────────────────────────────────────────────────────────

    /// The song playing: the lead once it sounds, or the loudest voice.
    pub(crate) fn playing(&self) -> Option<Song> {
        if let Some(lead) = self.lead.as_ref().filter(|lead| lead.sounding) {
            return Some(lead.song.clone());
        }
        self.loudest.as_ref().and_then(|id| match &self.want {
            Want::Voices { voices, .. } => voices
                .iter()
                .find(|voice| &voice.song.id == id)
                .map(|voice| voice.song.clone()),
            _ => None,
        })
    }

    /// The voices the engine reports, each named by its song.
    pub(crate) fn voices(&self, engine: Vec<(String, f32)>) -> Vec<(String, f32)> {
        engine
            .into_iter()
            .map(|(id, level)| match self.names.get(&id) {
                Some(song) => (song.id.clone(), level),
                None => (id, level),
            })
            .collect()
    }

    /// What follows, once picked.
    pub(crate) fn next(&self) -> Option<(Song, Made)> {
        match &self.pick {
            Pick::Ready(next) => Some((next.song.clone(), next.made.clone())),
            _ => None,
        }
    }
}

/// The ReplayGain correction for `song`; album gain falls back to track gain and back.
fn gain_db(song: &Song, loudness: Loudness) -> f32 {
    let Some(gain) = song.gain.as_ref() else {
        return 0.0;
    };
    let chosen = match loudness {
        Loudness::Off => return 0.0,
        Loudness::Track => gain.track_db.or(gain.album_db),
        Loudness::Album => gain.album_db.or(gain.track_db),
    };
    chosen.unwrap_or(0.0)
}

#[cfg(test)]
mod tests;
