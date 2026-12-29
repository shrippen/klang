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
use std::time::{Duration, Instant};

use klang_dsp::Plan;
use klang_engine::{Event as EngineEvent, Growing, Ramp, Scene, Side, Source, Stream};
use klang_navidrome::{InternetRadio, Scrobble, Song};

use crate::fetches::Fetches;
use crate::mixer::{Made, Transition};
use crate::{Event, Part, Start};

mod ambience;
mod begun;
mod dj;
mod engine;
mod lead;
mod level;
mod live;
mod next;
mod order;
mod outlet;
mod parts;
mod piece;
mod queue;
mod sleep;
mod tempo;
mod tuning;
mod undo;

use ambience::Before;
use begun::Aside;
pub use begun::{Begun, What};
use dj::Booth;
#[cfg(test)]
pub(crate) use dj::Taste;
pub(crate) use dj::{Ask, Take, Wish};
use engine::Losses;
use lead::{Lead, Onset};
use live::Air;
pub use live::{AirState, OnAir, RadioOrigin};
pub(crate) use live::{Heard, News, find_song};
use next::waiting;
pub(crate) use outlet::{Outlet, heard_on};
use parts::{Home, Owed};
pub(crate) use piece::Piece;
use piece::ScenePart;
pub(crate) use queue::Kept;
pub use queue::{Edit, Entry, Guest, Guests, Queue, Repeat, Spot};
use sleep::Timer;
pub use sleep::{Rest, Sleep};
pub use tempo::Tempo;
pub use tuning::Pause;
pub(crate) use tuning::Tuning;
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
    /// A mode's own sound comes on, as a scene of one looping part.
    Ambience {
        mode: String,
        fade_s: f32,
    },
    /// The station is left for the queue.
    LeaveLive,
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
    /// The person asks for the output anew: again, or with another device or sharing.
    OutputAsked,
    /// An output is open that was not before.
    OutputOpened,
    /// The queue of the last run; it waits.
    Restore(Kept),
    /// The queues laid aside in the last run, newest first.
    LayAside(Vec<Kept>),
    /// The queue another device saved on the server, to be listed among those laid aside.
    FromServer(Kept),
    /// The person puts on these songs, from the one at `at`.
    PutOn {
        songs: Vec<Song>,
        at: usize,
        guests: Guests,
    },
    /// The songs for the DJ's ask `ask`; `day` in days since 1970.
    Company {
        ask: u64,
        songs: Vec<Song>,
        day: i64,
    },
    /// The queue the last `PutOn` replaced plays again.
    Undo,
    /// The queue laid aside under this id plays on.
    TakeUp(u32),
    /// The queue laid aside under this id is not wanted any more.
    Forget(u32),
    Stop,
    /// The person tunes to an internet radio.
    Live(InternetRadio, RadioOrigin),
    /// The station of the run before: a mode's ambience or scene keeps its place.
    LiveBack(InternetRadio, RadioOrigin),
    /// What the reception of connection `take` says.
    OnAir {
        take: u64,
        news: News,
    },
    /// The library's song of the title station `radio` named, if it has one.
    Found {
        radio: String,
        title: String,
        song: Option<Song>,
    },
    Sleep(Sleep),
    /// The tempo of the songs from now on.
    Tempo(Tempo),
    /// Time passed; the sleep timer counts on it.
    Tick,
    Engine(EngineEvent),
    /// The settings changed: the decisions use the new values from now on.
    Settings(Tuning),
    /// The file of `piece` is there; `growing` while it is still being downloaded.
    Local {
        piece: Piece,
        path: PathBuf,
        growing: Option<Growing>,
    },
    FetchFailed {
        piece: Piece,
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
    /// The album's list says `then` follows `first`, where their numbers do not.
    AlbumPair {
        first: String,
        then: String,
    },
    /// The person seeked: a song not begun yet starts there.
    Sought(f64),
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
    Fetch(Piece),
    /// Drop its file and fetch it anew.
    Refetch(Piece),
    /// Fetch what follows `current` and plan the transition: `queued`, or without it what
    /// the chooser says.
    Ask {
        ask: u64,
        queued: Option<Song>,
        current: Option<Song>,
        history: Vec<Song>,
    },
    Emit(Event),
    /// Look for a guest, for the DJ.
    Company {
        ask: u64,
        wish: Wish,
    },
    /// Jump to this second of the lead.
    Seek(f64),
    /// End the pause.
    Resume,
    /// Play at this tempo from now on.
    Tempo(Tempo),
    /// Play on through this output: the one before is gone.
    Output(Outlet),
    /// Pause the music (the sleep timer ran out).
    Pause,
    /// Fade the volume to this share, 1 as set; ends with the next resume.
    Hush(f32),
    Scrobble(Song, Scrobble),
    /// A song left the scene after `seconds` heard: one line in the listening log.
    Listen(Song, f64),
    /// Receive `radio` into `stream`; what was received before ends.
    Tune {
        take: u64,
        radio: InternetRadio,
        origin: RadioOrigin,
        stream: Stream,
    },
    /// Receive nothing.
    Untune,
    /// Look for the title station `radio` named in the library.
    Search {
        radio: String,
        title: String,
    },
}

/// A device lost again within this time did not come back.
const LOST_AGAIN: Duration = Duration::from_secs(2);

/// What should play.
// One value per message; a box would only add a step for every reader.
#[allow(clippy::large_enum_variant)]
enum Want {
    Nothing,
    /// One song after another; the song the lead should be.
    Single(Song),
    /// A mode's own scene: several songs at once.
    Scene {
        parts: Vec<ScenePart>,
        fade_s: f32,
    },
    /// An internet radio, see `air`.
    Live,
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

pub(crate) struct Core {
    tuning: Tuning,
    want: Want,
    /// How the wanted lead comes in, used when it is placed.
    how: Start,
    lead: Option<Lead>,
    pick: Pick,
    /// The lead the pick was asked for: its entry and song.
    asked_for: Option<(Option<u32>, String)>,
    queue: Arc<Queue>,
    booth: Booth,
    aside: Aside,
    /// The queue's entry the pick stands for; none: the chooser's.
    follows: Option<u32>,
    /// The next song placed ends the pause.
    wake: bool,
    /// It was placed: the pause ends once the scene is sent.
    resume: bool,
    /// The person or the timer paused the music.
    paused: bool,
    /// How the music was as the first of the modes opened; none outside of them.
    before: Option<Before>,
    /// An ambience was asked for and has not sounded yet: it ends a pause made before.
    wakes: bool,
    /// A pause the ambience ended comes back once the scene is sent.
    repause: bool,
    /// Go to what follows as soon as it is there.
    skip: bool,
    owed: Owed,
    sleep: Timer,
    /// The tempo the person set, and the one the engine was told.
    tempo: Tempo,
    sent: Tempo,
    scene: Vec<Source>,
    glide_s: f32,
    /// The scene changed since it was last sent.
    dirty: bool,
    /// Every source id placed, with what it plays: events name sources.
    names: HashMap<String, Piece>,
    fetches: Fetches,
    history: Vec<Song>,
    /// Songs an album's list put one after the other: see `level`.
    pairs: HashSet<(String, String)>,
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
    losses: Losses,
    /// The station tuned to, also while a mode's scene is over it.
    air: Option<Air>,
    /// A search for a station's title is under way.
    seeking: bool,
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
            asked_for: None,
            queue: Arc::default(),
            booth: Booth::default(),
            aside: Aside::default(),
            follows: None,
            wake: false,
            resume: false,
            paused: false,
            before: None,
            wakes: false,
            repause: false,
            skip: false,
            owed: Owed::Nothing,
            sleep: Timer::Off,
            tempo: Tempo::NORMAL,
            sent: Tempo::NORMAL,
            scene: Vec::new(),
            glide_s: 0.0,
            dirty: false,
            names: HashMap::new(),
            fetches: Fetches::default(),
            history: Vec::new(),
            pairs: HashSet::new(),
            heard: HashMap::new(),
            begun: HashMap::new(),
            counted: None,
            recounted: HashSet::new(),
            parts: Vec::new(),
            over: Vec::new(),
            loudest: None,
            losses: Losses::default(),
            air: None,
            seeking: false,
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
        self.settle_air();
        self.invite();
        // Before the scene: its first sound is at its own tempo.
        self.settle_tempo();
        self.relevel_waiting();
        if std::mem::take(&mut self.dirty) {
            let scene = Scene {
                sources: self.scene.clone(),
                glide_s: self.glide_s,
            };
            self.effects.push(Effect::Scene(scene));
        }
        // After the scene: before it, the old song would sound for a moment.
        if std::mem::take(&mut self.resume) {
            self.paused = false;
            self.effects.push(Effect::Resume);
        }
        if std::mem::take(&mut self.repause) {
            self.effects.push(Effect::Pause);
        }
        // A song took over: how the queue was is no matter any more.
        if !matches!(self.want, Want::Scene { .. }) {
            self.before = None;
        }
        std::mem::take(&mut self.effects)
    }

    /// What the engine, the jobs and the settings say.
    fn fact(&mut self, input: Input, now: Instant) {
        match input {
            Input::Engine(event) => self.engine(event, now),
            Input::Settings(tuning) => self.tune(tuning),
            Input::OutputAsked => self.losses = Losses::default(),
            Input::OutputOpened => self.losses.opened(now),
            wish @ (Input::Sleep(_) | Input::Tempo(_)) => self.how_it_plays(wish, now),
            Input::Tick => self.tick(now),
            Input::Local {
                piece,
                path,
                growing,
            } => self.local(piece, path, growing, now),
            Input::FetchFailed { piece, why } => self.fetch_failed(piece, why),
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
            pick @ (Input::PickFailed { .. }
            | Input::NothingMore { .. }
            | Input::AlbumPair { .. }) => self.pick_fact(pick),
            Input::Position { id, seconds } => self.position(id, seconds),
            station @ (Input::OnAir { .. } | Input::Found { .. }) => self.air_fact(station),
            Input::Sought(seconds) => self.sought(seconds),
            // The person's wishes went to `person`.
            other => self.booth_fact(other),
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
        // A station plays on; they wait behind it.
        if matches!(self.want, Want::Live) {
            return;
        }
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
        self.parts.clear();
        self.set_scene(Vec::new(), 0.0);
    }

    // ── files ────────────────────────────────────────────────────────────────────────

    /// Fetches `piece` unless it is local, on its way or broken.
    fn fetch(&mut self, piece: &Piece) {
        if self.fetches.claim(piece.id()) {
            self.effects.push(Effect::Fetch(piece.clone()));
        }
    }

    fn place_or_fetch(&mut self, song: Song) {
        match self.fetches.path(&song.id).cloned() {
            Some(path) => self.place(song, path),
            None => self.fetch(&Piece::Song(song)),
        }
    }

    fn local(&mut self, piece: Piece, path: PathBuf, growing: Option<Growing>, now: Instant) {
        self.fetches
            .arrived_at(piece.id().to_string(), path.clone(), growing, now);
        match &self.want {
            Want::Scene { .. } => self.parts_scene(),
            Want::Single(wanted) if wanted.id == piece.id() && !self.leads(piece.id()) => {
                if let Piece::Song(song) = piece {
                    self.place(song, path)
                }
            }
            _ => {}
        }
    }

    /// Whether the lead plays `song` already.
    fn leads(&self, song: &str) -> bool {
        self.lead.as_ref().is_some_and(|lead| lead.song.id == song)
    }

    fn fetch_failed(&mut self, piece: Piece, why: String) {
        let song = match piece {
            Piece::Song(song) => song,
            Piece::Ambience { .. } => return self.no_ambience(&piece, &why),
            // Never fetched.
            Piece::Live { .. } => return,
        };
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
        // The song before still plays, or is about to: it stays the lead, and what follows
        // it is asked.
        let placed = |lead: &&Lead| self.scene.iter().any(|source| source.id == lead.id);
        if let Some(lead) = self.lead.as_ref().filter(placed) {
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
            // A pick held back while that song was on its way joins now.
            if self
                .lead
                .as_ref()
                .is_some_and(|lead| lead.onset == Onset::Begun)
            {
                self.queue_next();
            }
            return;
        }
        self.move_on();
    }

    /// What the person asked for is on its way: the song, or a part.
    pub(super) fn coming(&self) -> bool {
        match &self.want {
            Want::Single(song) => self.fetches.pending(&song.id),
            Want::Scene { parts, .. } => parts
                .iter()
                .any(|part| self.fetches.pending(part.piece.id())),
            Want::Nothing | Want::Live => false,
        }
    }

    // ── the lead ─────────────────────────────────────────────────────────────────────

    /// `song` becomes the lead source, coming in as `how` says: cut, or faded in over
    /// what sounds (single songs lead out along a crossfade; voices glide out).
    fn place(&mut self, song: Song, path: PathBuf) {
        // A pick is for one lead: whatever brought another one here, it asks anew.
        let lead_for = Some((self.queue.playing(), song.id.clone()));
        if self.asked_for != lead_for {
            self.drop_next();
        }
        let id = self.name(&song);
        let mut lead = self.source(&id, &Piece::Song(song.clone()), &path);
        if self.queue.waits().is_some() {
            lead.start_s = self.queue_mut().sound();
            self.keep_level(&mut lead);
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
        let mut onset = Onset::Awaited;
        if let Some(old) = self.lead.take() {
            if old.onset.on() {
                onset = Onset::Replaces;
            }
            self.history.push(old.song);
        }
        self.lead = Some(Lead {
            id,
            song,
            key: self.queue.playing(),
            position_s,
            onset,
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

    /// New settings: what sounds is leveled anew; the rest is used as it comes.
    fn tune(&mut self, tuning: Tuning) {
        let leveled = tuning.loudness != self.tuning.loudness;
        let was = self.tuning.dj_mode;
        let booked = tuning.dj != self.tuning.dj || tuning.dj_mode != was;
        self.tuning = tuning;
        if booked {
            self.booth_changed(was);
        }
        if !tuning.tempo_button {
            self.tempo = Tempo::NORMAL;
        }
        if !tuning.ambience
            && self.ambient().is_some()
            && let Want::Scene { fade_s, .. } = self.want
        {
            self.give_way(fade_s);
        }
        if leveled {
            self.relevel();
        }
    }

    // ── helpers ──────────────────────────────────────────────────────────────────────

    fn set_scene(&mut self, sources: Vec<Source>, glide_s: f32) {
        self.scene = sources;
        self.glide_s = glide_s;
        self.dirty = true;
    }

    fn emit(&mut self, event: Event) {
        self.effects.push(Effect::Emit(event));
    }

    // ── what the status shows ────────────────────────────────────────────────────────

    /// The song playing: the lead once it is on, or the loudest voice.
    /// `followed` is the source whose position and length the engine reports: a part
    /// played once, it is the song shown, so title and progress belong together.
    pub(crate) fn playing(&self, followed: Option<&str>) -> Option<Song> {
        if let Some(lead) = self.lead.as_ref().filter(|lead| lead.onset.on()) {
            return Some(lead.song.clone());
        }
        let part = |id: &&str| self.parts.iter().any(|part| part == id);
        if let Some(song) = followed.filter(part).and_then(|id| self.song(id)) {
            return Some(song);
        }
        self.loudest.as_ref().and_then(|id| match &self.want {
            Want::Scene { parts, .. } => parts
                .iter()
                .filter_map(|part| part.piece.song())
                .find(|song| &song.id == id)
                .cloned(),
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
            .filter_map(|(id, level, heard)| match self.names.get(&id) {
                Some(piece) => Some((piece.song()?.id.clone(), level, heard)),
                None => Some((id, level, heard)),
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
