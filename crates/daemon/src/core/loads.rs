//! The bookkeeping of loads: each one gets an id and reports once, how it ended.

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use klang_player::Library;
pub(crate) use klang_wire::{Kind, Outcome};

use super::{Brought, Core, Loaded, Update, tell};

/// A load that waits for the player to open.
pub(super) type Waiting = Box<dyn FnOnce(Library) -> Loaded + Send>;

/// Only the last one asked counts: a page asks anew at every letter typed, and an older
/// answer may come in later. Of the others a mode may have several on their way.
fn last_counts(kind: Kind) -> bool {
    match kind {
        Kind::Find
        | Kind::Albums
        | Kind::Genres
        | Kind::Artist
        | Kind::Playlists
        | Kind::Playlist
        | Kind::Rules
        | Kind::Picks
        | Kind::Lately
        | Kind::Later
        | Kind::Unheard
        | Kind::Heard
        | Kind::OnDay
        | Kind::Diary
        | Kind::Lyrics
        | Kind::AlbumNotes
        | Kind::Wave
        | Kind::Grid
        | Kind::Radio
        | Kind::Stations
        | Kind::Tune
        | Kind::Radios
        | Kind::Outputs
        | Kind::Places
        | Kind::Place
        | Kind::FindPlaces
        | Kind::FindHeadphones
        | Kind::Kept
        | Kind::Smooth
        | Kind::Suggestions
        | Kind::Way => true,
        Kind::Catalog
        | Kind::Shelf
        | Kind::Album
        | Kind::History
        | Kind::Describe
        | Kind::ToPlaylist
        | Kind::WaveFine => false,
    }
}

/// The id of one load and what it fetches.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Ticket {
    pub(crate) id: i32,
    pub(crate) kind: Kind,
}

impl Core {
    pub(crate) fn load_lyrics(&mut self, id: &str) -> i32 {
        let id = id.to_string();
        self.spawn(Kind::Lyrics, move |library| {
            let lyrics = library.lyrics(&id).map_err(|e| e.to_string());
            lyrics.map(|lyrics| Brought::lyrics((id, lyrics)))
        })
    }

    pub(crate) fn load_grid(&mut self, id: &str) -> i32 {
        let id = id.to_string();
        self.spawn(Kind::Grid, move |library| {
            let grid = library.song(&id).and_then(|song| library.grid(&song));
            grid.map(|beats| Brought::grid((id, beats)))
                .map_err(|e| e.to_string())
        })
    }

    /// Several may be on their way: of the song playing and the one that follows.
    pub(crate) fn load_fine_wave(&mut self, id: &str) -> i32 {
        let id = id.to_string();
        self.spawn(Kind::WaveFine, move |library| {
            let wave = library.song(&id).and_then(|song| library.fine_wave(&song));
            wave.map(|fine| Brought::fine_wave((id, fine)))
                .map_err(|e| e.to_string())
        })
    }

    pub(crate) fn load_wave(&mut self, id: &str) -> i32 {
        let id = id.to_string();
        self.spawn(Kind::Wave, move |library| {
            let wave = library.song(&id).and_then(|song| library.waveform(&song));
            wave.map(|points| Brought::wave((id, points)))
                .map_err(|e| e.to_string())
        })
    }
}

/// Ids, the loads that wait for the player, and why none will come.
#[derive(Default)]
pub(super) struct Book {
    last: i32,
    /// Loads asked up to here belong to a window that is gone.
    disowned: i32,
    /// Loads asked up to here were asked before the yes to Radio Browser was taken back.
    withdrawn: i32,
    /// The last station asked from the list of the world's radios.
    listed: Option<i32>,
    /// The last load asked for, per kind.
    newest: HashMap<Kind, i32>,
    /// The load that brings back the station of the run before.
    comeback: Option<i32>,
    /// The last internet radio wished for: it does not wait for a server that failed.
    wish: Option<i32>,
    /// The station and order loads a pause was asked over: they come paused.
    held: [Option<i32>; 2],
    waiting: Vec<(Ticket, Waiting)>,
    /// Stays up while the order asked for last is waited for.
    smoothing: Arc<AtomicBool>,
    /// The same for the history day by day asked for last.
    diary: Arc<AtomicBool>,
    /// Why no player opens, once known: a load asked for now fails at once, and still waits
    /// in case one opens later (the server set up meanwhile).
    no_player: Option<String>,
}

impl Book {
    /// The number of the load asked for last.
    pub(super) fn last(&self) -> i32 {
        self.last
    }

    /// The window is gone, and with it everybody who waits for a load asked so far. Those not
    /// begun are forgotten: a radio must not start hours later, once a server answers.
    pub(super) fn disown(&mut self) {
        self.disowned = self.last;
        self.waiting.clear();
        self.diary.store(false, Ordering::Relaxed);
    }

    pub(super) fn disowned(&self, ticket: Ticket) -> bool {
        ticket.id <= self.disowned
    }

    /// The yes to Radio Browser is taken back: a yes given again revives no load.
    pub(super) fn withdraw(&mut self) {
        self.withdrawn = self.last;
    }

    pub(super) fn withdrawn(&self, ticket: Ticket) -> bool {
        ticket.id <= self.withdrawn
    }

    /// The load `id` asks the list for a station.
    pub(super) fn listed(&mut self, id: i32) {
        self.listed = Some(id);
    }

    pub(super) fn asks_list(&self, ticket: Ticket) -> bool {
        matches!(ticket.kind, Kind::Places | Kind::Place | Kind::FindPlaces)
            || self.listed == Some(ticket.id)
    }

    /// A number in the loads' order for an ask that makes no report.
    pub(super) fn stamp(&mut self) -> i32 {
        self.last += 1;
        self.last
    }

    pub(super) fn ticket(&mut self, kind: Kind) -> Ticket {
        self.stamp();
        self.newest.insert(kind, self.last);
        Ticket {
            id: self.last,
            kind,
        }
    }

    /// The flag of a new order of a playlist: lowered once nobody waits for it.
    pub(super) fn smoothing(&mut self) -> Arc<AtomicBool> {
        self.smoothing = Arc::new(AtomicBool::new(true));
        self.smoothing.clone()
    }

    /// The flag of a new history day by day: the one before stops asking.
    pub(super) fn diarying(&mut self) -> Arc<AtomicBool> {
        self.diary.store(false, Ordering::Relaxed);
        self.diary = Arc::new(AtomicBool::new(true));
        self.diary.clone()
    }

    /// A newer load was asked for while this one ran, and only the last one counts.
    pub(super) fn overtaken(&self, ticket: Ticket) -> bool {
        last_counts(ticket.kind) && self.newest.get(&ticket.kind) != Some(&ticket.id)
    }

    /// The person chose other music: a radio, a station or a smoothed playlist still loading
    /// must not take over.
    pub(super) fn chosen(&mut self) {
        self.newest.remove(&Kind::Radio);
        self.drop_order();
        let dropped = self.newest.remove(&Kind::Tune);
        if dropped.is_some() && dropped == self.comeback.take() {
            log::info!("the internet radio does not come back: other music was chosen");
        }
    }

    /// A mode's ambience or scene, which its window may ask for by itself: as `chosen`, but
    /// the station coming back waits under it.
    pub(super) fn covered(&mut self) {
        if self.comeback.is_some() && self.newest.get(&Kind::Tune) == self.comeback.as_ref() {
            self.newest.remove(&Kind::Radio);
            self.drop_order();
            return;
        }
        self.chosen();
    }

    /// Nobody waits for the order of a playlist any more: it stops asking.
    pub(super) fn drop_order(&mut self) {
        self.newest.remove(&Kind::Smooth);
        self.smoothing.store(false, Ordering::Relaxed);
    }

    /// The person paused: a station or an order still loading must not start playing. Both
    /// may be on their way: a station refused for want of consent drops no order.
    pub(super) fn hold(&mut self) {
        let asked = |kind| self.newest.get(&kind).copied();
        self.held = [asked(Kind::Tune), asked(Kind::Smooth)];
    }

    pub(super) fn release(&mut self) {
        self.held = [None; 2];
    }

    pub(super) fn holds(&self, id: i32) -> bool {
        self.held.contains(&Some(id))
    }

    /// The load `id` has arrived: a station coming back is no longer waited for.
    pub(super) fn done(&mut self, id: i32) {
        if self.comeback == Some(id) {
            self.comeback = None;
        }
    }

    #[cfg(all(test, feature = "demo"))]
    pub(super) fn awaits_comeback(&self) -> bool {
        self.comeback.is_some()
    }

    pub(super) fn coming_back(&mut self, id: i32) {
        self.comeback = Some(id);
    }

    /// The load `id` was wished for just now: if no server answers, it is told and gone.
    pub(super) fn wished(&mut self, id: i32) {
        self.wish = Some(id);
        if self.no_player.is_some() {
            self.drop_wish();
        }
    }

    fn drop_wish(&mut self) {
        let wish = self.wish;
        self.waiting.retain(|(ticket, _)| Some(ticket.id) != wish);
    }

    /// Queues a load for the player; the loads of its kind still waiting are replaced and
    /// returned.
    pub(super) fn wait(&mut self, ticket: Ticket, load: Waiting) -> Vec<Ticket> {
        let (same, rest): (Vec<_>, Vec<_>) = std::mem::take(&mut self.waiting)
            .into_iter()
            .partition(|(old, _)| old.kind == ticket.kind);
        self.waiting = rest;
        self.waiting.push((ticket, load));
        same.into_iter().map(|(old, _)| old).collect()
    }

    pub(super) fn waiting_of(&self, kind: Kind) -> Vec<Ticket> {
        let tickets = self.waiting.iter().map(|(ticket, _)| *ticket);
        tickets.filter(|ticket| ticket.kind == kind).collect()
    }

    pub(super) fn waits(&self, ticket: Ticket) -> bool {
        self.waiting.iter().any(|(waiting, _)| *waiting == ticket)
    }

    /// The load of `ticket` was answered otherwise: it waits no longer.
    pub(super) fn answered(&mut self, ticket: Ticket) {
        self.waiting.retain(|(waiting, _)| *waiting != ticket);
    }

    /// The waiting loads of `kind`, which wait no longer.
    pub(super) fn take_waiting_of(&mut self, kind: Kind) -> Vec<(Ticket, Waiting)> {
        let (of, rest) = std::mem::take(&mut self.waiting)
            .into_iter()
            .partition(|(ticket, _)| ticket.kind == kind);
        self.waiting = rest;
        of
    }

    pub(super) fn take_waiting(&mut self) -> Vec<(Ticket, Waiting)> {
        std::mem::take(&mut self.waiting)
    }

    pub(super) fn no_player(&self) -> Option<&str> {
        self.no_player.as_deref()
    }

    /// A player may open: loads wait for it again.
    pub(super) fn hope(&mut self) {
        self.no_player = None;
    }

    /// No player opens, for `why`: every waiting load fails with it, and keeps waiting.
    /// Those of the kind `spared` are answered otherwise and not told here.
    pub(super) fn give_up(&mut self, why: &str, spared: Option<Kind>) -> Vec<Update> {
        self.no_player = Some(why.to_string());
        let failed = self
            .waiting
            .iter()
            .filter(|(ticket, _)| Some(ticket.kind) != spared)
            .map(|(ticket, _)| tell::loaded(*ticket, Outcome::Failed(why.to_string())))
            .collect();
        self.drop_wish();
        failed
    }
}

/// Each kind, as itself: the match that a new kind breaks.
#[cfg(test)]
fn listed(kind: Kind) -> Kind {
    match kind {
        Kind::Catalog
        | Kind::Shelf
        | Kind::Album
        | Kind::History
        | Kind::Heard
        | Kind::OnDay
        | Kind::Diary
        | Kind::Describe
        | Kind::Find
        | Kind::Albums
        | Kind::Genres
        | Kind::Artist
        | Kind::Playlists
        | Kind::Playlist
        | Kind::Rules
        | Kind::ToPlaylist
        | Kind::Picks
        | Kind::Lately
        | Kind::Later
        | Kind::Unheard
        | Kind::Lyrics
        | Kind::AlbumNotes
        | Kind::Wave
        | Kind::WaveFine
        | Kind::Grid
        | Kind::Radio
        | Kind::Stations
        | Kind::Radios
        | Kind::Tune
        | Kind::Outputs
        | Kind::Places
        | Kind::Place
        | Kind::FindPlaces
        | Kind::FindHeadphones
        | Kind::Kept
        | Kind::Smooth
        | Kind::Suggestions
        | Kind::Way => kind,
    }
}

/// All kinds, for the tests. A new kind breaks the match: add it to both lists here and to
/// `NAMES` in the wire.
#[cfg(test)]
pub(super) fn every_kind() -> [Kind; 38] {
    [
        Kind::Catalog,
        Kind::Shelf,
        Kind::Album,
        Kind::History,
        Kind::Heard,
        Kind::OnDay,
        Kind::Diary,
        Kind::Describe,
        Kind::Find,
        Kind::Albums,
        Kind::Genres,
        Kind::Artist,
        Kind::Playlists,
        Kind::Playlist,
        Kind::Rules,
        Kind::ToPlaylist,
        Kind::Picks,
        Kind::Lately,
        Kind::Later,
        Kind::Unheard,
        Kind::Lyrics,
        Kind::AlbumNotes,
        Kind::Wave,
        Kind::WaveFine,
        Kind::Grid,
        Kind::Radio,
        Kind::Stations,
        Kind::Radios,
        Kind::Tune,
        Kind::Outputs,
        Kind::Way,
        Kind::Places,
        Kind::Place,
        Kind::FindPlaces,
        Kind::FindHeadphones,
        Kind::Kept,
        Kind::Smooth,
        Kind::Suggestions,
    ]
    .map(listed)
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use std::sync::atomic::Ordering;

    use super::{Book, Kind, every_kind};

    /// A station without the yes to Radio Browser drops nothing: a pause holds both.
    #[test]
    fn a_pause_holds_a_station_and_an_order() {
        let mut book = Book::default();
        let order = book.ticket(Kind::Smooth);
        let station = book.ticket(Kind::Tune);

        book.hold();

        assert!(book.holds(order.id), "the order plays by itself");
        assert!(book.holds(station.id), "the station plays by itself");
    }

    /// An order overtaken by other music, a newer order included, stops asking for scores.
    #[test]
    fn other_music_lowers_the_flag_of_an_order() {
        let mut book = Book::default();
        for covered in [false, true] {
            let first = book.smoothing();
            assert!(first.load(Ordering::Relaxed));
            match covered {
                true => book.covered(),
                false => book.chosen(),
            }
            assert!(!first.load(Ordering::Relaxed));
        }
    }

    /// A history day by day asked anew, or for a window that is gone, stops asking.
    #[test]
    fn a_new_diary_or_a_gone_window_lowers_the_flag() {
        let mut book = Book::default();
        let first = book.diarying();
        let second = book.diarying();
        assert!(!first.load(Ordering::Relaxed), "asked anew");
        assert!(second.load(Ordering::Relaxed));

        book.disown();
        assert!(!second.load(Ordering::Relaxed), "the window is gone");
    }

    /// QML tells loads apart by name: every kind needs one of its own.
    #[test]
    fn every_kind_has_a_name_of_its_own() {
        let kinds = every_kind();
        let names: HashSet<&str> = kinds.iter().map(|kind| kind.name()).collect();
        assert!(!names.contains(""), "a kind without a name");
        assert_eq!(names.len(), kinds.len(), "two kinds share a name");
    }
}
