//! Which songs heard came from a radio or a station. Told as a song starts, because by the
//! time it is logged other music may have been put on.
//!
//! Under a radio only the songs it brought count: not one the person lined up in between.
//!
//! ```text
//!  station put on ─▶ a starts ─▶ album put on ─▶ a is logged (radio) ─▶ b starts (no radio)
//! ```

use std::collections::HashSet;

use klang_navidrome::{Scrobble, Song};

use super::Runner;
use super::outbox::News;
use crate::date::clock_now;
use crate::library::Asked;

/// Who put the song that starts into the queue.
#[derive(Clone, Copy)]
enum Choice {
    /// A chooser brought it, or it is the one the queue was put on at.
    Brought,
    /// The person lined it up.
    Person,
}

#[derive(Default)]
pub(super) struct Origin {
    /// What chooses now is a radio.
    on_radio: bool,
    /// Songs that started under one.
    songs: HashSet<String>,
}

impl Origin {
    /// A chooser takes over; `radio`: whether it is one.
    pub(super) fn choose(&mut self, radio: bool) {
        self.on_radio = radio;
    }

    fn started(&mut self, id: &str, choice: Choice) {
        match self.on_radio && matches!(choice, Choice::Brought) {
            true => self.songs.insert(id.to_string()),
            false => self.songs.remove(id),
        };
    }

    /// Whether the song `id` started on a radio.
    pub(super) fn radio(&self, id: &str) -> bool {
        self.songs.contains(id)
    }
}

impl Runner {
    /// Tells the server; a song that begins is also noted for the history. A play is kept
    /// until the server took it.
    pub(super) fn scrobble(&mut self, song: Song, kind: Scrobble) {
        if kind == Scrobble::Played {
            return self.mail.counted(song.id, clock_now());
        }
        let choice = match self.core.brought() {
            true => Choice::Brought,
            false => Choice::Person,
        };
        self.origin.started(&song.id, choice);
        let (library, news) = (self.parts.library.clone(), self.mail.news());
        self.pool
            .run(move || match library.scrobble(&song.id, kind) {
                Ok(Asked::Server) => {
                    let _ = news.send(News::Answers);
                }
                Ok(Asked::Nobody) => {}
                Err(why) => log::warn!("scrobble: {why}"),
            });
    }
}

#[cfg(test)]
mod tests {
    use super::{Choice, Origin};

    #[test]
    fn a_song_keeps_the_origin_it_started_with() {
        let mut origin = Origin::default();
        origin.choose(true);
        origin.started("a", Choice::Brought);

        // Other music is put on before `a` is logged.
        origin.choose(false);
        assert!(origin.radio("a"));

        origin.started("a", Choice::Brought);
        assert!(!origin.radio("a"), "heard again, by the person's choice");

        origin.choose(true);
        origin.started("b", Choice::Person);
        assert!(!origin.radio("b"), "lined up by hand while the radio plays");
    }
}
