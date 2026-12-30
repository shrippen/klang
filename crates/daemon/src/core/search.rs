//! Searching: by what was typed, and by a description of the sound.

use klang_player::Library;

use super::loads::Waiting;
use super::{Arrived, Brought, Core, Kind, Outcome, Ticket};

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
        let load = move |library: Library| {
            let hits = library.search(&text, limit).map(Brought::found);
            hits.map_err(|e| e.to_string())
        };
        if let (Some(why), Some(library)) = (self.book.no_player(), self.library()) {
            let why = why.to_string();
            let ticket = self.book.ticket(Kind::Find);
            self.find_away(ticket, Box::new(load), library, why);
            return ticket.id;
        }
        self.spawn(Kind::Find, load)
    }

    /// The server's check failed for `why`: the searches that waited for it are answered
    /// now, not failed with the other loads.
    pub(super) fn answer_waiting_finds(&mut self, why: &str) {
        let Some(library) = self.library() else {
            return;
        };
        for (ticket, load) in self.book.take_waiting_of(Kind::Find) {
            self.find_away(ticket, load, library.clone(), why.to_string());
        }
    }

    /// Runs a search while the server is away. With nothing found it fails with `why`,
    /// which the banner has said already: no trouble anew at every letter.
    fn find_away(&self, ticket: Ticket, load: Waiting, library: Library, why: String) {
        let results = self.loads.0.clone();
        std::thread::spawn(move || {
            let loaded = load(library).or_else(|_| {
                Ok(Brought {
                    outcome: Outcome::Failed(why),
                    ..Brought::added()
                })
            });
            let _ = results.send(Arrived::Load(ticket, loaded));
        });
    }
}
