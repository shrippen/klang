//! The songs of the library a station is cut from, as the server picks them.

use klang_navidrome::Song;

use super::{Error, Library};

impl Library {
    /// `count` random songs of the years `from` to `to`, both included.
    pub(crate) fn of_years(&self, count: usize, from: u32, to: u32) -> Result<Vec<Song>, Error> {
        self.source()?.random_years(count, from, to)
    }

    /// The songs with a heart.
    pub(crate) fn hearted(&self) -> Result<Vec<Song>, Error> {
        self.source()?.starred()
    }
}
