//! Searching: by what was typed, and by a description of the sound.

use super::{Brought, Core, Kind};

impl Core {
    pub(crate) fn describe(&mut self, text: &str, count: usize) -> i32 {
        let text = text.to_string();
        self.spawn(Kind::Describe, move |library| {
            let songs = library.describe(&text, count).map(Brought::described);
            songs.map_err(|e| e.to_string())
        })
    }

    /// Songs, albums and artists for what was typed, up to `limit` of each. Without a
    /// server klang still finds what it keeps the names of.
    pub(crate) fn load_found(&mut self, text: &str, limit: usize) -> i32 {
        let text = text.to_string();
        if let (Some(why), Some(library)) = (self.book.no_player(), self.library()) {
            let why = why.to_string();
            return self.spawn_now(Kind::Find, move || {
                let hits = library.search(&text, limit).map(Brought::found);
                hits.map_err(|_| why)
            });
        }
        self.spawn(Kind::Find, move |library| {
            let hits = library.search(&text, limit).map(Brought::found);
            hits.map_err(|e| e.to_string())
        })
    }
}
