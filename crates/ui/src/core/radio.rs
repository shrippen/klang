//! A radio from an album or an artist: its songs are the seeds, the first one plays.

use klang_player::{Library, LibraryError, Seeded, Song};
use klang_wire::What;

use super::loads::Kind;
use super::{Core, Loaded};

/// Seeds kept: enough to stay with the album or artist, few enough to be asked in turn.
const SEED_CAP: usize = 24;

/// What a radio starts from.
enum Origin {
    Album,
    Artist,
}

impl Core {
    /// `what`: album or artist; a song loads nothing. The seeds load in the
    /// background; the first one plays when they arrive (`start_radio`).
    pub(crate) fn radio(&mut self, what: What, id: &str) -> i32 {
        let id = id.to_string();
        let origin = match what {
            What::Album => Origin::Album,
            What::Artist => Origin::Artist,
            What::Song => {
                return self.spawn(Kind::Radio, |_| Loaded::Seeds(Err("no such radio".into())));
            }
        };
        self.spawn(Kind::Radio, move |library| {
            Loaded::Seeds(seeds(&library, origin, &id))
        })
    }

    /// The first seed plays and is put on like any list the person starts; the seeds go on.
    pub(super) fn start_radio(&mut self, seeds: &[Song]) {
        self.remember(seeds.iter());
        let Some(first) = seeds.first() else {
            return;
        };
        let ids = seeds.iter().map(|song| song.id.clone()).collect();
        let first = first.clone();
        self.with_player(|player| player.put_on(vec![first], 0, Box::new(Seeded::new(ids))));
    }
}

/// The songs of the album, or of the artist's albums taken in turn, up to `SEED_CAP`.
fn seeds(library: &Library, origin: Origin, id: &str) -> Result<Vec<Song>, String> {
    let fail = |why: LibraryError| why.to_string();
    let albums = match origin {
        Origin::Album => return playable(cut(library.album(id).map_err(fail)?.1)),
        Origin::Artist => library.artist(id).map_err(fail)?.1,
    };

    let mut shelves = Vec::new();
    for album in albums.iter().take(SEED_CAP) {
        shelves.push(library.album(&album.id).map_err(fail)?.1);
    }
    playable(spread(shelves))
}

/// Seeds to start a radio with; none is a failure the person is told about, since the
/// button has already shown the player.
fn playable(songs: Vec<Song>) -> Result<Vec<Song>, String> {
    if songs.is_empty() {
        return Err("nothing to play for this radio".into());
    }
    Ok(songs)
}

/// One song of each album in turn, up to `SEED_CAP`: 12 albums of 10 songs give 2 of each.
fn spread(shelves: Vec<Vec<Song>>) -> Vec<Song> {
    let mut shelves: Vec<_> = shelves.into_iter().map(Vec::into_iter).collect();
    let mut songs = Vec::new();
    while songs.len() < SEED_CAP {
        let before = songs.len();
        for shelf in &mut shelves {
            songs.extend(shelf.next().filter(|_| songs.len() < SEED_CAP));
        }
        if songs.len() == before {
            break;
        }
    }
    songs
}

fn cut(mut songs: Vec<Song>) -> Vec<Song> {
    songs.truncate(SEED_CAP);
    songs
}

#[cfg(all(test, feature = "demo"))]
mod tests;
