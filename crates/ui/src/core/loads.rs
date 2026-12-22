//! The bookkeeping of loads: each one gets an id and reports once, how it ended.

use std::collections::HashMap;

use klang_player::Library;
pub(crate) use klang_wire::{Kind, Outcome};

use super::{Brought, Core, Loaded, Update};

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
        | Kind::Picks
        | Kind::Lately
        | Kind::Later
        | Kind::Unheard
        | Kind::Lyrics
        | Kind::Wave
        | Kind::Radio => true,
        Kind::Catalog
        | Kind::Shelf
        | Kind::Album
        | Kind::History
        | Kind::Describe
        | Kind::ToPlaylist => false,
    }
}

/// The id of one load and what it fetches.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Ticket {
    pub(crate) id: i32,
    pub(crate) kind: Kind,
}

/// The one report a load makes when it ends.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Report {
    pub(crate) ticket: Ticket,
    pub(crate) outcome: Outcome,
}

impl Report {
    pub(super) fn update(ticket: Ticket, outcome: Outcome) -> Update {
        Update::Loaded(Report { ticket, outcome })
    }
}

impl Core {
    pub(crate) fn load_lyrics(&mut self, id: &str) -> i32 {
        let id = id.to_string();
        self.spawn(Kind::Lyrics, move |library| {
            let lyrics = library.lyrics(&id).map_err(|e| e.to_string());
            lyrics.map(|lyrics| Brought::lyrics((id, lyrics)))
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
    /// The last load asked for, per kind.
    newest: HashMap<Kind, i32>,
    waiting: Vec<(Ticket, Waiting)>,
    /// Why no player opens, once known: a load asked for now fails at once, and still waits
    /// in case one opens later (the server set up meanwhile).
    no_player: Option<String>,
}

impl Book {
    /// The number of the load asked for last.
    pub(super) fn last(&self) -> i32 {
        self.last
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

    /// A newer load was asked for while this one ran, and only the last one counts.
    pub(super) fn overtaken(&self, ticket: Ticket) -> bool {
        last_counts(ticket.kind) && self.newest.get(&ticket.kind) != Some(&ticket.id)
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
    pub(super) fn give_up(&mut self, why: &str) -> Vec<Update> {
        self.no_player = Some(why.to_string());
        self.waiting
            .iter()
            .map(|(ticket, _)| Report::update(*ticket, Outcome::Failed(why.to_string())))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::Kind;

    /// QML tells loads apart by name: every kind needs one of its own. A new kind breaks
    /// this match: add it here and to `NAMES`.
    #[test]
    fn every_kind_has_a_name_of_its_own() {
        let listed = |kind: Kind| match kind {
            Kind::Catalog
            | Kind::Shelf
            | Kind::Album
            | Kind::History
            | Kind::Describe
            | Kind::Find
            | Kind::Albums
            | Kind::Genres
            | Kind::Artist
            | Kind::Playlists
            | Kind::Playlist
            | Kind::ToPlaylist
            | Kind::Picks
            | Kind::Lately
            | Kind::Later
            | Kind::Unheard
            | Kind::Lyrics
            | Kind::Wave
            | Kind::Radio => kind,
        };
        let kinds = [
            Kind::Catalog,
            Kind::Shelf,
            Kind::Album,
            Kind::History,
            Kind::Describe,
            Kind::Find,
            Kind::Albums,
            Kind::Genres,
            Kind::Artist,
            Kind::Playlists,
            Kind::Playlist,
            Kind::ToPlaylist,
            Kind::Picks,
            Kind::Lately,
            Kind::Later,
            Kind::Unheard,
            Kind::Lyrics,
            Kind::Wave,
            Kind::Radio,
        ]
        .map(listed);

        let names: HashSet<&str> = kinds.iter().map(|kind| kind.name()).collect();
        assert!(!names.contains(""), "a kind without a name");
        assert_eq!(names.len(), kinds.len(), "two kinds share a name");
    }
}
