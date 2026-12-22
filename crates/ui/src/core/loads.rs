//! The bookkeeping of loads: each one gets an id and reports once, how it ended.

use std::collections::HashMap;

use klang_player::{Library, Playlist, Song};
pub(crate) use klang_wire::{Kind, Outcome};

use super::{Browse, Core, Loaded, Update};
use crate::views;

/// A load that waits for the player to open.
pub(super) type Waiting = Box<dyn FnOnce(Library) -> Loaded + Send>;

/// Only the last one asked counts: a page asks anew at every letter typed, and an older
/// answer may come in later. Of the others a mode may have several on their way.
fn last_counts(kind: Kind) -> bool {
    matches!(
        kind,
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
            | Kind::Radio
    )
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
            Loaded::Lyrics(lyrics.map(|lyrics| (id, lyrics)))
        })
    }

    pub(crate) fn load_wave(&mut self, id: &str) -> i32 {
        let id = id.to_string();
        self.spawn(Kind::Wave, move |library| {
            let wave = library.song(&id).and_then(|song| library.waveform(&song));
            Loaded::Wave(wave.map(|points| (id, points)).map_err(|e| e.to_string()))
        })
    }

    /// A playlist's page; its songs are remembered for the player to find.
    pub(super) fn playlist_update(&mut self, list: &Playlist, songs: &[Song]) -> Update {
        self.remember(songs.iter());
        Update::Browse(Browse::Playlist(
            views::playlist_page(list, songs).to_string(),
        ))
    }
}

impl Loaded {
    /// Failed, empty or ok, by what arrived.
    pub(super) fn outcome(&self) -> Outcome {
        match self {
            Loaded::Catalog(Ok(rows)) => filled(rows.len()),
            Loaded::Shelf(Ok(rows)) => filled(rows.len()),
            Loaded::Described(Ok(rows)) => filled(rows.len()),
            Loaded::History(Ok(rows)) => filled(rows.len()),
            Loaded::Found(Ok(hits)) => {
                filled(hits.songs.len() + hits.albums.len() + hits.artists.len())
            }
            Loaded::Albums(Ok(albums)) => filled(albums.len()),
            Loaded::Genres(Ok(genres)) => filled(genres.len()),
            Loaded::Artist(Ok(page)) => filled(page.shown()),
            Loaded::Playlists(Ok(lists)) => filled(lists.len()),
            Loaded::Catalog(Err(why))
            | Loaded::Shelf(Err(why))
            | Loaded::History(Err(why))
            | Loaded::Described(Err(why))
            | Loaded::Found(Err(why))
            | Loaded::Albums(Err(why))
            | Loaded::Genres(Err(why))
            | Loaded::Artist(Err(why))
            | Loaded::Playlists(Err(why))
            | Loaded::Playlist(Err(why))
            | Loaded::Picks(Err(why))
            | Loaded::Lately(Err(why))
            | Loaded::Later(Err(why))
            | Loaded::Unheard(Err(why))
            | Loaded::Added(Err(why))
            | Loaded::Seeds(Err(why))
            | Loaded::Wave(Err(why))
            | Loaded::Lyrics(Err(why)) => Outcome::Failed(why.clone()),
            other => other.outcome_rest(),
        }
    }

    /// The second half of `outcome`, split to keep each match small.
    fn outcome_rest(&self) -> Outcome {
        match self {
            Loaded::Playlist(Ok((_, songs))) => filled(songs.len()),
            Loaded::Picks(Ok(picks)) => filled(picks.len()),
            Loaded::Later(Ok(albums)) => filled(albums.len()),
            Loaded::Lately(Ok((heard, added))) => filled(heard.len() + added.len()),
            Loaded::Unheard(Ok(albums)) => filled(albums.len()),
            Loaded::Lyrics(Ok((_, lyrics))) => filled(lyrics.lines.len()),
            Loaded::Wave(Ok((_, points))) => filled(points.len()),
            Loaded::Seeds(Ok(songs)) => filled(songs.len()),
            Loaded::Added(Ok(())) => Outcome::Ok,
            // `outcome` took these.
            Loaded::Catalog(_)
            | Loaded::Shelf(_)
            | Loaded::History(_)
            | Loaded::Described(_)
            | Loaded::Found(_)
            | Loaded::Albums(_)
            | Loaded::Genres(_)
            | Loaded::Artist(_)
            | Loaded::Playlists(_)
            | Loaded::Playlist(Err(_))
            | Loaded::Picks(Err(_))
            | Loaded::Lately(Err(_))
            | Loaded::Later(Err(_))
            | Loaded::Unheard(Err(_))
            | Loaded::Added(Err(_))
            | Loaded::Seeds(Err(_))
            | Loaded::Wave(Err(_))
            | Loaded::Lyrics(Err(_)) => unreachable!("placed in `outcome`"),
        }
    }
}

fn filled(rows: usize) -> Outcome {
    match rows {
        0 => Outcome::Empty,
        _ => Outcome::Ok,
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

    use klang_player::{Artist, ArtistInfo};

    use super::{Kind, Loaded, Outcome};
    use crate::views::ArtistPage;

    /// An artist only on others' albums still has a page: its popular songs.
    #[test]
    fn an_artist_without_albums_but_with_songs_is_no_empty_page() {
        let page = ArtistPage {
            artist: Artist::default(),
            albums: Vec::new(),
            info: ArtistInfo::default(),
            top: vec![klang_player::Song::default()],
        };
        assert_eq!(Loaded::Artist(Ok(page)).outcome(), Outcome::Ok);
    }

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
