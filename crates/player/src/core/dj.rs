//! The DJ: guests between the person's own songs.
//!
//! ```text
//!   playing a, own b, own c      a ──▶ like b? ──▶ the runner asks the servers
//!   often: every second song     a b G c …          one guest, behind the next own song
//! ```
//! One guest ahead at a time; which of the servers' songs it is, is decided here.

use std::collections::HashSet;

use klang_navidrome::Song;

use super::{Core, Edit, Effect, Entry, Guest, Guests, Input, Queue, Repeat, Want};
use crate::date::parse_day;
use crate::settings::Dj;

/// Days without a play until a song counts as not heard for long.
const LONG_AGO_DAYS: i64 = 180;
/// A song played today or yesterday is no guest.
const LATELY_DAYS: i64 = 2;
/// Plays from which a song is a proven one.
const OFTEN_PLAYS: u32 = 5;
/// Stars from which a song is loved.
const LOVED_STARS: u8 = 4;
/// The person rated it so: not wanted.
const UNWANTED_STARS: u8 = 1;

/// What the DJ waits for and remembers.
#[derive(Debug, Default)]
pub(super) struct Booth {
    asked: Option<Asked>,
    /// A guest was taken out behind this entry: songs are counted from after it.
    since: Option<u32>,
}

#[derive(Debug, Clone, PartialEq)]
struct Asked {
    ask: u64,
    /// The entry the guest is to follow and the one it goes before; asked for once.
    host: u32,
    after: u32,
}

/// What a guest must be, as the queue stood when it was asked for.
#[derive(Debug, Clone, Default)]
pub(crate) struct Taste {
    /// Ids queued, heard since klang started, or taken out of this list.
    known: HashSet<String>,
    /// The artists it would stand between.
    beside: Vec<String>,
}

impl Taste {
    /// One that knows the songs `ids` and nothing else.
    #[cfg(test)]
    pub(crate) fn knowing(ids: &[&str]) -> Taste {
        Taste {
            known: ids.iter().map(|id| id.to_string()).collect(),
            beside: Vec::new(),
        }
    }

    pub(crate) fn knows(&self, id: &str) -> bool {
        self.known.contains(id)
    }

    /// Why `song` may be a guest on `day` (days since 1970); none if it may not.
    pub(crate) fn why(&self, song: &Song, day: i64) -> Option<Guest> {
        let last = song.played.as_deref().and_then(parse_day);
        let lately = last.is_some_and(|last| day - last < LATELY_DAYS);
        let beside = !song.artist.is_empty() && self.beside.contains(&song.artist);
        if song.rating == UNWANTED_STARS || self.knows(&song.id) || beside || lately {
            return None;
        }

        if song.play_count == 0 {
            return Some(Guest::NeverHeard);
        }
        if last.is_some_and(|last| day - last > LONG_AGO_DAYS) {
            return Some(Guest::LongAgo);
        }
        if song.starred || song.rating >= LOVED_STARS {
            return Some(Guest::Loved);
        }
        (song.play_count >= OFTEN_PLAYS).then_some(Guest::Often)
    }
}

/// What the DJ asks the servers for: a song like `like`, to stand before `after`.
#[derive(Debug, Clone)]
pub(crate) struct Wish {
    pub(crate) like: Song,
    pub(crate) after: Song,
    pub(crate) taste: Taste,
}

impl Core {
    /// Asks for songs like the next one if a guest belongs behind it.
    pub(super) fn invite(&mut self) {
        let Some((host, after)) = self.host() else {
            return;
        };
        let asked = |last: &Asked| (last.host, last.after) == (host.key, after.key);
        if self.booth.asked.as_ref().is_some_and(asked) {
            return;
        }

        self.asks += 1;
        self.booth.asked = Some(Asked {
            ask: self.asks,
            host: host.key,
            after: after.key,
        });
        let wish = Wish {
            taste: self.taste(&host.song, &after.song),
            like: host.song,
            after: after.song,
        };
        self.effects.push(Effect::Company {
            ask: self.asks,
            wish,
        });
    }

    fn taste(&self, host: &Song, after: &Song) -> Taste {
        let queued = self.queue.entries().iter().map(|entry| &entry.song.id);
        let heard = self.history.iter().map(|song| &song.id);
        let known = queued.chain(heard).chain(self.queue.refused());
        Taste {
            known: known.cloned().collect(),
            beside: vec![host.artist.clone(), after.artist.clone()],
        }
    }

    /// What the servers bring the DJ; anything else is none of its business.
    pub(super) fn booth_fact(&mut self, input: Input) {
        if let Input::Company { ask, songs, day } = input {
            self.company(ask, songs, day);
        }
    }

    /// What the servers gave for ask `ask`; `day` in days since 1970.
    fn company(&mut self, ask: u64, songs: Vec<Song>, day: i64) {
        let Some(asked) = self.booth.asked.clone().filter(|asked| asked.ask == ask) else {
            return;
        };
        // The queue may have gone on or changed: the place must still be the one asked for.
        let Some((host, after)) = self.host() else {
            return;
        };
        if (host.key, after.key) != (asked.host, asked.after) {
            return;
        }
        let taste = self.taste(&host.song, &after.song);
        let Some((song, why)) = choose(songs, day, &taste, &self.queue) else {
            return;
        };

        self.queue_mut().invite(host.key, song, why);
        self.recheck();
    }

    /// Whether this queue is one the DJ brings guests to: the person's own, not under a
    /// mode's scene or an internet radio. Told to the window too.
    pub(crate) fn takes_guests(&self) -> bool {
        let aside = matches!(self.want, Want::Scene { .. } | Want::Live);
        self.queue.guests() == Guests::Welcome && !aside
    }

    /// The entries a guest belongs between now. None while the DJ is off, the queue takes no
    /// guests or repeats, or does not play.
    fn host(&self) -> Option<(Entry, Entry)> {
        let every = self.tuning.dj.every()?;
        let welcome = self.takes_guests() && self.queue.repeat() == Repeat::Off;
        let plays = matches!(self.want, Want::Single(_)) && self.own_lead().is_some();
        if !welcome || !plays {
            return None;
        }

        let (host, after) = self.queue.host(every, self.booth.since)?;
        Some((host.clone(), after.clone()))
    }

    /// The level changed: ask anew, and with the DJ off the guests to come leave.
    pub(super) fn booth_changed(&mut self) {
        self.booth = Booth::default();
        if self.tuning.dj != Dj::Off {
            return;
        }
        self.queue_mut().drop_guests();
        self.aside.drop_guests();
        self.recheck();
    }

    /// Before the person's `edit`: a guest taken out is not replaced at once; after a
    /// shuffle the guests are placed anew.
    pub(super) fn before_edit(&mut self, edit: &Edit) {
        match edit {
            Edit::Remove { key } => {
                if let Some(host) = self.queue.before_guest(*key) {
                    self.booth.since = Some(host);
                    self.queue_mut().refuse(*key);
                }
            }
            Edit::Shuffle { .. } => self.booth = Booth::default(),
            _ => {}
        }
    }
}

/// Heard never or not for long, or one the person likes and knows.
fn unheard(why: Guest) -> bool {
    matches!(why, Guest::NeverHeard | Guest::LongAgo)
}

/// The guest of the servers' songs: unheard and proven ones take turns, the first of the
/// servers' order wins.
fn choose(songs: Vec<Song>, day: i64, taste: &Taste, queue: &Queue) -> Option<(Song, Guest)> {
    let mut fit: Vec<(Song, Guest)> = songs
        .into_iter()
        .filter_map(|song| taste.why(&song, day).map(|why| (song, why)))
        .collect();
    let last = queue.entries().iter().rev().find_map(|entry| entry.guest);
    let turn = !last.is_some_and(unheard);
    let due = fit.iter().position(|(_, why)| unheard(*why) == turn);
    if fit.is_empty() {
        return None;
    }

    Some(fit.swap_remove(due.unwrap_or(0)))
}
