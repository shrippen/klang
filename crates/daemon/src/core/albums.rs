//! Albums: the lists and shelves a page asks for, in which order or filter, an artist's page,
//! and the genres to filter by.

use klang_player::{AlbumOrder, Library, LibraryError, today};

use super::{Brought, Core, Kind, Loaded};
use crate::views::ArtistPage;

/// Songs on an artist's page under "popular".
const TOP_SONGS: usize = 10;

impl Core {
    /// `count` albums from the one at `offset` on, without their songs.
    pub(crate) fn load_albums(&mut self, order: &str, count: usize, offset: usize) -> i32 {
        let order = album_order(order);
        self.spawn(Kind::Albums, move |library| {
            let albums = library.albums(order, count, offset).map(Brought::albums);
            albums.map_err(|e| e.to_string())
        })
    }

    /// The notes on album `id`. They are an extra of its page: a failure is no notes.
    pub(crate) fn load_album_notes(&mut self, id: &str) -> i32 {
        let id = id.to_string();
        self.spawn(Kind::AlbumNotes, move |library| {
            let notes = library.album_notes(&id).unwrap_or_default();
            Ok(Brought::album_notes((id, notes)))
        })
    }

    /// Up to `count` often played albums not played for long, most played first.
    pub(crate) fn load_unheard(&mut self, count: usize) -> i32 {
        self.spawn(Kind::Unheard, move |library| {
            let albums = library.unheard(today(), count).map(Brought::unheard);
            albums.map_err(|e| e.to_string())
        })
    }

    /// The genres of the library with their album counts.
    pub(crate) fn load_genres(&mut self) -> i32 {
        self.spawn(Kind::Genres, move |library| {
            let genres = library.genres().map(Brought::genres);
            genres.map_err(|e| e.to_string())
        })
    }

    pub(crate) fn load_shelf(&mut self, order: &str, count: usize) -> i32 {
        let order = album_order(order);
        self.spawn(Kind::Shelf, move |library| {
            let shelf = library.shelf(order, count).map(Brought::shelf);
            shelf.map_err(|e| e.to_string())
        })
    }

    /// One album by its id, into the shelf.
    pub(crate) fn load_album(&mut self, id: &str) -> i32 {
        let id = id.to_string();
        self.spawn(Kind::Album, move |library| album_by_id(&library, &id))
    }

    pub(crate) fn load_artist(&mut self, id: &str) -> i32 {
        let id = id.to_string();
        self.spawn(Kind::Artist, move |library| {
            artist_page(&library, &id).map(Brought::artist)
        })
    }

    /// Today's three albums to put on.
    pub(crate) fn load_picks(&mut self) -> i32 {
        self.spawn(Kind::Picks, move |library| {
            let picks = library.picks(today()).map(Brought::picks);
            picks.map_err(|e| e.to_string())
        })
    }

    /// `count` albums each: heard last, added last.
    pub(crate) fn load_lately(&mut self, count: usize) -> i32 {
        self.spawn(Kind::Lately, move |library| {
            let albums = |order| library.albums(order, count, 0).map_err(|e| e.to_string());
            let heard = albums(AlbumOrder::Recent);
            let both = heard.and_then(|heard| Ok((heard, albums(AlbumOrder::Newest)?)));
            both.map(Brought::lately)
        })
    }
}

/// An album from the library by its id, whatever its place in any list.
/// An album the server no longer has is an empty shelf, not a failure: the mode says "gone".
pub(super) fn album_by_id(library: &Library, id: &str) -> Loaded {
    match library.album(id) {
        Ok(album) => Ok(Brought::shelf(vec![album])),
        Err(LibraryError::NotFound) => Ok(Brought::shelf(Vec::new())),
        Err(e) => Err(e.to_string()),
    }
}

/// An artist with albums; the info and top songs are extras: a server that lacks them must
/// not fail the page. They are asked side by side, since Navidrome may fetch the info from
/// Last.fm first: the page waits for the slower of the two, at most one call's time-out.
fn artist_page(library: &Library, id: &str) -> Result<ArtistPage, String> {
    let (artist, albums) = library.artist(id).map_err(|e| e.to_string())?;
    let (info, top) = std::thread::scope(|scope| {
        let info = scope.spawn(|| library.artist_info(id).unwrap_or_default());
        let top = library
            .top_songs(&artist.name, TOP_SONGS)
            .unwrap_or_default();
        (info.join().unwrap_or_default(), top)
    });

    Ok(ArtistPage {
        artist,
        albums,
        info,
        top,
    })
}

/// `years:1990:1999` is the albums of that span (the later year first: newest first),
/// `genre:Jazz` those of a genre, else a name as below.
pub(super) fn album_order(order: &str) -> AlbumOrder {
    if let Some(span) = order.strip_prefix("years:") {
        let years = span.split_once(':');
        let years = years.and_then(|(a, b)| Some((a.parse().ok()?, b.parse().ok()?)));
        if let Some((from, to)) = years {
            return AlbumOrder::Years(from, to);
        }
    }
    if let Some(name) = order.strip_prefix("genre:") {
        return AlbumOrder::Genre(name.to_string());
    }

    match order {
        "recent" => AlbumOrder::Recent,
        "newest" => AlbumOrder::Newest,
        "random" => AlbumOrder::Random,
        "starred" => AlbumOrder::Starred,
        "name" => AlbumOrder::AlphabeticalByName,
        "artist" => AlbumOrder::AlphabeticalByArtist,
        "highest" => AlbumOrder::Highest,
        _ => AlbumOrder::Frequent,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_names_of_the_orders() {
        assert_eq!(album_order("artist"), AlbumOrder::AlphabeticalByArtist);
        assert_eq!(album_order("highest"), AlbumOrder::Highest);
        assert_eq!(album_order("name"), AlbumOrder::AlphabeticalByName);
        assert_eq!(album_order("newest"), AlbumOrder::Newest);
        assert_eq!(album_order("anything"), AlbumOrder::Frequent);
    }

    #[test]
    fn a_span_runs_either_way() {
        assert_eq!(
            album_order("years:2010:2019"),
            AlbumOrder::Years(2010, 2019)
        );
        assert_eq!(
            album_order("years:2019:2010"),
            AlbumOrder::Years(2019, 2010)
        );
        assert_eq!(album_order("years:x:2010"), AlbumOrder::Frequent);
    }

    #[test]
    fn a_genre_keeps_its_name_whole() {
        assert_eq!(album_order("genre:Jazz"), AlbumOrder::Genre("Jazz".into()));
        let name = "Drum & Bass: Liquid";
        assert_eq!(
            album_order(&format!("genre:{name}")),
            AlbumOrder::Genre(name.into())
        );
    }
}
