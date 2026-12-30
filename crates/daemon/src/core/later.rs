//! The albums put aside to hear later: noting is instant (the list is in memory), the albums
//! themselves are fetched by id.

use klang_player::today;
use serde_json::Value;

use super::{Brought, Core, Kind};

impl Core {
    /// The albums put aside, newest first, with their data from the library.
    pub(crate) fn load_later(&mut self) -> i32 {
        self.spawn(Kind::Later, move |library| {
            let albums = library.later_albums().map(Brought::later);
            albums.map_err(|e| e.to_string())
        })
    }

    /// An error: not written.
    pub(crate) fn note_later(&self, album_id: &str) -> Result<(), String> {
        match self.library() {
            Some(library) => library.note_later(album_id, today()),
            None => Ok(()),
        }
    }

    pub(crate) fn unnote_later(&self, album_id: &str) -> Result<(), String> {
        match self.library() {
            Some(library) => library.unnote_later(album_id),
            None => Ok(()),
        }
    }

    /// The ids of the albums put aside, newest first, as a JSON array.
    pub(crate) fn later_ids(&self) -> String {
        let noted = self.library().map(|library| library.noted_later());
        let ids = noted
            .unwrap_or_default()
            .into_iter()
            .map(|noted| noted.album_id);
        Value::from(ids.collect::<Vec<_>>()).to_string()
    }
}
