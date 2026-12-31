//! OPRA's headphones and their profiles: only with the person's yes, and the kept list goes
//! with it. The search runs on the list on this computer.

use klang_player::{Library, LibraryError};

use super::loads::Ticket;
use super::places::MOST_TYPED;
use super::{Arrived, Brought, Core, Kind};

/// Headphones a search brings at most.
const MOST_HITS: usize = 30;

impl Core {
    fn may_ask_opra(&self) -> bool {
        self.settings.get().opra
    }

    /// The headphones that fit `text` into `headphones`; an empty one only loads the list.
    pub(crate) fn find_headphones(&mut self, text: &str) -> i32 {
        if !self.may_ask_opra() {
            return self.spawn_now(Kind::FindHeadphones, || Ok(Brought::refused()));
        }
        let text: String = text.chars().take(MOST_TYPED).collect();
        let settings = self.settings.clone();
        let load =
            move |library: Library| match library.find_headphones(&settings, &text, MOST_HITS) {
                Ok(hits) => Ok(Brought::headphones(&text, &hits)),
                Err(LibraryError::HeadphonesNotAllowed) => Ok(Brought::refused()),
                Err(why) => Err(why.to_string()),
            };
        // An open player is enough: OPRA's list is no matter of Navidrome's.
        match self.library() {
            Some(library) => self.spawn_now(Kind::FindHeadphones, move || load(library)),
            None => self.spawn(Kind::FindHeadphones, load),
        }
    }

    /// Runs the searches that waited for the player, before the others are given up for want
    /// of Navidrome.
    pub(super) fn run_headphones_waiting(&mut self) {
        let Some(library) = self.library() else {
            return;
        };
        for (ticket, load) in self.book.take_waiting_of(Kind::FindHeadphones) {
            let (library, results) = (library.clone(), self.loads.0.clone());
            std::thread::spawn(move || {
                let _ = results.send(Arrived::Load(ticket, load(library)));
            });
        }
    }

    /// The yes was taken back while the load of `ticket` was on its way.
    pub(super) fn unwanted(&self, ticket: Ticket) -> bool {
        ticket.kind == Kind::FindHeadphones && !self.may_ask_opra()
    }

    /// Without the yes there is no list: also one an earlier run left.
    pub(super) fn heed_headphones(&self) {
        if self.may_ask_opra() {
            return;
        }
        if let Some(library) = self.library() {
            library.forget_headphones();
        }
    }
}
