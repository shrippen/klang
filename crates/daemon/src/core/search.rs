//! Searching: by what was typed, and by a description of the sound.

use klang_player::{Hits, Library};

use super::{Arrived, Brought, Core, Kind, Outcome, Ticket, Update, tell};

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
        let asked = text.to_string();
        self.searched = (asked.clone(), limit);
        let load = move |library: Library| {
            let hits = library.search(&asked, limit).map(Brought::found);
            hits.map_err(|e| e.to_string())
        };
        // The server is known to be away: it is not asked, the load waits for it.
        if let (Some(why), Some(library)) = (self.book.no_player(), self.library()) {
            let why = why.to_string();
            let ticket = self.book.ticket(Kind::Find);
            for replaced in self.book.wait(ticket, Box::new(load)) {
                self.pending.push(tell::loaded(replaced, Outcome::Replaced));
            }
            self.search_own(ticket, library, why);
            return ticket.id;
        }
        self.spawn(Kind::Find, load)
    }

    /// The server's check failed for `why`: the search that waits for it is answered now
    /// from klang's own names.
    pub(super) fn answer_waiting_finds(&mut self, why: &str) {
        let Some(library) = self.library() else {
            return;
        };
        for ticket in self.book.waiting_of(Kind::Find) {
            self.search_own(ticket, library.clone(), why.to_string());
        }
    }

    fn search_own(&self, ticket: Ticket, library: Library, why: String) {
        let (text, limit) = self.searched.clone();
        let results = self.loads.0.clone();
        std::thread::spawn(move || {
            let hits = library.search_own(&text, limit);
            let _ = results.send(Arrived::Own(ticket, why, Box::new(hits)));
        });
    }

    /// klang's own answer to the search that waits for the server. With hits it is done;
    /// without it fails for `why` and waits on, like every load. No trouble: the banner
    /// has said why.
    pub(super) fn own_found(&mut self, ticket: Ticket, why: String, hits: Hits) -> Vec<Update> {
        // Replaced by a newer one, or the player opened meanwhile and runs it.
        if !self.book.waits(ticket) {
            return Vec::new();
        }
        if hits == Hits::default() {
            return vec![tell::loaded(ticket, Outcome::Failed(why))];
        }
        self.book.answered(ticket);

        self.take(Arrived::Load(ticket, Ok(Brought::found(hits))))
    }
}
