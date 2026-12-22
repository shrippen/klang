//! The player's decisions, nothing else: what the person and the chooser want, what is
//! known about files and the engine, and from that the scene the engine should play. No
//! thread, no clock, no I/O: every input goes in through `step`, every wish comes out as
//! an effect for the runner to carry out. So every path can be tested in a few lines.
//!
//! ```text
//!  person: start, scene, queue, skip, stop ───┐
//!  engine: started, mixing, ended, failed ────┼─▶ Core::step ─▶ effects: scene, fetch,
//!  jobs:   file local, picked, nothing more ──┘        │        ask, emit, scrobble, listen
//!                                                      └─ the scene, edited, sent when changed
//! ```
//! Each song placed in the scene gets a source id of its own (`<song>#<take>`), so a song
//! can follow itself and a restart is a new source.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

use klang_dsp::Plan;
use klang_engine::{Event as EngineEvent, Growing, Ramp, Scene, Side, Source};
use klang_navidrome::{Scrobble, Song};

use crate::fetches::Fetches;
use crate::mixer::{Made, Transition};
use crate::settings::Loudness;
use crate::{Event, Part, Start};

mod begun;
mod engine;
mod next;
mod order;
mod parts;
mod queue;
mod sleep;
mod undo;

use begun::Aside;
pub use begun::{Begun, What};
use next::{settle, waiting};
use parts::{Owed, gain_db};
pub(crate) use queue::Kept;
pub use queue::{Edit, Entry, Queue, Repeat, Spot};
use sleep::Timer;
pub use sleep::{Rest, Sleep};
pub use undo::Undo;

/// A plan must start at least this far ahead of the lead's position to be taken.
const PLAN_MARGIN_S: f64 = 2.0;
/// A song counts as played after this much of it (Last.fm's rule: half, or 4 minutes).
const PLAYED_SHARE: f64 = 0.5;
const PLAYED_MAX_S: f64 = 240.0;
/// Picks in a row that could not be fetched before the player gives up asking while
/// nothing plays (the server may be gone).
const PICK_TRIES: u32 = 3;
/// A single song after the voices, gapless, still fades this long: the voices do not end.
const GAPLESS_FADE_S: f64 = 0.05;

// One value per message; a box would only add a step for every reader.
#[allow(clippy::large_enum_variant)]
pub(crate) enum Input {
    Start {
        song: Song,
        how: Start,
    },
    /// A new queue, played from its entry `at`.
    List {
        songs: Vec<Song>,
        at: usize,
        how: Start,
        pause: Pause,
    },
    Scene {
        parts: Vec<Part>,
        fade_s: f32,
    },
    /// The mode's scene is over: back to the queue, over `fade_s`.
    ToQueue {
        fade_s: f32,
    },
    /// What follows changed: these songs, then the chooser's.
    Choose(Vec<Song>),
    Edit(Edit),
    /// Plays the queue's entry with this key.
    Jump(u32),
    Skip,
    /// `position_s`: where the song playing is.
    Back {
        position_s: f64,
    },
    /// The music was paused: a song on its way does not end that any more.
    Paused,
    /// The pause ended, or there was none: a queue that waits goes on.
    Resumed,
    /// The queue of the last run; it waits.
    Restore(Kept),
    /// The queues laid aside in the last run, newest first.
    LayAside(Vec<Kept>),
    /// The person puts on these songs, from the one at `at`.
    PutOn {
        songs: Vec<Song>,
        at: usize,
    },
    /// The queue the last `PutOn` replaced plays again.
    Undo,
    /// The queue laid aside under this id plays on.
    TakeUp(u32),
    /// The queue laid aside under this id is not wanted any more.
    Forget(u32),
    Stop,
    Sleep(Sleep),
    /// Time passed; the sleep timer counts on it.
    Tick,
    Engine(EngineEvent),
    /// The settings changed: the decisions use the new values from now on.
    Settings(Tuning),
    /// The file of `song` is there; `growing` while it is still being downloaded.
    Local {
        song: Song,
        path: PathBuf,
        growing: Option<Growing>,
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
    /// Fetch what follows `current` and plan the transition: `queued`, or without it what
    /// the chooser says.
    Ask {
        ask: u64,
        queued: Option<Song>,
        current: Option<Song>,
        history: Vec<Song>,
    },
    Emit(Event),
    /// Jump to this second of the lead.
    Seek(f64),
    /// End the pause.
    Resume,
    /// Pause the music (the sleep timer ran out).
    Pause,
    /// Fade the volume to this share, 1 as set; ends with the next resume.
    Hush(f32),
    Scrobble(Song, Scrobble),
    /// A song left the scene after `seconds` heard: one line in the listening log.
    Listen(Song, f64),
}

/// What a pause is worth when a song is asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pause {
    /// The song waits in it.
    Keep,
    /// The song ends it as it comes in.
    End,
}

/// What should play.
// One value per message; a box would only add a step for every reader.
#[allow(clippy::large_enum_variant)]
enum Want {
    Nothing,
    /// One song after another; the song the lead should be.
    Single(Song),
    /// A mode's own scene: several songs at once.
    Scene {
        parts: Vec<Part>,
        fade_s: f32,
    },
}

/// The song leading the scene.
struct Lead {
    id: String,
    song: Song,
    /// Its entry in the queue.
    key: Option<u32>,
    /// Where it is now (not the furthest second heard).
    position_s: f64,
    /// The engine said it began.
    sounding: bool,
}

/// What follows the lead.
// One value per message; a box would only add a step for every reader.
#[allow(clippy::large_enum_variant)]
enum Pick {
    None,
    Asking(u64),
    /// The chooser had nothing: the lead plays to its end and the music stops.
    Empty,
    /// What follows could not be fetched: asked again when the lead ends.
    Failed,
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
    queue: Arc<Queue>,
    aside: Aside,
    /// The queue's entry the pick stands for; none: the chooser's.
    follows: Option<u32>,
    /// The next song placed ends the pause.
    wake: bool,
    /// It was placed: the pause ends once the scene is sent.
    resume: bool,
    /// Go to what follows as soon as it is there.
    skip: bool,
    owed: Owed,
    sleep: Timer,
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
    /// The second each lead placed began at: what lies before it was not heard.
    begun: HashMap<String, f64>,
    /// The entry last cut off that had counted as played, and the sources that go on with
    /// it: those count again only for what is heard anew.
    counted: Option<u32>,
    recounted: HashSet<String>,
    /// The source ids the scene's parts sound under.
    parts: Vec<String>,
    /// Songs of parts that played once to their end, while the mode still lists them.
    over: Vec<String>,
    /// The part heard loudest, last told as playing.
    loudest: Option<String>,
    takes: u64,
    asks: u64,
    /// Picks that could not be fetched since the last one that could.
    failed_picks: u32,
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
            queue: Arc::default(),
            aside: Aside::default(),
            follows: None,
            wake: false,
            resume: false,
            skip: false,
            owed: Owed::Nothing,
            sleep: Timer::Off,
            scene: Vec::new(),
            glide_s: 0.0,
            dirty: false,
            names: HashMap::new(),
            fetches: Fetches::default(),
            history: Vec::new(),
            heard: HashMap::new(),
            begun: HashMap::new(),
            counted: None,
            recounted: HashSet::new(),
            parts: Vec::new(),
            over: Vec::new(),
            loudest: None,
            takes: 0,
            asks: 0,
            failed_picks: 0,
            effects: Vec::new(),
        }
    }

    /// One input in, what to do about it out. `now` dates arrivals and failures.
    pub(crate) fn step(&mut self, input: Input, now: Instant) -> Vec<Effect> {
        if let Some(fact) = self.person(input, now) {
            self.fact(fact, now);
        }
        if std::mem::take(&mut self.dirty) {
            let scene = Scene {
                sources: self.scene.clone(),
                glide_s: self.glide_s,
            };
            self.effects.push(Effect::Scene(scene));
        }
        // After the scene: before it, the old song would sound for a moment.
        if std::mem::take(&mut self.resume) {
            self.effects.push(Effect::Resume);
        }
        std::mem::take(&mut self.effects)
    }

    /// What the engine, the jobs and the settings say.
    fn fact(&mut self, input: Input, now: Instant) {
        match input {
            Input::Engine(event) => self.engine(event, now),
            Input::Settings(tuning) => self.tune(tuning),
            Input::Sleep(wish) => self.set_sleep(wish, now),
            Input::Tick => self.tick(now),
            Input::Local {
                song,
                path,
                growing,
            } => self.local(song, path, growing, now),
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
            Input::PickFailed { ask, song, why } => self.pick_failed(ask, song, why),
            Input::NothingMore { ask } => self.nothing_more(ask),
            Input::Position { id, seconds } => self.position(id, seconds),
            // The person's wishes went to `person`.
            _ => {}
        }
    }

    // ── the person ───────────────────────────────────────────────────────────────────

    fn start(&mut self, song: Song, how: Start) {
        self.owed = Owed::Nothing;
        self.leave_scene();
        self.want = Want::Single(song.clone());
        self.how = how;
        self.drop_next();
        self.skip = false;
        self.place_or_fetch(song);
    }

    /// What follows is new: `songs`, then the chooser's. Over the voices or nothing, the
    /// first one becomes the lead as soon as it is there.
    fn choose(&mut self, songs: Vec<Song>) {
        // However short it was heard: the person did not leave it.
        self.lay_aside(0.0);
        self.queue_mut().follow(songs);
        self.owed = Owed::Nothing;
        self.drop_next();
        let over = self.lead.is_none() && !self.coming();
        self.skip = over || !matches!(self.want, Want::Single(_));
        // The parts sing on until then, but a part fetched late no longer joins them.
        if matches!(self.want, Want::Scene { .. }) {
            self.leave_scene();
            self.want = Want::Nothing;
        }
        self.ask();
    }

    fn stop(&mut self) {
        self.park();
        self.log_cut();
        self.leave_scene();
        self.owed = Owed::Nothing;
        self.want = Want::Nothing;
        self.lead = None;
        self.pick = Pick::None;
        self.skip = false;
        self.wake = false;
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

    fn local(&mut self, song: Song, path: PathBuf, growing: Option<Growing>, now: Instant) {
        self.fetches
            .arrived_at(song.id.clone(), path.clone(), growing, now);
        match &self.want {
            Want::Scene { .. } => self.parts_scene(),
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
        if waited {
            self.spoil(&song);
        }
        self.emit(Event::Failed { song, why });
        if !waited {
            return;
        }
        // The song before still plays: it stays the lead, and what follows it is asked.
        if let Some(lead) = self.lead.as_ref().filter(|lead| lead.sounding) {
            self.want = Want::Single(lead.song.clone());
            // So does its mark in the queue, unless a new list took its place.
            if let Some(key) = lead.key {
                self.queue_mut().go(key);
            }
            match self.pick {
                Pick::None => self.ask(),
                // Picked for the song that failed: another may follow this one.
                _ => self.recheck(),
            }
            return;
        }
        self.move_on();
    }

    /// What the person asked for is on its way: the song, or a part.
    pub(super) fn coming(&self) -> bool {
        match &self.want {
            Want::Single(song) => self.fetches.pending(&song.id),
            Want::Scene { parts, .. } => {
                parts.iter().any(|part| self.fetches.pending(&part.song.id))
            }
            Want::Nothing => false,
        }
    }

    // ── the lead ─────────────────────────────────────────────────────────────────────

    /// `song` becomes the lead source, coming in as `how` says: cut, or faded in over
    /// what sounds (single songs lead out along a crossfade; voices glide out).
    fn place(&mut self, song: Song, path: PathBuf) {
        let id = self.name(&song);
        let mut lead = self.source(&id, &song, &path);
        if self.queue.waits().is_some() {
            lead.start_s = self.queue_mut().sound();
            if self.counted == self.queue.playing() {
                self.recounted.insert(id.clone());
            }
        }
        let position_s = lead.start_s;
        self.begun.insert(id.clone(), position_s);
        let how = std::mem::replace(&mut self.how, Start::Cut);
        let voices = self.parts_sound();
        // The song takes over: the parts glide out and are parts no more.
        self.parts.clear();
        self.leave_scene();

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
            key: self.queue.playing(),
            position_s,
            sounding: false,
        });
        self.resume = std::mem::take(&mut self.wake);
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

    // ── what follows ─────────────────────────────────────────────────────────────────

    /// What follows is asked for as a complete file (no handle, whatever the song playing
    /// now has): a smart mix enters it somewhere inside, and a start point above 0 would
    /// wait for the whole download.
    fn ask(&mut self) {
        self.asks += 1;
        self.pick = Pick::Asking(self.asks);
        let current = self.lead.as_ref().map(|lead| lead.song.clone());
        let queued = self.queue.next();
        self.follows = queued.map(|entry| entry.key);
        self.effects.push(Effect::Ask {
            ask: self.asks,
            queued: queued.map(|entry| entry.song.clone()),
            current,
            history: self.history.clone(),
        });
    }

    fn picked(&mut self, mut next: Next, now: Instant) {
        self.fetches
            .arrived_at(next.song.id.clone(), next.path.clone(), None, now);
        let current = match &self.pick {
            Pick::Asking(ask) => *ask == next.ask,
            // The plan after the quick crossfade, for the same pick.
            Pick::Ready(ready) => ready.ask == next.ask && ready.song.id == next.song.id,
            Pick::None | Pick::Empty | Pick::Failed => false,
        };
        if !current {
            return;
        }
        self.settle(&mut next);
        self.failed_picks = 0;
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
        self.pick = Pick::Empty;
        self.run_dry();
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
        let voices = self.parts_sound();
        self.how = match (&next.transition, voices) {
            (_, false) => Start::Cut,
            (Transition::Crossfade(seconds), true) => Start::Fade(*seconds),
            (Transition::Plan(plan), true) => Start::Fade(plan.length),
            (Transition::Gapless, true) => Start::Fade(GAPLESS_FADE_S),
        };
        self.advance(&next);
        self.drop_next();
        self.want = Want::Single(next.song.clone());
        self.place(next.song, next.path);
    }

    /// Puts what follows into the scene after the lead, as its transition says. A plan
    /// whose start has (nearly) passed becomes a crossfade.
    fn queue_next(&mut self) {
        if self.ends_here() || self.repeats_one() {
            return;
        }
        let (Some(lead), Pick::Ready(next)) = (self.lead.as_ref(), &mut self.pick) else {
            return;
        };
        let position = self.heard.get(&lead.id).copied().unwrap_or(0.0);
        settle(next, position, self.tuning.crossfade_s);
        let (lead_id, next_id) = (lead.id.clone(), next.id.clone());
        let (begin, plan, start_s) = next.transition.follow(&lead_id);
        let (song, path) = (next.song.clone(), next.path.clone());
        let mut source = self.source(&next_id, &song, &path);
        source.begin = begin;
        source.start_s = start_s;

        self.scene.retain(|source| source.id != next_id);
        let mut lead = self.scene.iter_mut().find(|source| source.id == lead_id);
        // The way out of a transition planned before.
        if let Some(lead) = &mut lead {
            lead.ramps.retain(|ramp| ramp.side == Side::Incoming);
        }
        if let Some(plan) = plan {
            let ramp = |side| Ramp {
                plan: plan.clone(),
                side,
                clock: next_id.clone(),
            };
            source.ramps.push(ramp(Side::Incoming));
            if let Some(lead) = lead {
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

    /// New settings: what sounds is leveled anew; the rest is used as it comes.
    fn tune(&mut self, tuning: Tuning) {
        let leveled = tuning.loudness != self.tuning.loudness;
        self.tuning = tuning;
        if !leveled {
            return;
        }
        for source in &mut self.scene {
            let Some(song) = self.names.get(&source.id) else {
                continue;
            };
            let gain = gain_db(song, tuning.loudness);
            if gain == source.track.gain_db {
                continue;
            }
            source.track.gain_db = gain;
            self.dirty = true;
        }
    }

    // ── helpers ──────────────────────────────────────────────────────────────────────

    /// A new source id for `song`.
    fn name(&mut self, song: &Song) -> String {
        self.takes += 1;
        let id = format!("{}#{}", song.id, self.takes);
        self.names.insert(id.clone(), song.clone());
        id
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
    /// `followed` is the source whose position and length the engine reports: a part
    /// played once, it is the song shown, so title and progress belong together.
    pub(crate) fn playing(&self, followed: Option<&str>) -> Option<Song> {
        if let Some(lead) = self.lead.as_ref().filter(|lead| lead.sounding) {
            return Some(lead.song.clone());
        }
        if let Some(id) = followed.filter(|id| self.parts.iter().any(|part| part == id)) {
            return self.song(id);
        }
        self.loudest.as_ref().and_then(|id| match &self.want {
            Want::Scene { parts, .. } => parts
                .iter()
                .find(|part| &part.song.id == id)
                .map(|part| part.song.clone()),
            _ => None,
        })
    }

    pub(crate) fn in_scene(&self) -> bool {
        matches!(&self.want, Want::Scene { parts, .. } if !parts.is_empty())
    }

    /// The voices the engine reports, each named by its song.
    pub(crate) fn voices(&self, engine: Vec<(String, f32, f32)>) -> Vec<(String, f32, f32)> {
        engine
            .into_iter()
            .map(|(id, level, heard)| match self.names.get(&id) {
                Some(song) => (song.id.clone(), level, heard),
                None => (id, level, heard),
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

#[cfg(test)]
mod tests;
