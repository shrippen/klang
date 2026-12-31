//! The queue: the songs of a list in order, what was played before and what comes next.
//!
//! ```text
//!   entries:  [1 a] [2 b] [3 c] [4 d]      a song may stand twice, its key tells them apart
//!                      ▲ at                before: played, after: to come
//! ```
//! Pure data. `order.rs` decides what its changes mean for what plays.

use std::ops::Range;

use klang_navidrome::Song;
use serde::{Deserialize, Serialize};

/// One place in the queue.
#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    pub key: u32,
    pub song: Song,
    /// It could not be fetched or played: passed over until the person asks for it.
    pub broken: bool,
    /// It joined after the queue's end because it sounds alike.
    alike: bool,
    /// The DJ brought it, and why this one.
    pub guest: Option<Guest>,
    /// Added with `Spot::Next` and not yet played: stays in the block after the song playing.
    pub next: bool,
}

/// Why the DJ chose a guest.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Guest {
    NeverHeard,
    /// Not for half a year.
    LongAgo,
    /// With a heart, or four stars and more.
    Loved,
    Often,
    /// It sounds like the song before.
    Similar,
    SameArtist,
    /// Out about the same year as the song before.
    SameTime,
    /// On the way by sound to the song after.
    Bridge,
    /// It keeps the mood.
    Mood,
    /// A later klang's reason, unknown here.
    #[default]
    Other,
}

impl Guest {
    pub fn name(self) -> &'static str {
        match self {
            Guest::NeverHeard => "never-heard",
            Guest::LongAgo => "long-ago",
            Guest::Loved => "loved",
            Guest::Often => "often",
            Guest::Similar => "similar",
            Guest::SameArtist => "same-artist",
            Guest::SameTime => "same-time",
            Guest::Bridge => "bridge",
            Guest::Mood => "mood",
            Guest::Other => "other",
        }
    }
}

/// Whether the DJ may bring guests into a queue.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Guests {
    /// A radio, a station, a mix or a mode chooses its songs itself.
    #[default]
    Never,
    Welcome,
}

/// A guest's place in a kept queue.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub(crate) struct Invited {
    pub(crate) at: usize,
    #[serde(deserialize_with = "klang_dsp::known")]
    pub(crate) why: Guest,
}

impl Entry {
    /// The person's own song: not one that joined by itself.
    fn own(&self) -> bool {
        !self.alike && self.guest.is_none()
    }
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
    /// Puts the songs after the "next" block in an order drawn from `seed`.
    Shuffle {
        seed: u64,
    },
    Repeat(Repeat),
}

/// What happens when the song playing, or the queue, ends.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Repeat {
    #[default]
    Off,
    /// The song plays again.
    One,
    /// After the last entry the queue goes on at its first.
    All,
}

impl Repeat {
    pub fn name(self) -> &'static str {
        match self {
            Repeat::Off => "off",
            Repeat::One => "one",
            Repeat::All => "all",
        }
    }
}

/// The queue as it is kept over a restart.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub(crate) struct Kept {
    /// Index of the song playing.
    pub(crate) at: Option<usize>,
    pub(crate) position_s: f64,
    /// Indices of the songs that joined because they sound alike.
    pub(crate) alike: Vec<usize>,
    /// The DJ's guests.
    pub(crate) invited: Vec<Invited>,
    #[serde(deserialize_with = "klang_dsp::known")]
    pub(crate) guests: Guests,
    /// Ids of the guests the person took out: not to come into this list again.
    pub(crate) refused: Vec<String>,
    /// Indices of the songs added as "next" that still wait.
    pub(crate) next: Vec<usize>,
    #[serde(deserialize_with = "klang_dsp::known")]
    pub(crate) by: By,
    #[serde(deserialize_with = "klang_dsp::known")]
    pub(crate) repeat: Repeat,
    /// Index of the song it was put on at.
    pub(crate) first: Option<usize>,
    /// It was played to its end: nothing waits.
    pub(crate) ended: bool,
    /// The song it waits at was counted as played.
    pub(crate) counted: bool,
    /// The device it was saved on, for a queue from the server.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) from: Option<String>,
    /// When that was, in Unix seconds.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[serde(rename = "changed-s")]
    pub(crate) changed: Option<i64>,
    pub(crate) songs: Vec<Song>,
}

/// Who put the queue on.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum By {
    #[default]
    Mode,
    Person,
}

impl Kept {
    /// Takes out the guests still to come: the DJ is off.
    pub(super) fn drop_guests(&mut self) {
        let from = self.at.map_or(0, |at| at + 1);
        let mut gone: Vec<usize> = self.invited.iter().map(|one| one.at).collect();
        gone.retain(|at| *at >= from && *at < self.songs.len());
        gone.sort_unstable();
        // A file changed by hand may name one twice.
        gone.dedup();

        // From the back, so the places still to go hold.
        for at in gone.into_iter().rev() {
            self.songs.remove(at);
            self.invited.retain(|one| one.at != at);
            let later = self.invited.iter_mut().map(|one| &mut one.at);
            let marked = self.alike.iter_mut().chain(&mut self.next);
            for index in later.chain(marked).chain(&mut self.first) {
                if *index > at {
                    *index -= 1;
                }
            }
        }
    }

    /// The songs put on, without those that joined later.
    pub(super) fn own(&self) -> Vec<&Song> {
        let guest = |index: &usize| self.invited.iter().any(|one| one.at == *index);
        let own = |index: &usize| !self.alike.contains(index) && !guest(index);
        let indices = (0..self.songs.len()).filter(own);
        indices.map(|index| &self.songs[index]).collect()
    }

    /// The person put it on, heard at least its first `least_s` seconds and left it before
    /// its end.
    pub(super) fn begun(&self, least_s: f64) -> bool {
        let far = self.at != self.first || self.position_s >= least_s;
        self.by == By::Person && self.at.is_some() && !self.ended && far
    }

    /// The song at `at` ended and nothing followed: it waits at the one after it, if any.
    pub(super) fn went_silent(&mut self) {
        let after = self.at.map(|at| at + 1);
        match after.filter(|after| *after < self.songs.len()) {
            Some(after) => {
                self.at = Some(after);
                self.position_s = 0.0;
                self.counted = false;
            }
            None => self.ended = true,
        }
    }

    /// The same songs were put on.
    pub(super) fn same(&self, other: &Kept) -> bool {
        let (mine, others) = (self.own(), other.own());
        let ids = others.iter().map(|song| &song.id);
        mine.iter().map(|song| &song.id).eq(ids)
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Queue {
    entries: Vec<Entry>,
    /// Key of the entry playing (or asked for and on its way).
    at: Option<u32>,
    /// The queue is silent (kept from the last run, stopped, under a scene): the second its
    /// song goes on at. It holds until that song is in the scene, not only asked for, so
    /// nothing that comes between loses it; another song takes it away.
    waits: Option<f64>,
    by: By,
    guests: Guests,
    refused: Vec<String>,
    repeat: Repeat,
    /// Key of the entry it was put on at.
    first: Option<u32>,
    /// Key of the entry last heard to its end.
    over: Option<u32>,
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

    /// Whether the song playing was not lined up by hand: a chooser brought it, or it is the
    /// one the queue was put on at (a station's first).
    pub(super) fn brought(&self) -> bool {
        let entry = self.at.and_then(|key| self.index(key));
        let alike = entry.is_some_and(|index| self.entries[index].alike);
        alike || (self.at.is_some() && self.at == self.first)
    }

    /// The second the silent queue's song goes on at; none while the queue plays.
    pub fn waits(&self) -> Option<f64> {
        self.waits
    }

    pub(super) fn wait(&mut self, position_s: f64) {
        self.waits = self.at.map(|_| position_s);
    }

    /// The queue's song comes in: the second it begins at.
    pub(super) fn sound(&mut self) -> f64 {
        self.waits.take().unwrap_or(0.0)
    }

    pub(super) fn kept(&self, position_s: f64) -> Kept {
        Kept {
            at: self.at.and_then(|key| self.index(key)),
            position_s: self.waits.unwrap_or(position_s),
            alike: (0..self.entries.len())
                .filter(|index| self.entries[*index].alike)
                .collect(),
            invited: self
                .entries
                .iter()
                .enumerate()
                .filter_map(|(at, entry)| entry.guest.map(|why| Invited { at, why }))
                .collect(),
            guests: self.guests,
            refused: self.refused.clone(),
            next: (0..self.entries.len())
                .filter(|index| self.entries[*index].next)
                .collect(),
            by: self.by,
            repeat: self.repeat,
            first: self.first.and_then(|key| self.index(key)),
            ended: false,
            counted: false,
            from: None,
            changed: None,
            songs: self
                .entries
                .iter()
                .map(|entry| entry.song.clone())
                .collect(),
        }
    }

    pub(super) fn restore(&mut self, kept: Kept) {
        self.replace(kept.songs);
        let at = kept.at.and_then(|at| self.entries.get(at));
        self.at = at.map(|entry| entry.key);
        for index in kept.alike {
            if let Some(entry) = self.entries.get_mut(index) {
                entry.alike = true;
            }
        }
        for one in kept.invited {
            if let Some(entry) = self.entries.get_mut(one.at) {
                entry.guest = Some(one.why);
            }
        }
        self.guests = kept.guests;
        self.refused = kept.refused;
        for index in kept.next {
            if let Some(entry) = self.entries.get_mut(index) {
                entry.next = true;
            }
        }
        self.tidy();
        self.by = kept.by;
        let first = kept.first.and_then(|first| self.entries.get(first));
        self.first = first.map(|entry| entry.key);
        if kept.ended {
            self.over = self.at;
            return;
        }
        self.wait(kept.position_s);
    }

    pub fn repeat(&self) -> Repeat {
        self.repeat
    }

    /// The next entry that is not broken; with `Repeat::All` after the last, the first
    /// that is no guest.
    pub(super) fn next(&self) -> Option<&Entry> {
        let after = self.entries[self.coming()..]
            .iter()
            .find(|entry| !entry.broken);
        if after.is_some() || self.repeat != Repeat::All {
            return after;
        }
        // A new round is of the person's songs alone.
        let own = |entry: &&Entry| !entry.broken && entry.guest.is_none();
        self.entries.iter().find(own)
    }

    /// What is lined up behind the song playing: with `Repeat::One` the song itself,
    /// lined up like any next song (same transition); else `next()`. A skip goes by `next()`.
    pub(super) fn after(&self) -> Option<&Entry> {
        let playing = self.at.and_then(|key| self.index(key));
        let own = playing.map(|index| &self.entries[index]);
        match own.filter(|entry| self.repeat == Repeat::One && !entry.broken) {
            Some(entry) => Some(entry),
            None => self.next(),
        }
    }

    /// The last entry before the one playing that is not broken.
    pub(super) fn previous(&self) -> Option<&Entry> {
        let at = self.index(self.at?)?;
        self.entries[..at].iter().rev().find(|entry| !entry.broken)
    }

    pub(super) fn guests(&self) -> Guests {
        self.guests
    }

    /// The next song and the one after it, if a guest belongs between them: both own,
    /// not both in the "next" block, and with the first `every - 1` own songs
    /// since the last guest, counted from after `since` too.
    pub(super) fn host(&self, every: usize, since: Option<u32>) -> Option<(&Entry, &Entry)> {
        let coming = self.coming();
        let sound = |entry: &Entry| !entry.broken;
        let at = coming + self.entries[coming..].iter().position(sound)?;
        let host = &self.entries[at];
        let after = self.entries[at + 1..].iter().find(|entry| sound(entry))?;
        let block = host.next && after.next;
        if !host.own() || !after.own() || block {
            return None;
        }

        let playing = coming.saturating_sub(1);
        let put_on = self.first.and_then(|key| self.index(key)).unwrap_or(0);
        let counted = since
            .and_then(|key| self.index(key))
            .map_or(0, |key| key + 1);
        let from = put_on.min(playing).max(counted).min(at + 1);
        let run = self.entries[from..=at].iter().rev();
        let run = run.take_while(|entry| entry.guest.is_none()).count();

        (run + 1 >= every).then_some((host, after))
    }

    /// The DJ's `guests` join behind `host`, in their order.
    pub(super) fn invite(&mut self, host: u32, guests: Vec<(Song, Guest)>) {
        let Some(at) = self.index(host) else {
            return;
        };
        let (songs, whys): (Vec<Song>, Vec<Guest>) = guests.into_iter().unzip();
        self.insert(at + 1, songs);
        let joined = self.entries[at + 1..].iter_mut().zip(whys);
        joined.for_each(|(entry, why)| entry.guest = Some(why));
    }

    /// Takes out the guests still to come.
    pub(super) fn drop_guests(&mut self) {
        let coming = self.coming();
        let mut index = 0;
        self.entries.retain(|entry| {
            index += 1;
            index <= coming || entry.guest.is_none()
        });
    }

    /// The entry in front of `key`, if that is a guest still to come.
    pub(super) fn before_guest(&self, key: u32) -> Option<u32> {
        let at = self.index(key).filter(|at| *at >= self.coming().max(1))?;
        self.entries[at].guest?;

        Some(self.entries[at - 1].key)
    }

    pub(super) fn refused(&self) -> impl Iterator<Item = &String> {
        self.refused.iter()
    }

    /// The person takes the guest `key` out of this list for good.
    pub(super) fn refuse(&mut self, key: u32) {
        let song = self.index(key).map(|at| self.entries[at].song.id.clone());
        self.refused.extend(song);
    }

    /// Takes out the guests to come that have no business any more: with `repeat` on, or
    /// with no own song after them.
    fn prune_guests(&mut self) {
        if self.repeat != Repeat::Off {
            return self.drop_guests();
        }
        let coming = self.coming();
        let last_own = self.entries.iter().rposition(Entry::own);
        let mut index = 0;
        self.entries.retain(|entry| {
            index += 1;
            let followed = last_own.is_some_and(|own| index <= own);
            index <= coming || entry.guest.is_none() || followed
        });
    }

    pub(super) fn song(&self, key: u32) -> Option<&Song> {
        self.index(key).map(|index| &self.entries[index].song)
    }

    /// A new list; nothing of it plays yet. Its keys are new too.
    pub(super) fn replace(&mut self, songs: Vec<Song>) {
        self.entries.clear();
        self.at = None;
        self.waits = None;
        self.by = By::Mode;
        self.guests = Guests::Never;
        self.refused.clear();
        self.first = None;
        self.over = None;
        self.insert(0, songs);
    }

    /// The entry playing was heard to its end.
    pub(super) fn end(&mut self) {
        self.over = self.at;
    }

    /// Whether that is so.
    pub(super) fn heard_out(&self) -> bool {
        self.at.is_none() || self.over == self.at
    }

    /// The person put it on, at the entry playing now.
    pub(super) fn own(&mut self, guests: Guests) {
        self.guests = guests;
        self.by = By::Person;
        self.first = self.at;
    }

    /// A mode puts `songs` in place of everything still to come: the queue is the mode's.
    pub(super) fn follow(&mut self, songs: Vec<Song>) {
        self.by = By::Mode;
        self.guests = Guests::Never;
        self.refused.clear();
        self.entries.truncate(self.coming());
        self.insert(self.entries.len(), songs);
    }

    /// The entry plays now. Where that begins a new round, the guests of the last one leave.
    pub(super) fn go(&mut self, key: u32) {
        if self.index(key).is_none() {
            return;
        }
        let wraps = self.wraps_to(key);
        self.at = Some(key);
        self.waits = None;
        if wraps {
            self.entries
                .retain(|entry| entry.key == key || entry.guest.is_none());
        }
        // Back in the list while it repeats: those ahead leave as well.
        if self.repeat != Repeat::Off {
            self.drop_guests();
        }
        self.tidy();
    }

    /// Whether `key` is where `Repeat::All` begins again after the last entry.
    fn wraps_to(&self, key: u32) -> bool {
        let last = self.entries[self.coming()..]
            .iter()
            .all(|entry| entry.broken);
        self.repeat == Repeat::All && last && self.next().is_some_and(|next| next.key == key)
    }

    /// A song from outside the queue (the radio) plays now, so it joins as the last one.
    pub(super) fn go_new(&mut self, song: Song) {
        self.insert(self.entries.len(), vec![song]);
        self.at = Some(self.last_key);
        if let Some(entry) = self.entries.last_mut() {
            entry.alike = true;
        }
        self.waits = None;
        self.tidy();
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
                    Spot::Next => self.block().end,
                    Spot::End => self.entries.len(),
                };
                let count = songs.len();
                // Songs added up from nothing are the person's own list.
                if self.entries.is_empty() {
                    self.guests = Guests::Welcome;
                }
                self.insert(index, songs);
                if spot == Spot::Next {
                    self.entries[index..index + count]
                        .iter_mut()
                        .for_each(|entry| entry.next = true);
                }
            }
            Edit::Move { key, before } => self.shift(key, before),
            Edit::Remove { key } if self.at != Some(key) => {
                self.entries.retain(|entry| entry.key != key);
            }
            Edit::Remove { .. } => {}
            Edit::Clear => self.entries.truncate(self.coming()),
            Edit::Shuffle { seed } => {
                self.drop_guests();
                let from = self.block().end;
                shuffle(&mut self.entries[from..], seed);
            }
            Edit::Repeat(repeat) => self.repeat = repeat,
        }
        self.prune_guests();
    }

    fn shift(&mut self, key: u32, before: Option<u32>) {
        let known = before.is_none_or(|before| self.index(before).is_some());
        let Some(from) = self.index(key).filter(|_| known && before != Some(key)) else {
            return;
        };
        let mut entry = self.entries.remove(from);
        let to = before.and_then(|before| self.index(before));
        let to = to.unwrap_or(self.entries.len());
        // A marked song keeps its mark only where it joins the block, at its ends or inside.
        let block = self.block();
        entry.next &= (block.start..=block.end).contains(&to);
        self.entries.insert(to, entry);
        self.tidy();
    }

    /// The first run of marked entries still to come; without marks, the empty run right
    /// after the song playing. After going back, songs heard already may come before it:
    /// `z [a] x y b`, back to z: `[z] a x y b`, the run is still x y.
    fn block(&self) -> Range<usize> {
        let coming = self.coming();
        let first = self.entries[coming..].iter().position(|entry| entry.next);
        let start = first.map_or(coming, |first| coming + first);
        let run = self.entries[start..].iter().take_while(|entry| entry.next);
        start..start + run.count()
    }

    /// Marks hold only inside that run: played entries and those a move parted from it lose
    /// theirs.
    fn tidy(&mut self) {
        let block = self.block();
        for (index, entry) in self.entries.iter_mut().enumerate() {
            entry.next &= block.contains(&index);
        }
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
            alike: false,
            guest: None,
            next: false,
        });
        self.entries.splice(index..index, entries);
    }
}

/// Fisher–Yates with a splitmix64 stream: the same seed gives the same order.
fn shuffle<T>(items: &mut [T], seed: u64) {
    let mut state = seed;
    let mut draw = || {
        state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    };
    for last in (1..items.len()).rev() {
        let other = (draw() % (last as u64 + 1)) as usize;
        items.swap(last, other);
    }
}
