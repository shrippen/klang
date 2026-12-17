//! The queue: the songs of a list in order, what was played before and what comes next.
//!
//! ```text
//!   entries:  [1 a] [2 b] [3 c] [4 d]      a song may stand twice, its key tells them apart
//!                      ▲ at                before: played, after: to come
//! ```
//! Pure data. `order.rs` decides what its changes mean for what plays.

use klang_navidrome::Song;

/// One place in the queue.
#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    pub key: u32,
    pub song: Song,
    /// It could not be fetched or played: passed over until the person asks for it.
    pub broken: bool,
}

/// Where added songs go.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Spot {
    /// Right after the song playing.
    Next,
    End,
}

/// A change the person makes to the queue. Unknown keys change nothing.
#[derive(Debug, Clone, PartialEq)]
pub enum Edit {
    Add {
        songs: Vec<Song>,
        spot: Spot,
    },
    /// Puts an entry in front of another, or at the end.
    Move {
        key: u32,
        before: Option<u32>,
    },
    /// Takes an entry out; the one playing stays.
    Remove {
        key: u32,
    },
    /// Takes out everything still to come.
    Clear,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Queue {
    entries: Vec<Entry>,
    /// Key of the entry playing (or asked for and on its way).
    at: Option<u32>,
    last_key: u32,
}

impl Queue {
    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    /// Key of the entry playing.
    pub fn playing(&self) -> Option<u32> {
        self.at
    }

    /// The next entry that is not broken.
    pub(super) fn next(&self) -> Option<&Entry> {
        self.entries[self.coming()..]
            .iter()
            .find(|entry| !entry.broken)
    }

    /// The last entry before the one playing that is not broken.
    pub(super) fn previous(&self) -> Option<&Entry> {
        let at = self.index(self.at?)?;
        self.entries[..at].iter().rev().find(|entry| !entry.broken)
    }

    pub(super) fn song(&self, key: u32) -> Option<&Song> {
        self.index(key).map(|index| &self.entries[index].song)
    }

    /// A new list; nothing of it plays yet. Its keys are new too.
    pub(super) fn replace(&mut self, songs: Vec<Song>) {
        self.entries.clear();
        self.at = None;
        self.insert(0, songs);
    }

    /// `songs` in place of everything still to come.
    pub(super) fn follow(&mut self, songs: Vec<Song>) {
        self.entries.truncate(self.coming());
        self.insert(self.entries.len(), songs);
    }

    /// The entry plays now.
    pub(super) fn go(&mut self, key: u32) {
        if self.index(key).is_some() {
            self.at = Some(key);
        }
    }

    /// A song from outside the queue (the radio) plays now, so it joins as the last one.
    pub(super) fn go_new(&mut self, song: Song) {
        self.insert(self.entries.len(), vec![song]);
        self.at = Some(self.last_key);
    }

    pub(super) fn mark(&mut self, key: u32, broken: bool) {
        if let Some(index) = self.index(key) {
            self.entries[index].broken = broken;
        }
    }

    pub(super) fn edit(&mut self, edit: Edit) {
        match edit {
            Edit::Add { songs, spot } => {
                let index = match spot {
                    Spot::Next => self.coming(),
                    Spot::End => self.entries.len(),
                };
                self.insert(index, songs);
            }
            Edit::Move { key, before } => self.shift(key, before),
            Edit::Remove { key } if self.at != Some(key) => {
                self.entries.retain(|entry| entry.key != key);
            }
            Edit::Remove { .. } => {}
            Edit::Clear => self.entries.truncate(self.coming()),
        }
    }

    fn shift(&mut self, key: u32, before: Option<u32>) {
        let known = before.is_none_or(|before| self.index(before).is_some());
        let Some(from) = self.index(key).filter(|_| known && before != Some(key)) else {
            return;
        };
        let entry = self.entries.remove(from);
        let to = before.and_then(|before| self.index(before));
        self.entries.insert(to.unwrap_or(self.entries.len()), entry);
    }

    /// Index of the first entry still to come.
    fn coming(&self) -> usize {
        let at = self.at.and_then(|key| self.index(key));
        at.map_or(0, |index| index + 1)
    }

    fn index(&self, key: u32) -> Option<usize> {
        self.entries.iter().position(|entry| entry.key == key)
    }

    fn insert(&mut self, index: usize, songs: Vec<Song>) {
        let first = self.last_key + 1;
        self.last_key += songs.len() as u32;
        let entries = songs.into_iter().zip(first..).map(|(song, key)| Entry {
            key,
            song,
            broken: false,
        });
        self.entries.splice(index..index, entries);
    }
}
