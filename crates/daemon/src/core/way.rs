//! A way through the library from one song, album or artist to another.
//!
//! ```text
//!  "Harbour Lights" (album)  ──▶ its most played song ─┐
//!                                                      ├─▶ from ─▶ … ─▶ to
//!  "Ines Valtonen" (artist)  ──▶ their most played ────┘
//! ```

use std::cmp::Reverse;

use klang_player::{Library, LibraryError, Song};
use klang_wire::{WayEnd, What};

use super::loads::Kind;
use super::{Brought, Core};

/// Albums of an artist looked through for their most played song, the most played first.
const ARTIST_ALBUMS: usize = 24;

pub(super) enum Way {
    /// The songs from one end to the other; none: there is no way.
    Songs(Vec<Song>),
    /// Both ends are one song.
    Same,
}

impl Core {
    /// Up to `count` songs from `from` to `to`, both among them.
    pub(crate) fn load_way(&mut self, from: WayEnd, to: WayEnd, count: usize) -> i32 {
        self.spawn(Kind::Way, move |library| {
            way(&library, &from, &to, count).map(Brought::way)
        })
    }
}

fn way(library: &Library, from: &WayEnd, to: &WayEnd, count: usize) -> Result<Way, String> {
    let from = stand_in(library, from)?;
    let to = stand_in(library, to)?;
    if from.id == to.id {
        return Ok(Way::Same);
    }

    let mut songs = match library.path(&from.id, &to.id, count.saturating_sub(1)) {
        Err(LibraryError::SameSong) => return Ok(Way::Same),
        found => found.map_err(|why| why.to_string())?,
    };
    if songs.is_empty() {
        return Ok(Way::Songs(songs));
    }

    songs.retain(|song| song.id != from.id);
    songs.insert(0, from);
    // A source may give one song more than asked: the end stays.
    if songs.len() > count && count >= 2 {
        songs.drain(count - 1..songs.len() - 1);
    }

    Ok(Way::Songs(without_copies(songs)))
}

/// The way with no recording twice in a row.
fn without_copies(mut songs: Vec<Song>) -> Vec<Song> {
    // A copy (album, best-of) has its own id: told by title and artist.
    let copy = |a: &Song, b: &Song| a.title == b.title && a.artist == b.artist;
    let Some(end) = songs.pop() else {
        return songs;
    };

    songs.dedup_by(|next, before| copy(next, before));
    while songs.len() > 1 && songs.last().is_some_and(|last| copy(last, &end)) {
        songs.pop();
    }
    songs.push(end);

    songs
}

/// The song that stands for an end: itself, or the most played one of the album or artist.
fn stand_in(library: &Library, end: &WayEnd) -> Result<Song, String> {
    let fail = |why: LibraryError| why.to_string();
    let songs = match end.what {
        What::Song => return library.song(&end.id).map_err(fail),
        What::Album => library.album(&end.id).map_err(fail)?.1,
        What::Artist => artist_songs(library, &end.id).map_err(fail)?,
    };

    // The first of the most played: `min_by_key` keeps the earlier of two equals.
    let most = songs
        .into_iter()
        .min_by_key(|song| Reverse(song.play_count));
    most.ok_or_else(|| "nothing to start a way from".into())
}

fn artist_songs(library: &Library, id: &str) -> Result<Vec<Song>, LibraryError> {
    let mut albums = library.artist(id)?.1;
    albums.sort_by_key(|album| Reverse(album.play_count));

    let mut songs = Vec::new();
    for album in albums.iter().take(ARTIST_ALBUMS) {
        songs.extend(library.album(&album.id)?.1);
    }

    Ok(songs)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn song(id: &str, title: &str) -> Song {
        Song {
            id: id.into(),
            title: title.into(),
            artist: "Ada".into(),
            ..Song::default()
        }
    }

    fn ids(songs: Vec<Song>) -> Vec<String> {
        without_copies(songs)
            .into_iter()
            .map(|song| song.id)
            .collect()
    }

    /// A recording kept twice (album, best-of) has two ids.
    #[test]
    fn a_copy_of_the_song_before_is_left_out_and_the_ends_stay() {
        let way = vec![
            song("from", "A"),
            song("from-copy", "A"),
            song("b", "B"),
            song("b-copy", "B"),
            song("to-copy", "C"),
            song("to", "C"),
        ];
        assert_eq!(ids(way), ["from", "b", "to"]);

        let ends = vec![song("from", "A"), song("to", "A")];
        assert_eq!(ids(ends), ["from", "to"]);
    }
}
