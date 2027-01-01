//! The service's end of the wire: the core on a thread of its own, requests in, updates out.
//! It knows the core and the wire, nothing of Qt. `klangd` puts a socket in front of it
//! (`listen.rs`, `host.rs`).
//!
//! ```text
//!   attach(stream) ─▶ windows, one after another
//!                          │
//!   stream ─▶ reader ─▶ requests ─▶ loop: carry out, core.poll() ─▶ outbox ─▶ writer ─▶ stream
//! ```
//!
//! The service outlives its windows: without one it only polls the core. The loop never waits
//! for a window: only that window's writer does.

use std::io;
use std::net::Shutdown;
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, OnceLock, PoisonError};
use std::thread::JoinHandle;
use std::time::Duration;

use klang_player::{Edit, Mark, Tempo};
use klang_wire as wire;
use klang_wire::{
    BySound, Change, Command, Endless, Json, Lines, Lists, Live, Load, Local, Outbox, PROTOCOL,
    Past, Play, Query, Reply, Shelves, Show, ToService, ToWindow, Transport, WorkedOut, Write,
};
use serde_json::json;

use crate::core::{Core, live};
use crate::ledger::{Audience, Ledger};
use crate::note;

#[cfg(test)]
mod tests;

/// How long the loop waits for a request, or for a window, before it looks at the player again.
const WAIT: Duration = Duration::from_millis(20);
/// The host's own wish: nobody clicked, so there is no activation token.
const RAISE: wire::Update = wire::Update::Raise {
    token: None,
    show: Show::Window,
};

/// Windows are handed to the service here. It ends once this is closed (or dropped) and no
/// window is left.
pub struct Service {
    windows: Sender<Attached>,
    thread: JoinHandle<()>,
    /// Where to leave the note for the next klangd; none: this one is not replaced.
    farewell: Arc<OnceLock<PathBuf>>,
}

/// One window's stream, ready to be served. Dropped in this order.
struct Attached {
    outgoing: Writer,
    requests: Receiver<ToService>,
    /// Also when the core panics: the window must see the end of the stream.
    _hangup: Hangup,
}

impl Service {
    /// Serves the window at the other end of `stream`, after those attached before it.
    pub fn attach(&self, stream: UnixStream) -> io::Result<()> {
        self.seat(stream, |_| {}).map(drop)
    }

    /// As `attach`; `tell` hears at once what concerns the window's place, also while the
    /// core is busy.
    pub(crate) fn seat(
        &self,
        stream: UnixStream,
        tell: impl Fn(Seated) + Send + 'static,
    ) -> io::Result<Seat> {
        // First: also an error below shuts the stream.
        let hangup = Hangup(stream);
        let ours = hangup.0.try_clone()?;
        let outgoing = Writer::start(hangup.0.try_clone()?)?;
        let outbox = outgoing.0.clone();
        let window = Attached {
            requests: read(hangup.0.try_clone()?, tell)?,
            outgoing,
            _hangup: hangup,
        };
        // Fails only if the service is gone: the drop ends the window's stream.
        let _ = self.windows.send(window);
        Ok(Seat {
            stream: ours,
            outbox,
        })
    }

    /// At its end the core leaves a note at `path`, if a song is heard. Before `close`.
    pub(crate) fn leave_note(&self, path: PathBuf) {
        // Fails only if asked twice.
        let _ = self.farewell.set(path);
    }

    /// No more windows: the thread ends with the last one, the core is dropped before it.
    pub fn close(self) -> JoinHandle<()> {
        self.thread
    }
}

/// What a window that has a seat does with it.
pub(crate) enum Seated {
    /// It is open and has come to the front, as asked.
    Raised,
    /// It asked klang to quit. Heard before its `Left`.
    Quit,
    /// Its stream has ended.
    Left,
    /// It speaks a newer protocol: the service is to end for the one beside it.
    MakeWay,
}

/// What the service's thread tells whoever hosts it.
#[derive(Debug, PartialEq)]
pub(crate) enum Notice {
    /// Only on a change.
    Sound(Sounding),
    /// A window is asked for, by the session bus or the symbol; with the activation token,
    /// if one came. Also while one is served: that one may be closing.
    Raise(Option<String>, Show),
    /// "Quit" was asked for.
    Quit,
    /// The thread ends, also by a panic.
    Gone,
}

/// Whether a song is heard: there is one and it is not paused.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Sounding {
    On,
    Off,
}

/// The thread's way to its host; dropped with the thread, which says that it is gone.
struct Teller {
    tell: Box<dyn Fn(Notice) + Send>,
    sounding: Sounding,
}

impl Teller {
    fn tell(&self, notice: Notice) {
        (self.tell)(notice);
    }

    fn sound(&mut self, core: &Core) {
        let sounding = match core.sounding() {
            true => Sounding::On,
            false => Sounding::Off,
        };
        if sounding != self.sounding {
            self.sounding = sounding;
            self.tell(Notice::Sound(sounding));
        }
    }
}

impl Drop for Teller {
    fn drop(&mut self) {
        self.tell(Notice::Gone);
    }
}

/// What may be done to an attached window from outside the service's loop.
pub(crate) struct Seat {
    stream: UnixStream,
    outbox: Arc<Shared>,
}

impl Seat {
    /// Asks the window to come to the front: an event, the ledger never hears of it.
    pub(crate) fn raise(&self) {
        self.outbox.raise();
    }

    /// Ends the window's stream: the service lets the window go.
    pub(crate) fn hang_up(&self) {
        // Fails only if it is shut already.
        let _ = self.stream.shutdown(Shutdown::Both);
    }
}

/// Starts the service with the core that `open` makes, on a new thread; `tell` hears from it.
pub(crate) fn serve(
    open: impl FnOnce() -> Core + Send + 'static,
    tell: impl Fn(Notice) + Send + 'static,
) -> io::Result<Service> {
    let (windows, arriving) = channel();
    let mut teller = Teller {
        tell: Box::new(tell),
        sounding: Sounding::Off,
    };
    let farewell = Arc::new(OnceLock::<PathBuf>::new());
    let wanted = farewell.clone();
    let thread = std::thread::Builder::new()
        .name("service".into())
        .spawn(move || {
            let core = run(open(), &arriving, &mut teller);
            if let Some((path, note)) = wanted.get().zip(core.note()) {
                note::leave(path, &note);
            }
        })?;
    Ok(Service {
        windows,
        thread,
        farewell,
    })
}

/// Shuts the stream when dropped.
struct Hangup(UnixStream);

impl Drop for Hangup {
    fn drop(&mut self) {
        // Fails only if it is shut already.
        let _ = self.0.shutdown(Shutdown::Both);
    }
}

/// The core once no window is left and none can come.
fn run(mut core: Core, windows: &Receiver<Attached>, teller: &mut Teller) -> Core {
    let mut ledger = Ledger::default();
    loop {
        match windows.recv_timeout(WAIT) {
            Ok(window) => attend(&mut core, &mut ledger, &window, teller),
            Err(RecvTimeoutError::Timeout) => {
                unwatched(&mut core, &mut ledger, teller);
            }
            // Closed, and every window is served.
            Err(RecvTimeoutError::Disconnected) => return core,
        }
    }
}

/// Without a window nothing piles up: what happens goes to the ledger only, what asks for
/// one or for the end to the host. A "Quit" heard, for a window just coming.
fn unwatched(core: &mut Core, ledger: &mut Ledger, teller: &mut Teller) -> Option<wire::Update> {
    let mut quit = None;
    for update in core.poll() {
        match update {
            wire::Update::Raise { token, show } => teller.tell(Notice::Raise(token, show)),
            wire::Update::Quit => {
                teller.tell(Notice::Quit);
                quit = Some(wire::Update::Quit);
            }
            _ => ledger.note(&update, Audience::Nobody),
        }
    }
    teller.sound(core);
    quit
}

fn tell(ledger: &mut Ledger, window: &Attached, teller: &Teller, update: wire::Update) {
    // Before the window hears it: the host must know why it then leaves, and that it was
    // asked for before it can say it has come.
    match &update {
        wire::Update::Quit => teller.tell(Notice::Quit),
        wire::Update::Raise { token, show } => {
            teller.tell(Notice::Raise(token.clone(), *show));
        }
        _ => {}
    }
    ledger.note(&update, Audience::Window);
    window.outgoing.push(ToWindow::Update(update));
}

/// Serves one window until its stream ends: first how things are, then what it asks.
fn attend(core: &mut Core, ledger: &mut Ledger, window: &Attached, teller: &mut Teller) {
    window.outgoing.welcome();
    let quit = unwatched(core, ledger, teller);
    core.window_came();
    for update in ledger.replay().into_iter().chain(quit) {
        window.outgoing.push(ToWindow::Update(update));
    }

    loop {
        match window.requests.recv_timeout(WAIT) {
            Ok(ToService::Do(command)) => {
                for update in carry(core, command) {
                    tell(ledger, window, teller, update);
                }
            }
            Ok(ToService::Ask { id, query }) => {
                let reply = answer(core, query);
                window.outgoing.push(ToWindow::Reply { id, reply });
            }
            // Heard already, by whoever seated the window.
            Ok(ToService::Raised | ToService::MakeWay) | Err(RecvTimeoutError::Timeout) => {}
            // All that was sent is carried out: the window is gone.
            Err(RecvTimeoutError::Disconnected) => break,
        }
        for update in core.poll() {
            tell(ledger, window, teller, update);
        }
        teller.sound(core);
    }
    core.window_left();
}

/// The requests as they arrive; disconnected at the end of the stream or a broken line.
fn read(
    stream: UnixStream,
    tell: impl Fn(Seated) + Send + 'static,
) -> io::Result<Receiver<ToService>> {
    let (requests, arrived) = channel();
    std::thread::Builder::new()
        .name("service-read".into())
        .spawn(move || {
            forward(stream, requests, &tell);
            tell(Seated::Left);
        })?;
    Ok(arrived)
}

fn forward(stream: UnixStream, requests: Sender<ToService>, tell: &impl Fn(Seated)) {
    let mut lines = Lines::new(stream);
    loop {
        let request = match lines.read() {
            Ok(Some(request)) => request,
            Ok(None) => return,
            Err(why) => return log::warn!("the window's stream: {why}"),
        };
        // Told from here: at once, and before the end of the stream.
        match request {
            ToService::Raised => tell(Seated::Raised),
            ToService::MakeWay => tell(Seated::MakeWay),
            ToService::Do(Command::Quit) => tell(Seated::Quit),
            _ => {}
        }
        if requests.send(request).is_err() {
            return;
        }
    }
}

/// The outbox and the thread that writes it out; only that thread waits for the window.
struct Writer(Arc<Shared>);

#[derive(Default)]
struct Shared {
    held: Mutex<Held>,
    more: Condvar,
}

#[derive(Default)]
struct Held {
    outbox: Outbox,
    closed: bool,
    welcomed: bool,
    /// Asked to come to the front before the welcome, which has to be first.
    raise_due: bool,
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, Held> {
        self.held.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn push(&self, message: ToWindow) {
        self.lock().outbox.push(message);
        self.more.notify_one();
    }

    fn welcome(&self) {
        let mut held = self.lock();
        held.welcomed = true;
        held.outbox.push(ToWindow::Welcome { protocol: PROTOCOL });
        if std::mem::take(&mut held.raise_due) {
            held.outbox.push(ToWindow::Update(RAISE));
        }
        drop(held);
        self.more.notify_one();
    }

    fn raise(&self) {
        let mut held = self.lock();
        if !held.welcomed {
            held.raise_due = true;
            return;
        }
        drop(held);
        self.push(ToWindow::Update(RAISE));
    }

    /// The next message, waiting for one; None once the writer is closed.
    fn next(&self) -> Option<ToWindow> {
        let mut held = self.lock();
        loop {
            if held.closed {
                return None;
            }
            if let Some(message) = held.outbox.pop() {
                return Some(message);
            }
            held = self.more.wait(held).unwrap_or_else(PoisonError::into_inner);
        }
    }
}

impl Writer {
    fn start(mut to: UnixStream) -> io::Result<Writer> {
        let shared = Arc::new(Shared::default());
        let from = shared.clone();
        std::thread::Builder::new()
            .name("service-write".into())
            .spawn(move || {
                while let Some(message) = from.next() {
                    if let Err(why) = wire::send(&mut to, &message) {
                        return log::warn!("the window's stream: {why}");
                    }
                }
            })?;
        Ok(Writer(shared))
    }

    fn push(&self, message: ToWindow) {
        self.0.push(message);
    }

    fn welcome(&self) {
        self.0.welcome();
    }
}

impl Drop for Writer {
    fn drop(&mut self) {
        self.0.lock().closed = true;
        self.0.more.notify_one();
    }
}

/// Carries out a command; what it changes at once. The rest comes from `core.poll`.
fn carry(core: &mut Core, command: Command) -> Vec<wire::Update> {
    match command {
        Command::Start => core.start(),
        // As "Quit" on the session bus.
        Command::Quit => return vec![wire::Update::Quit],
        Command::Reconnect => core.reconnect(),
        Command::ConnectHaptik => return vec![haptik(core.connect_haptik())],
        Command::Presets(wish) => core.collection(wish),
        Command::SetSetting { .. } | Command::SetSound { .. } => return set(core, command),
        Command::SetWindow(_)
        | Command::Wave(_)
        | Command::HeadFeed(_)
        | Command::DropHistory { .. } => shown(core, command),
        Command::Cover { id, size } => return cover(core, id, size),
        Command::Mark { what, id, mark } => core.mark(what, &id, marked(mark)),
        Command::NoteLater { .. }
        | Command::UnnoteLater { .. }
        | Command::KeepStation { .. }
        | Command::DropStation { .. }
        | Command::OrderKept { .. } => return noted(core, command),
        // The window asks for the radios anew: they are not told from here.
        Command::OrderRadios { ids } => {
            let failed = core.order_radios(&ids).err();
            return failed.map(wire::Update::Trouble).into_iter().collect();
        }
        Command::Play(wanted) => play(core, wanted),
        Command::Transport(button) => transport(core, button),
        Command::Queue(change) => queue(core, change),
    }
    Vec::new()
}

/// What the window says of what it shows.
fn shown(core: &mut Core, command: Command) {
    match command {
        Command::SetWindow(window) => core.set_window(window),
        Command::Wave(feed) => core.send_wave(feed),
        Command::HeadFeed(feed) => core.send_head(feed),
        Command::DropHistory { id } => core.drop_history(id),
        _ => {}
    }
}

/// A change of settings: told at once as they then are.
fn set(core: &mut Core, command: Command) -> Vec<wire::Update> {
    let said = match command {
        Command::SetSetting { key, value } => core.change(&key, &value),
        Command::SetSound { device, changes } => core.change_sound(device.as_deref(), &changes),
        _ => return Vec::new(),
    };
    let mut updates = vec![live(Live::Settings, core.settings_json())];
    updates.extend(said);
    updates
}

/// What the person put aside or kept. Told at once: an older list may still wait in the window.
/// What could not be written is said, and the list told as the file has it.
fn noted(core: &mut Core, command: Command) -> Vec<wire::Update> {
    let (done, told) = match command {
        Command::NoteLater { id } => (core.note_later(&id), core.told_later_ids()),
        Command::UnnoteLater { id } => (core.unnote_later(&id), core.told_later_ids()),
        Command::KeepStation { id } => (core.keep_station(&id), core.told_kept()),
        Command::DropStation { id } => (core.drop_station(&id), core.told_kept()),
        Command::OrderKept { ids } => (core.order_kept(&ids), core.told_kept()),
        _ => return Vec::new(),
    };
    let mut updates = vec![told];
    updates.extend(done.err().map(wire::Update::Trouble));
    updates
}

/// A picture loaded before is told at once: no report will come from the core.
fn cover(core: &mut Core, id: String, size: i32) -> Vec<wire::Update> {
    let url = core.cover(&id, size);
    if url.is_empty() {
        return Vec::new();
    }
    let size = size.unsigned_abs();
    vec![wire::Update::Cover { id, size, url }]
}

fn play(core: &mut Core, wanted: Play) {
    match wanted {
        Play::List { ids, fade, after } => core.play_list(&ids, fade, after),
        Play::From {
            ids,
            at,
            after,
            guests,
        } => core.play_from(&ids, at, after, guests),
        Play::Follow { ids } => core.queue_list(&ids),
        Play::FadeTo { id, fade } => core.fade_to(&id, fade),
        Play::Scene { parts, fade } => core.scene(&parts, fade as f32),
        Play::ToQueue { fade } => core.with_player(|player| player.to_queue(fade as f32)),
        Play::Ambience { mode, fade } => core.ambience(&mode, fade as f32),
        Play::Sleep { kind, minutes } => core.sleep(kind, minutes),
        Play::LeaveLive => core.leave_live(),
    }
}

fn transport(core: &mut Core, button: Transport) {
    match button {
        Transport::Pause => core.pause(),
        Transport::Resume => core.resume(),
        Transport::Stop => core.stop(),
        Transport::Reopen => core.with_player(|player| player.reopen_output()),
        Transport::CentreHead => core.with_player(|player| player.centre_head()),
        Transport::Head { wish } => core.head(wish),
        Transport::Seek { seconds } => core.with_player(|player| player.seek(seconds)),
        Transport::Tempo { percent } => {
            core.with_player(|player| player.set_tempo(Tempo::of(percent)));
        }
        Transport::TakeUp { id } => core.take_up(id),
        Transport::Undo => core.undo(),
        Transport::Forget { id } => core.with_player(|player| player.forget(id)),
        Transport::Jump { key } => core.jump(key),
        Transport::Skip => core.skip(),
        Transport::Back => core.back(),
    }
}

fn queue(core: &mut Core, change: Change) {
    match change {
        Change::Shuffle => core.shuffle(),
        Change::Repeat(mode) => core.repeat(mode),
        Change::Add { ids, spot } => core.queue_add(&ids, spot),
        Change::Move { key, before } => core.edit(Edit::Move { key, before }),
        Change::Remove { key } => core.edit(Edit::Remove { key }),
        Change::Clear => core.edit(Edit::Clear),
    }
}

fn marked(mark: wire::Mark) -> Mark {
    match mark {
        wire::Mark::Starred => Mark::Starred,
        wire::Mark::Unstarred => Mark::Unstarred,
        wire::Mark::Rated(stars) => Mark::Rated(stars),
    }
}

/// The `haptik` part of `connection` after a connect.
fn haptik(problem: Option<String>) -> wire::Update {
    let said = match problem {
        Some(why) => json!({"state": "failed", "problem": "bad-address", "detail": why}),
        None => json!({"state": "asked"}),
    };
    wire::Update::Haptik(Json::new(said.to_string()))
}

fn answer(core: &mut Core, query: Query) -> Reply {
    match query {
        Query::Load(wanted) => Reply::Id(load(core, wanted)),
        Query::Settings => Reply::Json(Json::new(core.settings_json())),
        Query::LaterIds => Reply::Json(Json::new(core.later_ids())),
        Query::Nearest {
            valence,
            energy,
            skip,
        } => Reply::Text(core.nearest(valence as f32, energy as f32, &skip)),
        Query::NearestMany {
            valence,
            energy,
            bpm,
            count,
            skip,
        } => {
            let (valence, energy, bpm) = (valence as f32, energy as f32, bpm as f32);
            let found = core.nearest_many(valence, energy, bpm, count, &skip);
            Reply::Json(Json::new(found))
        }
        Query::ByTempo { bpm, skip } => Reply::Text(core.by_tempo(bpm as f32, &skip)),
        Query::BridgePath { from, to, steps } => {
            Reply::Json(Json::new(core.bridge_path(&from, &to, steps)))
        }
        Query::FillPlan { seconds, arc } => {
            Reply::Json(Json::new(core.fill_plan(seconds as f32, &arc)))
        }
    }
}

/// Starts a load or a write; the id its report carries.
fn load(core: &mut Core, wanted: Load) -> i32 {
    match wanted {
        Load::Describe { text, count } => core.describe(&text, count),
        Load::Find { text, count } => core.load_found(&text, count),
        Load::Genres => core.load_genres(),
        Load::Artist { id } => core.load_artist(&id),
        Load::Way { from, to, count } => core.load_way(from, to, count),
        Load::Lyrics { id } => core.load_lyrics(&id),
        Load::AlbumNotes { id } => core.load_album_notes(&id),
        Load::Albums(wanted) => albums(core, wanted),
        Load::Write(wanted) => write(core, wanted),
        Load::Local(wanted) => local(core, wanted),
        Load::BySound(wanted) => by_sound(core, wanted),
        Load::Past(wanted) => from_log(core, wanted),
        Load::Lists(wanted) => lists(core, wanted),
        Load::WorkedOut(wanted) => worked_out(core, wanted),
        Load::Endless(wanted) => endless(core, wanted),
    }
}

fn by_sound(core: &mut Core, wanted: BySound) -> i32 {
    match wanted {
        BySound::Catalog { count } => core.load_catalog(count),
        BySound::CatalogWith { count, id } => core.load_catalog_with(count, &id),
        BySound::Sounds { ids } => core.load_sounds(&ids),
    }
}

fn from_log(core: &mut Core, wanted: Past) -> i32 {
    match wanted {
        Past::History { years } => core.load_history(years),
        Past::Heard { from, to, named } => core.load_heard(from, to, named),
        Past::OnDay { spans, named } => core.load_on_day(spans, named),
        Past::Diary { spans } => core.load_diary(spans),
    }
}

fn worked_out(core: &mut Core, wanted: WorkedOut) -> i32 {
    match wanted {
        WorkedOut::Wave { id } => core.load_wave(&id),
        WorkedOut::WaveFine { id } => core.load_fine_wave(&id),
        WorkedOut::Grid { id } => core.load_grid(&id),
    }
}

fn local(core: &mut Core, wanted: Local) -> i32 {
    match wanted {
        Local::Outputs => core.load_outputs(),
        Local::FindHeadphones { text } => core.find_headphones(&text),
    }
}

fn endless(core: &mut Core, wanted: Endless) -> i32 {
    match wanted {
        Endless::Radio { what, id } => core.radio(what, &id),
        Endless::Stations => core.load_stations(),
        Endless::Tune { id } => core.tune(&id),
        Endless::Radios => core.load_radios(),
        Endless::TuneLive { id } => core.tune_live(&id),
        Endless::Places => core.load_places(),
        Endless::Place { id } => core.load_place(&id),
        Endless::TuneStation { id } => core.tune_station(&id),
        Endless::FindPlaces { text } => core.find_places(&text),
        Endless::KeptStations => core.load_kept(),
    }
}

fn albums(core: &mut Core, wanted: Shelves) -> i32 {
    match wanted {
        Shelves::Shelf { order, count } => core.load_shelf(&order, count),
        Shelves::One { id } => core.load_album(&id),
        Shelves::Page {
            order,
            count,
            offset,
        } => core.load_albums(&order, count, offset),
        Shelves::Picks => core.load_picks(),
        Shelves::Unheard { count } => core.load_unheard(count),
        Shelves::Lately { count } => core.load_lately(count),
        Shelves::Later => core.load_later(),
    }
}

fn lists(core: &mut Core, wanted: Lists) -> i32 {
    match wanted {
        Lists::Playlists => core.load_playlists(),
        Lists::Playlist { id } => core.load_playlist(&id),
        Lists::Rules { id } => core.load_rules(id),
        Lists::Smooth { id } => core.smooth_playlist(&id),
        Lists::Suggest { id } => core.load_suggestions(&id),
    }
}

fn write(core: &mut Core, wanted: Write) -> i32 {
    match wanted {
        Write::Add { id, ids } => core.add_to_playlist(&id, ids),
        Write::New { name, ids } => core.new_playlist(&name, ids),
        Write::Rename { id, name } => core.rename_playlist(&id, &name),
        Write::Delete { id } => core.delete_playlist(&id),
        Write::SaveRules { id, name, rules } => core.save_rules(id, &name, rules),
        Write::Remove { id, index, song } => core.remove_from_playlist(&id, index, &song),
        Write::Move { id, from, to, song } => core.move_in_playlist(&id, from, to, &song),
    }
}
