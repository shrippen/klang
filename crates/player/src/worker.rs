//! The player's thread: listens to the mode, the engine and its own background jobs.
//!
//! ```text
//!  song starts ─▶ job: chooser.next ─▶ fetch ─▶ Next(fallback) ─▶ engine.queue (crossfade)
//!                                           └─▶ transition plan ─▶ Next(plan) ─▶ engine.queue (plan)
//! ```
//! Each job carries the generation it was started in; a result from an older one (the
//! song changed meanwhile) is dropped.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use crossbeam_channel::{Receiver, Sender, select};
use klang_dsp::Levels;
use klang_engine::{Engine, Event as EngineEvent, Track, Transition};
use klang_navidrome::{Scrobble, Song};

use crate::chooser::{Chooser, Context, Shuffle};
use crate::fetches::{Fetches, Unplayable};
use crate::history::{self, Listen};
use crate::library::Library;
use crate::mixer::{Made, Mixer};
use crate::settings::{Loudness, Settings};
use crate::{Command, Event, Start, Status};

/// How often the status refreshes without anything else happening.
const TICK: Duration = Duration::from_millis(100);
/// A plan must start at least this far ahead of the playing position to be taken.
const PLAN_MARGIN_S: f64 = 2.0;
/// A song counts as played after this much of it (Last.fm's rule is half, or 4 minutes).
const PLAYED_SHARE: f64 = 0.5;
const PLAYED_MAX_S: f64 = 240.0;

pub(crate) struct Wires {
    pub(crate) commands: Receiver<Command>,
    pub(crate) events: Sender<Event>,
    pub(crate) levels: Sender<Levels>,
    pub(crate) status: Arc<Mutex<Status>>,
}

pub(crate) struct Parts {
    pub(crate) engine: Engine,
    pub(crate) library: Library,
    pub(crate) haptik: crate::HaptikSlot,
    pub(crate) settings: Arc<Mutex<Settings>>,
    pub(crate) cache: PathBuf,
}

/// What background jobs report.
// One value per message; a box would only add a step for every reader.
#[allow(clippy::large_enum_variant)]
enum Job {
    /// A song to play now is local.
    Fetched {
        generation: u64,
        song: Song,
        path: PathBuf,
        how: Start,
    },
    /// A song whose file would not play is local again.
    Refetched {
        song: Song,
        path: PathBuf,
    },
    /// A song for the voices is local.
    Local {
        song: Song,
        path: PathBuf,
    },
    /// The next song and how it follows; sent once quickly, again with a better plan.
    Next {
        generation: u64,
        song: Song,
        path: PathBuf,
        transition: Transition,
        made: Made,
    },
    /// The chooser has nothing more.
    Nothing {
        generation: u64,
    },
    Failed {
        song: Song,
        why: String,
    },
}

struct Local {
    song: Song,
    path: PathBuf,
}

struct Worker {
    parts: Parts,
    wires: Wires,
    mixer: Arc<Mixer>,
    chooser: Arc<Mutex<Box<dyn Chooser>>>,
    jobs: (Sender<Job>, Receiver<Job>),
    generation: u64,
    current: Option<Local>,
    next: Option<(Local, Made)>,
    history: Vec<Song>,
    /// The furthest position heard per song, for the scrobble rule and the log.
    heard: HashMap<String, f64>,
    /// Songs local or on their way, for the voices.
    fetches: Fetches,
    /// A song that played alone and is being fetched again. The person's next choice
    /// (start, voices, list, skip, stop) drops it; the chooser's does not.
    replay: Option<String>,
    /// The voices asked for last, with their fade.
    voices: Option<(Vec<crate::Voice>, f32)>,
}

pub(crate) fn spawn(parts: Parts, wires: Wires) -> JoinHandle<()> {
    let mixer = Arc::new(Mixer::new(parts.library.clone(), &parts.cache));
    let shuffle: Box<dyn Chooser> = Box::new(Shuffle);
    let worker = Worker {
        parts,
        wires,
        mixer,
        chooser: Arc::new(Mutex::new(shuffle)),
        jobs: crossbeam_channel::unbounded(),
        generation: 0,
        current: None,
        next: None,
        history: Vec::new(),
        heard: HashMap::new(),
        fetches: Fetches::default(),
        replay: None,
        voices: None,
    };
    std::thread::Builder::new()
        .name("klang-player".into())
        .spawn(move || worker.run())
        .expect("the player thread starts")
}

#[derive(PartialEq)]
enum Flow {
    Go,
    Quit,
}

impl Worker {
    fn run(mut self) {
        let (commands, engine_events, levels) = (
            self.wires.commands.clone(),
            self.parts.engine.events().clone(),
            self.parts.engine.levels().clone(),
        );
        let jobs = self.jobs.1.clone();

        loop {
            let flow = select! {
                recv(commands) -> command => match command {
                    Ok(command) => self.command(command),
                    Err(_) => Flow::Quit,
                },
                recv(engine_events) -> event => {
                    if let Ok(event) = event { self.engine_event(event); }
                    Flow::Go
                },
                recv(levels) -> level => {
                    if let Ok(level) = level { self.level(level); }
                    Flow::Go
                },
                recv(jobs) -> job => {
                    if let Ok(job) = job { self.job(job); }
                    Flow::Go
                },
                default(TICK) => Flow::Go,
            };
            if flow == Flow::Quit {
                return;
            }
            self.publish();
        }
    }

    fn command(&mut self, command: Command) -> Flow {
        self.drop_replay(&command);
        match command {
            Command::Start(song, chooser, how) => {
                if let Some(chooser) = chooser
                    && let Ok(mut current) = self.chooser.lock()
                {
                    *current = chooser;
                }
                self.go();
                self.fetch_now(song, how);
            }
            Command::Voices(voices, fade_s) => {
                self.go();
                self.sing(voices, fade_s);
            }
            Command::Choose(chooser) => {
                // A list takes over from the voices: they must not come back.
                self.voices = None;
                if let Ok(mut current) = self.chooser.lock() {
                    *current = chooser;
                }
                self.prepare_next();
            }
            Command::Skip => self.skip(),
            Command::Pause => self.pause(),
            Command::Resume => {
                self.go();
                self.parts.engine.resume();
            }
            Command::Seek(seconds) => self.parts.engine.seek(seconds),
            Command::Stop => self.stop(),
            Command::Volume(volume) => self.parts.engine.set_volume(volume),
            Command::Dsp(dsp) => self.set_dsp(*dsp),
            Command::Mix(mix) => self.edit(|settings| settings.mix = *mix),
            Command::Quit => return Flow::Quit,
        }
        Flow::Go
    }

    fn edit(&self, change: impl FnOnce(&mut Settings)) {
        if let Ok(mut settings) = self.parts.settings.lock() {
            change(&mut settings);
        }
    }

    fn settings(&self) -> Settings {
        self.parts
            .settings
            .lock()
            .map(|settings| settings.clone())
            .unwrap_or_default()
    }

    fn set_dsp(&mut self, dsp: klang_dsp::DspSettings) {
        self.parts.engine.set_dsp(&dsp);
        self.edit(|settings| settings.dsp = dsp);
    }

    /// Music again after a pause or stop: the haptics follow it again.
    fn go(&self) {
        if let Some(haptik) = self.haptik() {
            haptik.go();
        }
    }

    fn pause(&self) {
        self.parts.engine.pause();
        if let Some(haptik) = self.haptik() {
            haptik.halt();
        }
    }

    fn stop(&mut self) {
        self.generation += 1;
        self.voices = None;
        self.parts.engine.stop();
        self.current = None;
        self.next = None;
        if let Some(haptik) = self.haptik() {
            haptik.halt();
        }
    }

    /// Downloads `song` in the background, then plays it.
    fn fetch_now(&mut self, song: Song, how: Start) {
        self.voices = None;
        self.generation += 1;
        self.next = None;
        self.parts.engine.unqueue();

        let (generation, library, jobs) = (
            self.generation,
            self.parts.library.clone(),
            self.jobs.0.clone(),
        );
        std::thread::spawn(move || {
            let job = match library.fetch(&song) {
                Ok(path) => Job::Fetched {
                    generation,
                    song,
                    path,
                    how,
                },
                Err(why) => Job::Failed {
                    song,
                    why: why.to_string(),
                },
            };
            let _ = jobs.send(job);
        });
    }

    /// A fetched song starts: cut in, or faded in from what plays.
    fn begin(&mut self, local: Local, how: Start) {
        self.fetches
            .arrived(local.song.id.clone(), local.path.clone());
        let track = self.track(&local);
        match how {
            Start::Cut => {
                self.parts.engine.play(track);
                if let Some(old) = self.current.replace(local) {
                    self.history.push(old.song);
                }
            }
            Start::Fade(seconds) => {
                // The engine reports it started; `started` then makes it current.
                self.parts.engine.queue(track, Transition::Now(seconds));
                let made = Made::Crossfade {
                    why: "chosen".into(),
                };
                self.next = Some((local, made));
            }
        }
    }

    /// Wants these voices; fetches what is not local yet and lets the rest sing now.
    fn sing(&mut self, voices: Vec<crate::Voice>, fade_s: f32) {
        if self.voices.is_none() {
            // What was queued for a single song no longer follows.
            self.generation += 1;
            self.next = None;
        }
        for voice in &voices {
            self.fetch_local(voice.song.clone());
        }
        self.voices = Some((voices, fade_s));
        self.try_sing();
    }

    fn fetch_local(&mut self, song: Song) {
        if !self.fetches.claim(&song.id) {
            return;
        }
        let (library, jobs) = (self.parts.library.clone(), self.jobs.0.clone());
        std::thread::spawn(move || {
            let job = match library.fetch(&song) {
                Ok(path) => Job::Local { song, path },
                Err(why) => Job::Failed {
                    song,
                    why: why.to_string(),
                },
            };
            let _ = jobs.send(job);
        });
    }

    /// Hands the engine the voices whose files are local; the loudest counts as the
    /// song playing.
    fn try_sing(&mut self) {
        let Some((voices, fade_s)) = self.voices.clone() else {
            return;
        };
        let mut sung = Vec::new();
        let mut loudest: Option<(Local, f32)> = None;
        for voice in voices {
            let Some(path) = self.fetches.path(&voice.song.id).cloned() else {
                continue;
            };
            let local = Local {
                song: voice.song,
                path,
            };
            sung.push(klang_engine::Voice {
                track: self.track(&local),
                gain: voice.gain,
                start_s: voice.start_s,
            });
            if loudest.as_ref().is_none_or(|(_, gain)| voice.gain > *gain) {
                loudest = Some((local, voice.gain));
            }
        }
        if sung.is_empty() {
            return;
        }
        self.parts.engine.voices(sung, fade_s);

        let Some((loudest, _)) = loudest else {
            return;
        };
        if self
            .current
            .as_ref()
            .is_none_or(|current| current.song.id != loudest.song.id)
        {
            self.emit(Event::Playing(loudest.song.clone()));
            self.current = Some(loudest);
        }
    }

    fn skip(&mut self) {
        match self.next.take() {
            Some((local, _)) => {
                self.generation += 1;
                self.parts.engine.play(self.track(&local));
                self.current = Some(local);
            }
            None => self.prepare_next(),
        }
    }

    fn engine_event(&mut self, event: EngineEvent) {
        match event {
            EngineEvent::Started { id } => self.started(&id),
            EngineEvent::Mixing { from, to } => {
                let song = |id: &str| self.find(id).cloned();
                if let (Some(from), Some(to)) = (song(&from), song(&to)) {
                    self.emit(Event::Mixing { from, to });
                }
            }
            EngineEvent::Ended { id } => self.ended(&id),
            EngineEvent::Failed { id, why } => self.unplayable(id, why),
            EngineEvent::Idle => {
                self.current = None;
                self.emit(Event::Idle);
            }
            EngineEvent::DeviceLost { why } => {
                self.emit(Event::Trouble(format!("audio device: {why}")))
            }
        }
    }

    /// A song the player knows: playing, next, a voice, or played before.
    fn find(&self, id: &str) -> Option<&Song> {
        let current = self.current.as_ref().map(|local| &local.song);
        let next = self.next.as_ref().map(|(local, _)| &local.song);
        let voices = self
            .voices
            .iter()
            .flat_map(|(voices, _)| voices.iter().map(|v| &v.song));
        current
            .into_iter()
            .chain(next)
            .chain(voices)
            .chain(self.history.iter().rev())
            .find(|song| song.id == id)
    }

    /// Drops the song's file and downloads it anew, in one step off this thread (forgetting
    /// waits for a running download), so nothing picks up the file in between.
    fn fetch_again(&mut self, id: &str) {
        let library = self.parts.library.clone();
        let Some(song) = self.find(id).cloned() else {
            let id = id.to_string();
            std::thread::spawn(move || library.forget(&id));
            return;
        };
        self.fetches.claim(id);
        let jobs = self.jobs.0.clone();
        std::thread::spawn(move || {
            library.forget(&song.id);
            let job = match library.fetch(&song) {
                Ok(path) => Job::Refetched { song, path },
                Err(why) => Job::Failed {
                    song,
                    why: why.to_string(),
                },
            };
            let _ = jobs.send(job);
        });
    }

    /// The person chose what plays: a song being fetched again does not cut in.
    fn drop_replay(&mut self, command: &Command) {
        if command.chooses() {
            self.replay = None;
        }
    }

    /// A file would not play. The first time it is dropped and fetched again quietly (it
    /// may have been trimmed away); fresh and still unplayable, it is reported. A song
    /// that played alone plays again when the fresh file comes, unless the person chose
    /// something else by then (the chooser's next song does not count).
    fn unplayable(&mut self, id: String, why: String) {
        match self.fetches.unplayable(&id, Instant::now()) {
            Unplayable::Again => self.fetch_again(&id),
            Unplayable::Pending => {}
            Unplayable::Broken => {
                self.replay = None;
                if let Some(song) = self.find(&id).cloned() {
                    self.emit(Event::Failed { song, why });
                }
                return;
            }
        }
        if self.voices.is_none() {
            self.replay = Some(id);
        }
    }

    /// The fresh file of a song that would not play: a voice sings again, a song that
    /// played alone plays again if it is still the one wanted.
    fn refetched(&mut self, song: Song, path: PathBuf) {
        self.fetches.arrived(song.id.clone(), path.clone());
        if self.replay.as_ref() != Some(&song.id) {
            self.try_sing();
            return;
        }
        self.replay = None;
        self.begin(Local { song, path }, Start::Cut);
    }

    /// A song started: it becomes current, and the one after it is prepared.
    fn started(&mut self, id: &str) {
        let arrived = self
            .next
            .as_ref()
            .is_some_and(|(local, _)| local.song.id == id);
        if arrived
            && let Some((local, _)) = self.next.take()
            && let Some(old) = self.current.replace(local)
        {
            self.history.push(old.song);
        }
        let Some(current) = self.current.as_ref() else {
            return;
        };

        let song = current.song.clone();
        self.scrobble(&song, Scrobble::NowPlaying);
        self.emit(Event::Playing(song));
        self.prepare_next();
    }

    fn ended(&mut self, id: &str) {
        let Some(song) = self.find(id).cloned() else {
            return;
        };
        let heard = self.heard.remove(id).unwrap_or(0.0);
        let length = f64::from(song.duration_s);
        if heard >= (length * PLAYED_SHARE).min(PLAYED_MAX_S) {
            self.scrobble(&song, Scrobble::Played);
        }
        let listen = Listen {
            year: history::this_year(),
            album_id: song.album_id.clone(),
            seconds: heard,
        };
        history::append(self.parts.library.history_file(), listen);
    }

    fn scrobble(&self, song: &Song, kind: Scrobble) {
        let (library, id) = (self.parts.library.clone(), song.id.clone());
        std::thread::spawn(move || {
            if let Err(why) = library.scrobble(&id, kind) {
                log::warn!("scrobble: {why}");
            }
        });
    }

    fn level(&self, level: Levels) {
        if let Some(haptik) = self.haptik() {
            haptik.feed(&[level]);
        }
        // A mode that does not read levels just misses them.
        let _ = self.wires.levels.try_send(level);
    }

    /// Asks the chooser in the background for what follows the current song.
    fn prepare_next(&mut self) {
        self.generation += 1;
        self.next = None;
        self.parts.engine.unqueue();

        let current = self
            .current
            .as_ref()
            .map(|local| (local.song.clone(), local.path.clone()));
        let job = NextJob {
            generation: self.generation,
            library: self.parts.library.clone(),
            mixer: self.mixer.clone(),
            chooser: self.chooser.clone(),
            history: self.history.clone(),
            current,
            mix: self.settings().mix,
            jobs: self.jobs.0.clone(),
        };
        std::thread::spawn(move || job.run());
    }

    fn job(&mut self, job: Job) {
        match job {
            Job::Fetched {
                generation,
                song,
                path,
                how,
            } if generation == self.generation => self.begin(Local { song, path }, how),
            // Too late to play, but it is local now.
            Job::Fetched { song, path, .. } => self.fetches.arrived(song.id, path),
            Job::Refetched { song, path } => self.refetched(song, path),
            Job::Local { song, path } => {
                self.fetches.arrived(song.id.clone(), path.clone());
                self.try_sing();
            }
            Job::Next {
                generation,
                song,
                path,
                transition,
                made,
            } if generation == self.generation => {
                self.queue(Local { song, path }, transition, made);
            }
            Job::Nothing { generation } if generation == self.generation => self.next = None,
            Job::Failed { song, why } => {
                self.fetches.failed(&song.id);
                self.emit(Event::Failed { song, why });
            }
            _ => {}
        }
    }

    /// Queues the next song. A plan whose start has already passed becomes a crossfade.
    fn queue(&mut self, local: Local, transition: Transition, made: Made) {
        let position = self.parts.engine.status().position_s;
        let (transition, made) = match &transition {
            Transition::Plan(plan) if plan.start < position + PLAN_MARGIN_S => {
                let why = "the mix point had passed".to_string();
                (
                    Transition::Crossfade(self.settings().mix.crossfade_s),
                    Made::Crossfade { why },
                )
            }
            _ => (transition, made),
        };

        self.parts.engine.queue(self.track(&local), transition);
        self.emit(Event::Next(local.song.clone(), made.clone()));
        self.next = Some((local, made));
    }

    fn track(&self, local: &Local) -> Track {
        Track {
            id: local.song.id.clone(),
            path: local.path.clone(),
            gain_db: gain_db(&local.song, self.settings().loudness),
            length_s: None,
        }
    }

    fn publish(&mut self) {
        let engine = self.parts.engine.status();
        if let Some(id) = engine.playing.as_ref() {
            let heard = self.heard.entry(id.clone()).or_insert(0.0);
            *heard = heard.max(engine.position_s);
        }

        let Ok(mut status) = self.wires.status.lock() else {
            return;
        };
        *status = Status {
            song: self.current.as_ref().map(|local| local.song.clone()),
            next: self
                .next
                .as_ref()
                .map(|(local, made)| (local.song.clone(), made.clone())),
            position_s: engine.position_s,
            length_s: engine.length_s,
            paused: engine.paused,
            mixing: engine.mixing,
            layout: engine.layout,
            haptik: self.haptik().map(|haptik| haptik.status()),
            voices: engine.voices,
        };
    }

    fn haptik(&self) -> Option<Arc<klang_haptik::Haptik>> {
        self.parts
            .haptik
            .lock()
            .ok()
            .and_then(|haptik| haptik.clone())
    }

    fn emit(&self, event: Event) {
        let _ = self.wires.events.send(event);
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

/// Finding the next song and its transition, off the player's thread.
struct NextJob {
    generation: u64,
    library: Library,
    mixer: Arc<Mixer>,
    chooser: Arc<Mutex<Box<dyn Chooser>>>,
    history: Vec<Song>,
    current: Option<(Song, PathBuf)>,
    mix: crate::settings::Mix,
    jobs: Sender<Job>,
}

impl NextJob {
    fn run(self) {
        let generation = self.generation;
        let Some(song) = self.choose() else {
            let _ = self.jobs.send(Job::Nothing { generation });
            return;
        };
        let path = match self.library.fetch(&song) {
            Ok(path) => path,
            Err(why) => {
                let _ = self.jobs.send(Job::Failed {
                    song,
                    why: why.to_string(),
                });
                return;
            }
        };

        // Something is queued at once; the plan, which may take a minute, replaces it.
        let fallback = Transition::Crossfade(self.mix.crossfade_s);
        let quick = Made::Crossfade {
            why: "planning".into(),
        };
        let _ = self.jobs.send(Job::Next {
            generation,
            song: song.clone(),
            path: path.clone(),
            transition: fallback,
            made: quick,
        });

        let Some((current, current_path)) = self.current.as_ref() else {
            return;
        };
        let (transition, made) =
            self.mixer
                .transition((current, current_path), (&song, &path), &self.mix);
        let _ = self.jobs.send(Job::Next {
            generation,
            song,
            path,
            transition,
            made,
        });
    }

    fn choose(&self) -> Option<Song> {
        let mut chooser = self.chooser.lock().ok()?;
        let current = self.current.as_ref().map(|(song, _)| song);
        let context = Context {
            library: &self.library,
            current,
            history: &self.history,
        };
        chooser.next(&context)
    }
}
