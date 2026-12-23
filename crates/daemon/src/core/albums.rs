//! The album lists: which order or filter a page asks for, and the genres to filter by.

use klang_player::{AlbumOrder, today};

use super::{Brought, Core, Kind};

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
