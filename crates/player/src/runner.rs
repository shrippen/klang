//! The player's thread: hands the core what happens and carries out what it decides.
//!
//! ```text
//!  mode ── commands ─┐                         ┌─▶ engine.set(scene)
//!  engine ─ events ──┼─▶ runner ─▶ Core::step ─┼─▶ pools: fetch, ask, scrobble; plans apart
//!  pool ─── facts ───┤      ▲                  ├─▶ events to the mode
//!  clock ── tick ────┘      └── status ◀───────┴─▶ listening log
//! ```
//! The runner decides nothing about what plays; it owns the clock, the threads and I/O.

use std::cell::Cell;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use crossbeam_channel::{Receiver, Sender, select};
use klang_dsp::Levels;
use klang_engine::{Engine, Event as EngineEvent};
use klang_navidrome::{Scrobble, Song};

use crate::ambience::{self, Kept};
use crate::chooser::{Chooser, Radio, Shuffle};
use crate::core::{Core, Effect, Input, Outlet, Piece, Tuning, Wanted, Wish, find_song};
use crate::date::clock_now;
use crate::history::{self, Listen};
use crate::keep::Keeper;
use crate::library::Library;
use crate::mixer::Mixer;
use crate::pool::{Lane, Pool};
use crate::serverqueue::Sound;
use crate::settings::{MixMode, Settings, SettingsCell};
use crate::station::Station;
use crate::{Command, Event, Haptics, Status, Transport};

mod bars;
mod device;
mod heard;
mod next;
mod openings;
mod origin;
mod radio;
mod refusal;
mod reopen;
mod report;
mod sync;

use bars::BarsJob;
use device::Devices;
use next::NextJob;
use openings::Openings;
use origin::{Choice, Origin};
use refusal::Refusal;
use reopen::Change;
use report::Reports;
use sync::Sync;

/// How often positions and the status refresh without anything else happening.
const TICK: Duration = Duration::from_millis(100);
/// Songs looked through for a station's title.
const TITLE_HITS: usize = 20;
/// Told once when HE-AAC plays without its SBR; `TroubleMessage.qml` words it in German.
const NO_SBR: &str = "HE-AAC: this system cannot decode it fully, so such music plays \
                      without its highs, some in mono. Install the full libfdk-aac \
                      (Fedora: package fdk-aac from RPM Fusion nonfree).";
/// The longest the DJ's question to the servers may take, all of it.
const COMPANY_LIMIT: Duration = Duration::from_secs(10);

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
    pub(crate) settings: SettingsCell,
    pub(crate) cache: PathBuf,
}

struct Runner {
    parts: Parts,
    /// At rest no level reaches a device, also not one connected meanwhile.
    haptics: Haptics,
    /// What the engine and the core were last set to, to tell what changed.
    applied: Settings,
    /// What the engine was last asked to play into.
    outlet: Outlet,
    /// Why the card asked for alone is not open so.
    refusal: Refusal,
    openings: Openings,
    devices: Devices,
    wires: Wires,
    core: Core,
    /// The share of the volume the sleep timer leaves.
    hush: f32,
    /// The station being received; dropping it stops, without waiting for the network.
    tuner: Option<crate::on_air::Reception>,
    /// Writes the queue for the next run, if the app wants it kept.
    keeper: Option<Keeper>,
    /// The queue on the server; only for a queue that is kept.
    sync: Option<Sync>,
    /// What plays, told to the server.
    reports: Reports,
    pool: Pool,
    plans: Pool,
    /// The DJ's questions, one at a time: a slow server holds up nothing else.
    guests: Pool,
    /// The bars for skips, one at a time: nobody waits for them.
    bars: Pool,
    /// The song whose whole grid was asked last: an older one is not analysed.
    latest_grid: Arc<AtomicU64>,
    /// The DJ's latest ask: an older one is not carried on.
    wished: Arc<AtomicU64>,
    mixer: Arc<Mixer>,
    chooser: Arc<Mutex<Box<dyn Chooser>>>,
    /// The chooser's station; kept apart, its lock is held while the chooser asks.
    station: Option<Station>,
    /// Which songs heard came from a radio, for the history.
    origin: Origin,
    /// The chooser's latest ask, so stale plans stop early.
    latest: Arc<AtomicU64>,
    /// Results of background jobs, as inputs for the core.
    facts: (Sender<Input>, Receiver<Input>),
}

#[derive(PartialEq)]
enum Flow {
    Go,
    Quit,
}

pub(crate) fn spawn(parts: Parts, wires: Wires) -> JoinHandle<()> {
    let runner = Runner::new(parts, wires);
    std::thread::Builder::new()
        .name("klang-player".into())
        .spawn(move || runner.run())
        .expect("the player thread starts")
}

/// The DJ's ask that no question has: asks count from 1.
const NO_ASK: u64 = 0;

impl Drop for Runner {
    /// The player ends: no question to the servers is wanted any more.
    fn drop(&mut self) {
        self.wished.store(NO_ASK, Ordering::Release);
        self.latest_grid.fetch_add(1, Ordering::AcqRel);
    }
}

impl Runner {
    fn new(parts: Parts, wires: Wires) -> Runner {
        let mixer = Arc::new(Mixer::new(parts.library.clone(), &parts.cache));
        let shuffle: Box<dyn Chooser> = Box::new(Shuffle);
        let applied = parts.settings.get();
        let tuning = tuning(&applied);
        let reports = Reports::new(parts.library.clone());
        Runner {
            parts,
            haptics: Haptics::Follow,
            applied,
            outlet: Outlet::Chosen,
            refusal: Refusal::default(),
            openings: Openings::default(),
            devices: Devices::default(),
            wires,
            core: Core::new(tuning),
            hush: 1.0,
            tuner: None,
            keeper: None,
            sync: None,
            reports,
            pool: Pool::new(Lane::Downloads),
            plans: Pool::new(Lane::Plans),
            guests: Pool::new(Lane::Guests),
            bars: Pool::new(Lane::Bars),
            latest_grid: Arc::new(AtomicU64::new(0)),
            wished: Arc::new(AtomicU64::new(0)),
            mixer,
            chooser: Arc::new(Mutex::new(shuffle)),
            station: None,
            origin: Origin::default(),
            latest: Arc::new(AtomicU64::new(0)),
            facts: crossbeam_channel::unbounded(),
        }
    }

    fn run(mut self) {
        let (commands, engine_events, levels) = (
            self.wires.commands.clone(),
            self.parts.engine.events().clone(),
            self.parts.engine.levels().clone(),
        );
        let facts = self.facts.1.clone();

        loop {
            let flow = select! {
                recv(commands) -> command => match command {
                    Ok(command) => self.command(command),
                    Err(_) => Flow::Quit,
                },
                recv(engine_events) -> event => {
                    if let Ok(event) = event { self.engine(event); }
                    Flow::Go
                },
                recv(levels) -> level => {
                    if let Ok(level) = level { self.level(level); }
                    Flow::Go
                },
                recv(facts) -> fact => {
                    if let Ok(fact) = fact { self.step(fact); }
                    Flow::Go
                },
                default(TICK) => Flow::Go,
            };
            if flow == Flow::Quit {
                return;
            }
            self.tick();
            self.warn_of_no_sbr();
        }
    }

    fn engine(&mut self, event: EngineEvent) {
        if matches!(event, EngineEvent::DeviceLost { .. }) {
            self.openings.lost(&self.parts.engine.status());
        }
        self.refusal
            .note(&event, self.outlet.wants(&self.applied.output).1);
        self.step(Input::Engine(event));
    }

    fn command(&mut self, command: Command) -> Flow {
        match command {
            Command::Start(song, chooser, how) => {
                self.set_chooser(chooser);
                self.go();
                self.step(Input::Start { song, how });
            }
            Command::List {
                songs,
                at,
                then,
                how,
                pause,
            } => {
                self.set_chooser(then);
                self.go();
                self.step(Input::List {
                    songs,
                    at,
                    how,
                    pause,
                });
            }
            Command::PutOn {
                songs,
                at,
                then,
                guests,
            } => {
                self.set_chooser(then);
                self.go();
                self.step(Input::PutOn { songs, at, guests });
            }
            Command::Again(input, then) => {
                self.set_chooser(then);
                self.go();
                self.step(input);
            }
            Command::Scene(parts, fade_s) => {
                self.go();
                self.step(Input::Scene { parts, fade_s });
            }
            Command::Ambience(mode, fade_s) => {
                self.go();
                self.step(Input::Ambience { mode, fade_s });
            }
            Command::Choose(songs, chooser) => {
                self.set_chooser(chooser);
                self.step(Input::Choose(songs));
            }
            Command::Step(input) => self.wish(input),
            Command::Back => {
                let position_s = self.parts.engine.status().position_s;
                self.step(Input::Back { position_s });
            }
            Command::Transport(wanted) => self.transport(wanted),
            Command::Settings(settings) => self.settings(*settings),
            Command::Haptics(haptics) => self.haptics(haptics),
            Command::Keep(file) => self.restore(file),
            Command::Look => self.look_at_server(),
            Command::Quit => {
                self.close();
                return Flow::Quit;
            }
        }
        Flow::Go
    }

    /// A wish that goes to the core as it is; a skip onto the beat counts from where the
    /// song is now.
    fn wish(&mut self, input: Input) {
        if matches!(input, Input::Skip) {
            let engine = self.parts.engine.status();
            self.heard_at(&engine);
        }
        self.step(input);
    }

    fn transport(&mut self, wanted: Transport) {
        match wanted {
            Transport::Pause => self.pause(),
            Transport::Resume => {
                self.step(Input::Resumed);
                self.awake();
            }
            Transport::Seek(seconds) => {
                self.step(Input::Sought(seconds));
                self.parts.engine.seek(seconds);
            }
            Transport::Stop => {
                self.halt();
                self.step(Input::Stop);
            }
            Transport::Reopen => self.output_asked(),
        }
    }

    /// The song cut off here is logged; the queue waits at its second. The server is not told:
    /// the app ends before an answer, and the next run counts the song at its end. So what is
    /// written is how things stand before the cut, the song not counted.
    fn close(&mut self) {
        self.keep();
        // The server may keep it waiting: not with the music on.
        self.parts.engine.pause();
        self.reports.close();
        self.close_sync();
        for effect in self.core.step(Input::Stop, Instant::now()) {
            if matches!(effect, Effect::Listen(..)) {
                self.effect(effect);
            }
        }
    }

    fn pause(&mut self) {
        self.step(Input::Paused);
        self.parts.engine.pause();
        self.halt();
        self.keep();
    }

    /// Music again: the volume the sleep timer took comes back before the sound does.
    fn awake(&mut self) {
        self.go();
        self.hush = 1.0;
        self.parts.engine.set_volume(self.applied.output.volume);
        self.parts.engine.resume();
    }

    fn restore(&mut self, file: PathBuf) {
        let (left, keeper) = Keeper::open(file.clone(), self.core.queue());
        self.keeper = Some(keeper);
        self.step(Input::LayAside(left.begun));
        if let Some(kept) = left.queue {
            self.bring_back(kept);
        }
        self.open_sync(&file);
    }

    fn bring_back(&mut self, kept: crate::core::Kept) {
        // After the queue come alike songs, as after any list.
        if self.parts.library.has_audiomuse() {
            let radio: Box<dyn Chooser> = Box::new(Radio);
            self.set_chooser(radio);
        }
        self.step(Input::Restore(kept));
    }

    fn keep(&mut self) {
        if let Some(keeper) = &mut self.keeper {
            keeper.write(self.core.queue(), &self.core.kept());
            keeper.write_begun(self.core.begun());
        }
    }

    /// One input through the core, its effects carried out.
    fn step(&mut self, input: Input) {
        for effect in self.core.step(input, Instant::now()) {
            self.effect(effect);
        }
    }

    fn effect(&mut self, effect: Effect) {
        match effect {
            sound @ (Effect::Scene(_) | Effect::Seek(_) | Effect::Tempo(_)) => {
                self.engine_effect(sound)
            }
            Effect::Fetch(piece) => self.fetch(piece, Fetch::Once),
            Effect::Refetch(piece) => self.fetch(piece, Fetch::Again),
            Effect::Ask {
                ask,
                queued,
                current,
                history,
            } => self.ask(ask, queued, current, history),
            Effect::Company { ask, wish } => self.look_for_company(ask, wish),
            Effect::Beats(wanted) => self.analyse(wanted),
            Effect::Output(outlet) => self.output(outlet),
            station @ (Effect::Tune { .. }
            | Effect::Untune
            | Effect::Replay { .. }
            | Effect::Hangup(_)
            | Effect::Redial { .. }
            | Effect::Search { .. }) => self.station_effect(station),
            Effect::Resume => self.awake(),
            Effect::Pause => self.pause(),
            Effect::Hush(share) => {
                self.hush = share;
                self.parts
                    .engine
                    .set_volume(self.applied.output.volume * share);
            }
            Effect::Emit(event) => {
                let _ = self.wires.events.send(event);
            }
            Effect::Scrobble(song, kind) => self.scrobble(song, kind),
            Effect::Listen(song, seconds) => {
                self.parts.library.heard_later(&song.album_id, seconds);
                let listen = Listen {
                    radio: self.origin.radio(&song.id),
                    ..Listen::of(&song, seconds, history::this_year(), clock_now())
                };
                history::append(self.parts.library.history_file(), listen);
            }
        }
    }

    /// Tells the server; a song that begins is also noted for the history.
    fn scrobble(&mut self, song: Song, kind: Scrobble) {
        if kind == Scrobble::NowPlaying {
            let choice = match self.core.brought() {
                true => Choice::Brought,
                false => Choice::Person,
            };
            self.origin.started(&song.id, choice);
        }
        let library = self.parts.library.clone();
        self.pool.run(move || {
            if let Err(why) = library.scrobble(&song.id, kind) {
                log::warn!("scrobble: {why}");
            }
        });
    }

    /// What the engine takes as it is.
    fn engine_effect(&mut self, effect: Effect) {
        match effect {
            Effect::Scene(scene) => self.parts.engine.set(scene),
            Effect::Seek(seconds) => self.parts.engine.seek(seconds),
            Effect::Tempo(tempo) => self.parts.engine.set_tempo(tempo.ratio()),
            _ => {}
        }
    }

    /// Downloads a song, or renders a sound, in the pool; `Again` drops the file first, so
    /// nothing picks up the old one in between.
    fn fetch(&self, piece: Piece, how: Fetch) {
        let song = match piece {
            Piece::Song(song) => song,
            Piece::Ambience { ref mode, .. } => {
                let mode = mode.clone();
                return self.render(piece, mode, how);
            }
            // Received, not fetched.
            Piece::Live { .. } => return,
        };
        let (library, facts) = (self.parts.library.clone(), self.facts.0.clone());
        self.pool.run(move || {
            if how == Fetch::Again {
                library.forget(&song.id);
            }
            // The song starts as soon as the download has begun; this thread goes on
            // downloading to the end.
            let began = Cell::new(false);
            let (early, song_early) = (facts.clone(), song.clone());
            let ready = |path, growing| {
                began.set(true);
                let _ = early.send(Input::Local {
                    piece: Piece::Song(song_early),
                    path,
                    growing,
                });
            };
            let Err(why) = library.fetch_early(&song, ready) else {
                return;
            };
            // Begun: the engine reports the failed source, and the core decides from that.
            if began.get() {
                return;
            }
            let _ = facts.send(Input::FetchFailed {
                piece: Piece::Song(song),
                why: why.to_string(),
            });
        });
    }

    /// A mode's ambience comes from no server: rendered in the pool, found the next time.
    fn render(&self, piece: Piece, mode: String, how: Fetch) {
        let (cache, facts) = (self.parts.cache.clone(), self.facts.0.clone());
        let kept = match how {
            Fetch::Once => Kept::Use,
            Fetch::Again => Kept::Renew,
        };
        self.pool.run(move || {
            let fact = match ambience::file(&cache, &mode, kept) {
                Ok(path) => Input::Local {
                    piece,
                    path,
                    growing: None,
                },
                Err(why) => Input::FetchFailed { piece, why },
            };
            let _ = facts.send(fact);
        });
    }

    fn ask(&self, ask: u64, queued: Option<Song>, current: Option<Song>, history: Vec<Song>) {
        let job = NextJob {
            ask,
            queued,
            library: self.parts.library.clone(),
            mixer: self.mixer.clone(),
            chooser: self.chooser.clone(),
            history,
            current,
            mix: self.applied.mix.clone(),
            facts: self.facts.0.clone(),
            latest: self.latest.clone(),
            plans: self.plans.clone(),
        };
        self.latest.store(ask, Ordering::Release);
        self.pool.run(move || job.run());
    }

    /// The bars a skip on the beat needs.
    fn analyse(&self, wanted: Wanted) {
        let job = BarsJob {
            library: self.parts.library.clone(),
            mixer: self.mixer.clone(),
            facts: self.facts.0.clone(),
            latest: self.latest_grid.clone(),
        };
        job.queue(&self.bars, wanted);
    }

    /// The DJ's songs for `wish`; none if the servers give none.
    fn look_for_company(&self, ask: u64, wish: Wish) {
        let (library, facts) = (self.parts.library.clone(), self.facts.0.clone());
        let latest = self.wished.clone();
        latest.store(ask, Ordering::Release);
        self.guests.run(move || {
            let wanted = || latest.load(Ordering::Acquire) == ask;
            let day = crate::today();
            let until = Instant::now() + COMPANY_LIMIT;
            let songs = library.company(&wish, day, until, &wanted);
            let songs = songs.unwrap_or_else(|why| {
                log::warn!("dj: {why}");
                Vec::new()
            });
            let _ = facts.send(Input::Company { ask, songs, day });
        });
    }

    /// The library's song of a station's title, if it has that very one.
    fn search(&self, radio: String, title: String) {
        let (library, facts) = (self.parts.library.clone(), self.facts.0.clone());
        self.pool.run(move || {
            let search = |query: &str| {
                let hits = library.search(query, TITLE_HITS);
                hits.map(|hits| hits.songs)
            };
            let song = find_song(&title, search).unwrap_or_else(|why| {
                log::warn!("station title search: {why}");
                None
            });
            let _ = facts.send(Input::Found { radio, title, song });
        });
    }

    /// Without a new one the old one stays.
    fn set_chooser(&mut self, chooser: impl Into<Option<Box<dyn Chooser>>>) {
        let Some(chooser) = chooser.into() else {
            return;
        };
        self.station = chooser.station();
        self.origin.choose(chooser.radio());
        if let Ok(mut current) = self.chooser.lock() {
            *current = chooser;
        }
    }

    /// Applies what differs from the settings held; the new ones are kept whole.
    fn settings(&mut self, new: Settings) {
        let old = std::mem::replace(&mut self.applied, new.clone());
        if new.output.volume != old.output.volume {
            self.parts.engine.set_volume(new.output.volume * self.hush);
        }
        match reopen::change(&old.output, &new.output, self.outlet, self.refusal.card()) {
            Change::Wish => {
                self.refusal.forget();
                self.output_asked();
            }
            // Not a wish for the card: one given up stays given up.
            Change::Reopen => self.output(self.core.outlet()),
            Change::None => {}
        }
        if new.dsp != old.dsp {
            self.parts.engine.set_dsp(&new.dsp);
        }
        if new.transcode != old.transcode {
            self.parts.library.set_delivery(new.transcode.delivery());
        }
        if new.haptik.prefs != old.haptik.prefs {
            self.haptik_prefs(new.haptik.prefs.clone());
        }
        let tuned = tuning(&new);
        self.step(Input::Settings(tuned));
    }

    /// The person wants the chosen output, whatever became of it.
    fn output_asked(&mut self) {
        self.step(Input::OutputAsked);
        self.output(Outlet::Chosen);
    }

    /// Plays on through the output of the settings, or the default one.
    fn output(&mut self, outlet: Outlet) {
        self.outlet = outlet;
        let output = &self.applied.output;
        let (named, sharing) = outlet.wants(output);
        let device = crate::output_device(named);
        self.parts
            .engine
            .set_output(device, sharing, output.rates.engine(), output.layout);
    }

    /// The running haptics follow the new prefs; none running: they are used on connect.
    fn haptik_prefs(&self, prefs: klang_haptik::Prefs) {
        let Ok(slot) = self.parts.haptik.lock() else {
            return;
        };
        if let Some(haptik) = slot.as_ref() {
            haptik.set_prefs(prefs);
        }
    }

    fn warn_of_no_sbr(&self) {
        if klang_engine::take_missed_sbr() {
            let _ = self.wires.events.send(Event::Trouble(NO_SBR.into()));
        }
    }

    /// How long the song playing turned out to be, and where it is.
    fn heard_at(&mut self, engine: &klang_engine::Status) {
        let Some(id) = engine.playing.clone() else {
            return;
        };
        if let Some(length_s) = engine.length_s {
            let id = id.clone();
            self.step(Input::Measured { id, length_s });
        }
        self.step(Input::Position {
            id,
            seconds: engine.position_s,
        });
    }

    /// The engine's position to the core, then the status for the mode.
    fn tick(&mut self) {
        self.step(Input::Tick);
        let engine = self.parts.engine.status();
        if self.openings.new_in(&engine) {
            self.step(Input::OutputOpened);
        }
        self.heard_at(&engine);
        let due = |keeper: &Keeper| keeper.due(&self.core.queue(), self.core.kept_s());
        if self.keeper.as_ref().is_some_and(due) {
            self.keep();
        }
        if let Some(keeper) = &mut self.keeper {
            keeper.write_begun(self.core.begun());
        }
        self.sync_tick(match engine.paused {
            true => Sound::Off,
            false => Sound::On,
        });

        let (output, not_alone, eq_device) = self.output_now(engine.output.clone());

        // A song not begun yet has no position in the engine.
        let (position_s, length_s) = self
            .core
            .unheard(engine.playing.as_deref())
            .unwrap_or((engine.position_s, engine.length_s));

        let on_air = self.on_air(engine.playing.as_deref(), engine.waiting);
        let song = self.core.named(engine.playing.as_deref());
        let path = self.sound_path(&engine, output.as_ref(), song.as_ref(), on_air.is_some());

        // A mode's scene and an internet radio play other music; back from them the
        // station goes on.
        let other = self.core.in_scene() || on_air.is_some();
        let station = self.station.filter(|_| !other);
        let Ok(mut status) = self.wires.status.lock() else {
            return;
        };
        *status = Status {
            song,
            scene: self.core.in_scene(),
            ambience: self.core.ambient().map(str::to_string),
            rests: self.core.rests(),
            station,
            on_air,
            air_waits: self.core.air_waits(),
            next: self.core.next(),
            coming: self.core.upcoming(),
            mixed: self.core.mixed(),
            queue: self.core.queue(),
            takes_guests: self.core.takes_guests(),
            begun: self.core.begun(),
            undo: self.core.undoable(Instant::now()),
            position_s,
            length_s,
            paused: engine.paused,
            sleep: self.core.rest(Instant::now()),
            tempo: self.core.tempo(),
            mixing: engine.mixing,
            skip_waits: self.core.skip_waits(),
            layout: engine.layout,
            binaural: engine.binaural,
            output,
            path,
            not_alone,
            eq_device,
            haptik: self.haptik().map(|haptik| haptik.status()),
            voices: self.core.voices(engine.voices),
        };
        self.reports.note(&status, engine.playing.is_some());
    }

    fn level(&self, level: Levels) {
        let follow = self.haptics == Haptics::Follow;
        if let Some(haptik) = self.haptik().filter(|_| follow) {
            haptik.feed(&[level]);
        }
        // A mode that does not read levels just misses them.
        let _ = self.wires.levels.try_send(level);
    }

    fn haptics(&mut self, haptics: Haptics) {
        self.haptics = haptics;
        match haptics {
            Haptics::Follow => self.go(),
            Haptics::Rest => self.halt(),
        }
    }

    /// Music again after a pause or stop: the haptics follow it again.
    fn go(&self) {
        if let Some(haptik) = self.haptik() {
            haptik.go();
        }
    }

    fn halt(&self) {
        if let Some(haptik) = self.haptik() {
            haptik.halt();
        }
    }

    fn haptik(&self) -> Option<Arc<klang_haptik::Haptik>> {
        self.parts
            .haptik
            .lock()
            .ok()
            .and_then(|haptik| haptik.clone())
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Fetch {
    Once,
    /// Its file would not play: dropped and fetched anew.
    Again,
}

fn tuning(settings: &Settings) -> Tuning {
    Tuning {
        loudness: settings.loudness,
        crossfade_s: settings.mix.crossfade_s,
        ambience: settings.ambience,
        dj: settings.dj,
        dj_mode: settings.dj_mode,
        tempo_button: settings.tempo_button,
        skip: (settings.mix.mode == MixMode::Smart).then_some(settings.mix.style),
    }
}

#[cfg(all(test, feature = "demo"))]
mod tests;
