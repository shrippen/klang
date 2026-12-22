//! The service's end of the wire: the core on a thread of its own, requests in, updates out.
//! It knows the core and the wire, nothing of Qt. It moves to `klangd` (docs/SERVICE.md).
//!
//! ```text
//!   stream ─▶ reader ─▶ requests ─▶ loop: carry out, core.poll() ─▶ outbox ─▶ writer ─▶ stream
//! ```
//!
//! The loop never waits for the window: only the writer does.

use std::io;
use std::net::Shutdown;
use std::os::unix::net::UnixStream;
use std::sync::mpsc::{Receiver, RecvTimeoutError, channel};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread::JoinHandle;
use std::time::Duration;

use klang_player::{Edit, Mark};
use klang_wire as wire;
use klang_wire::{
    Change, Command, Found, Json, Lines, Live, Load, Page, Play, Property, Query, Reply, Shelves,
    ToService, ToWindow, Transport, Write,
};
use serde_json::json;

use crate::core::{Browse, Bus, Core, Update};
use crate::outbox::Outbox;

#[cfg(test)]
mod tests;

/// How long the loop waits for a request before it looks at the player again.
const WAIT: Duration = Duration::from_millis(20);

/// Serves the window at the other end of `stream` with the core that `open` makes, on a new
/// thread. The thread ends with the stream; the core is dropped before it does.
pub(crate) fn serve(
    stream: UnixStream,
    open: impl FnOnce() -> Core + Send + 'static,
) -> io::Result<JoinHandle<()>> {
    let requests = read(stream.try_clone()?)?;
    let outgoing = Writer::start(stream.try_clone()?)?;
    std::thread::Builder::new()
        .name("service".into())
        .spawn(move || {
            // Also when the core panics: the window must see the end of the stream.
            let _hangup = Hangup(stream);
            run(open(), &requests, &outgoing);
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

fn run(mut core: Core, requests: &Receiver<ToService>, outgoing: &Writer) {
    let mut beats = 0;
    loop {
        match requests.recv_timeout(WAIT) {
            Ok(ToService::Do(command)) => {
                for update in carry(&mut core, command) {
                    outgoing.push(ToWindow::Update(update));
                }
            }
            Ok(ToService::Ask { id, query }) => {
                let reply = answer(&mut core, query);
                outgoing.push(ToWindow::Reply { id, reply });
            }
            Err(RecvTimeoutError::Timeout) => {}
            // All that was sent is carried out: the window is gone.
            Err(RecvTimeoutError::Disconnected) => return,
        }
        for update in core.poll() {
            for told in translate(&core, update, &mut beats) {
                outgoing.push(ToWindow::Update(told));
            }
        }
    }
}

/// The requests as they arrive; disconnected at the end of the stream or a broken line.
fn read(stream: UnixStream) -> io::Result<Receiver<ToService>> {
    let (requests, arrived) = channel();
    std::thread::Builder::new()
        .name("service-read".into())
        .spawn(move || {
            let mut lines = Lines::new(stream);
            loop {
                let request = match lines.read() {
                    Ok(Some(request)) => request,
                    Ok(None) => return,
                    Err(why) => return log::warn!("the window's stream: {why}"),
                };
                if requests.send(request).is_err() {
                    return;
                }
            }
        })?;
    Ok(arrived)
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
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, Held> {
        self.held.lock().unwrap_or_else(PoisonError::into_inner)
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
        self.0.lock().outbox.push(message);
        self.0.more.notify_one();
    }
}

impl Drop for Writer {
    fn drop(&mut self) {
        self.0.lock().closed = true;
        self.0.more.notify_one();
    }
}

fn set(property: Property, json: String) -> wire::Update {
    wire::Update::Set {
        property,
        value: Json::new(json),
    }
}

/// Carries out a command; what it changes at once. The rest comes from `core.poll`.
fn carry(core: &mut Core, command: Command) -> Vec<wire::Update> {
    match command {
        Command::Start => core.connect(),
        Command::ConnectHaptik => return vec![haptik(core.connect_haptik())],
        Command::SetSetting { key, value } => {
            let result = core.set_setting(&key, &value);
            return vec![
                live(Live::Settings, core.settings_json()),
                wire::Update::Trouble(result.err().unwrap_or_default()),
            ];
        }
        Command::SetWindow(window) => core.set_window(window),
        Command::Cover { id, size } => {
            let url = core.cover(&id, size);
            // Loaded before: no report will come from the core.
            if !url.is_empty() {
                let size = size.unsigned_abs();
                return vec![wire::Update::Cover { id, size, url }];
            }
        }
        Command::Mark { what, id, mark } => core.mark(what.word(), &id, marked(mark)),
        // Told at once: an older list may still wait in the window.
        Command::NoteLater { id } => {
            core.note_later(&id);
            return vec![later_ids(core)];
        }
        Command::UnnoteLater { id } => {
            core.unnote_later(&id);
            return vec![later_ids(core)];
        }
        Command::Play(wanted) => play(core, wanted),
        Command::Transport(button) => transport(core, button),
        Command::Queue(change) => queue(core, change),
    }
    Vec::new()
}

fn play(core: &mut Core, wanted: Play) {
    match wanted {
        Play::List { ids, fade, after } => core.play_list(&ids, fade, after),
        Play::From { ids, at, after } => core.play_from(&ids, at, after),
        Play::Follow { ids } => core.queue_list(&ids),
        Play::FadeTo { id, fade } => core.fade_to(&id, fade),
        Play::Scene { parts, fade } => core.scene(&parts, fade as f32),
        Play::ToQueue { fade } => core.with_player(|player| player.to_queue(fade as f32)),
        Play::Sleep { kind, minutes } => core.sleep(kind.word(), minutes),
    }
}

fn transport(core: &mut Core, button: Transport) {
    match button {
        Transport::Pause => core.with_player(|player| player.pause()),
        Transport::Resume => core.with_player(|player| player.resume()),
        Transport::Stop => core.with_player(|player| player.stop()),
        Transport::Seek { seconds } => core.with_player(|player| player.seek(seconds)),
        Transport::TakeUp { id } => core.take_up(id),
        Transport::Undo => core.undo(),
        Transport::Forget { id } => core.with_player(|player| player.forget(id)),
        Transport::Jump { key } => core.with_player(|player| player.jump(key)),
        Transport::Skip => core.with_player(|player| player.skip()),
        Transport::Back => core.with_player(|player| player.back()),
    }
}

fn queue(core: &mut Core, change: Change) {
    match change {
        Change::Shuffle => core.shuffle(),
        Change::Repeat(mode) => core.repeat(mode.word()),
        Change::Add { ids, spot } => core.queue_add(&ids, spot.word()),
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
        Load::Catalog { count } => core.load_catalog(count),
        Load::Sounds { ids } => core.load_sounds(&ids),
        Load::History => core.load_history(),
        Load::Describe { text, count } => core.describe(&text, count),
        Load::Find { text, count } => core.load_found(&text, count),
        Load::Genres => core.load_genres(),
        Load::Artist { id } => core.load_artist(&id),
        Load::Playlists => core.load_playlists(),
        Load::Playlist { id } => core.load_playlist(&id),
        Load::Lyrics { id } => core.load_lyrics(&id),
        Load::Wave { id } => core.load_wave(&id),
        Load::Radio { what, id } => core.radio(what.word(), &id),
        Load::Albums(wanted) => albums(core, wanted),
        Load::Write(wanted) => write(core, wanted),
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

fn write(core: &mut Core, wanted: Write) -> i32 {
    match wanted {
        Write::Add { id, ids } => core.add_to_playlist(&id, ids),
        Write::New { name, ids } => core.new_playlist(&name, ids),
        Write::Rename { id, name } => core.rename_playlist(&id, &name),
        Write::Delete { id } => core.delete_playlist(&id),
        Write::Remove { id, index, song } => core.remove_from_playlist(&id, index, &song),
        Write::Move { id, from, to, song } => core.move_in_playlist(&id, from, to, &song),
    }
}

/// The core's update as messages. `beats`: the running total.
fn translate(core: &Core, update: Update, beats: &mut i32) -> Vec<wire::Update> {
    let told = match update {
        Update::Status(json) => live(Live::Status, json),
        Update::Queue(json) => live(Live::Queue, json),
        Update::Begun(json) => live(Live::Begun, json),
        Update::Levels {
            level,
            low,
            mid,
            high,
            beats: heard,
            spectrum,
        } => {
            *beats = beats.wrapping_add(heard);
            wire::Update::Levels(wire::Levels {
                level,
                low,
                mid,
                high,
                beats: *beats,
                spectrum: Json::new(spectrum),
            })
        }
        Update::Catalog(json) => found(Found::Catalog, json),
        Update::Shelf(json) => found(Found::Shelf, json),
        Update::History(json) => found(Found::History, json),
        Update::Described(json) => found(Found::Described, json),
        Update::Browse(brought) => return browsed(core, brought),
        Update::Trouble(why) => wire::Update::Trouble(why),
        Update::Loaded(report) => wire::Update::Loaded {
            id: report.ticket.id,
            kind: report.ticket.kind,
            outcome: report.outcome,
        },
        Update::Cover { id, size, url } => wire::Update::Cover { id, size, url },
        Update::Connection(json) => live(Live::Connection, json),
        // And when the player opens.
        Update::Ready { ready, muse } => {
            return vec![wire::Update::Ready { ready, muse }, later_ids(core)];
        }
        Update::Bus(asked) => bus(asked),
    };
    vec![told]
}

fn bus(asked: Bus) -> wire::Update {
    match asked {
        Bus::Settings(json) => live(Live::Settings, json),
        Bus::Raise => wire::Update::Raise,
        Bus::Quit => wire::Update::Quit,
    }
}

fn live(property: Live, json: String) -> wire::Update {
    set(Property::Player(property), json)
}

fn found(property: Found, json: String) -> wire::Update {
    set(Property::Library(property), json)
}

fn page(property: Page, json: String) -> wire::Update {
    set(Property::Page(property), json)
}

fn later_ids(core: &Core) -> wire::Update {
    page(Page::LaterIds, core.later_ids())
}

fn browsed(core: &Core, brought: Browse) -> Vec<wire::Update> {
    let told = match brought {
        Browse::Found(json) => found(Found::Found, json),
        Browse::Albums(json) => found(Found::Albums, json),
        Browse::Genres(json) => found(Found::Genres, json),
        Browse::Artist(json) => found(Found::Artist, json),
        Browse::Playlists(json) => page(Page::Playlists, json),
        Browse::Playlist(json) => page(Page::Playlist, json),
        Browse::Picks(json) => page(Page::Picks, json),
        Browse::Lately(json) => page(Page::Lately, json),
        // The ids put aside are read anew with their albums.
        Browse::Later(json) => return vec![page(Page::Later, json), later_ids(core)],
        Browse::Unheard(json) => page(Page::Unheard, json),
        Browse::Lyrics(json) => page(Page::Lyrics, json),
        Browse::Wave(json) => page(Page::Wave, json),
        Browse::Marks(json) => live(Live::Marks, json),
    };
    vec![told]
}
