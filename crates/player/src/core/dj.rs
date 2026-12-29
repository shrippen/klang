//! The DJ: guests between the person's own songs.
//!
//! ```text
//!   playing a, own b, own c      a ──▶ like b? ──▶ the runner asks the servers
//!   often: every second song     a b G c …          one guest, behind the next own song
//! ```
//! One guest ahead at a time; which of the servers' songs it is, is decided here.

use klang_navidrome::Song;

use super::{Core, Edit, Effect, Guest, Guests, Input, Queue, Repeat, Want};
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

#[derive(Debug, Clone, Copy)]
struct Asked {
    ask: u64,
    /// The entry the guest is to follow; it is asked for once.
    host: u32,
}

impl Core {
    /// Asks for songs like the next one if a guest belongs behind it.
    pub(super) fn invite(&mut self) {
        let Some((host, like)) = self.host() else {
            return;
        };
        if self.booth.asked.is_some_and(|asked| asked.host == host) {
            return;
        }

        self.asks += 1;
        self.booth.asked = Some(Asked {
            ask: self.asks,
            host,
        });
        self.effects.push(Effect::Company {
            ask: self.asks,
            like,
        });
    }

    /// What the servers bring the DJ; anything else is none of its business.
    pub(super) fn booth_fact(&mut self, input: Input) {
        if let Input::Company { ask, songs, day } = input {
            self.company(ask, songs, day);
        }
    }

    /// What the servers gave for ask `ask`; `day` in days since 1970.
    fn company(&mut self, ask: u64, songs: Vec<Song>, day: i64) {
        let Some(asked) = self.booth.asked.filter(|asked| asked.ask == ask) else {
            return;
        };
        // The queue may have gone on or changed: the place must still be the one asked for.
        if self.host().is_none_or(|(host, _)| host != asked.host) {
            return;
        }
        let Some((song, why)) = choose(songs, day, &self.queue, &self.history, asked.host) else {
            return;
        };

        self.queue_mut().invite(asked.host, song, why);
        self.recheck();
    }

    /// The entry a guest belongs behind now, with its song. None while the DJ is off, the
    /// queue takes no guests or repeats, or something else than the queue plays.
    fn host(&self) -> Option<(u32, Song)> {
        let every = self.tuning.dj.every()?;
        let welcome = self.queue.guests() == Guests::Welcome && self.queue.repeat() == Repeat::Off;
        let plays = matches!(self.want, Want::Single(_)) && self.own_lead().is_some();
        if !welcome || !plays {
            return None;
        }

        let host = self.queue.host(every, self.booth.since)?;
        Some((host.key, host.song.clone()))
    }

    /// The level changed: ask anew, and with the DJ off the guests to come leave.
    pub(super) fn booth_changed(&mut self) {
        self.booth = Booth::default();
        if self.tuning.dj != Dj::Off {
            return;
        }
        self.queue_mut().drop_guests();
        self.recheck();
    }

    /// Before the person's `edit`: a guest taken out is not replaced at once; after a
    /// shuffle the guests are placed anew.
    pub(super) fn before_edit(&mut self, edit: &Edit) {
        match edit {
            Edit::Remove { key } => {
                if let Some(host) = self.queue.before_guest(*key) {
                    self.booth.since = Some(host);
                }
            }
            Edit::Shuffle { .. } => self.booth = Booth::default(),
            _ => {}
        }
    }
}

/// How well a song is known.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Sort {
    Unheard,
    Proven,
    Rest,
}

fn sort(why: Guest) -> Sort {
    match why {
        Guest::NeverHeard | Guest::LongAgo => Sort::Unheard,
        Guest::Loved | Guest::Often => Sort::Proven,
        Guest::Alike => Sort::Rest,
    }
}

fn why(song: &Song, day: i64) -> Guest {
    let last = song.played.as_deref().and_then(parse_day);
    if song.play_count == 0 {
        return Guest::NeverHeard;
    }
    if last.is_some_and(|last| day - last > LONG_AGO_DAYS) {
        return Guest::LongAgo;
    }
    if song.starred || song.rating >= LOVED_STARS {
        return Guest::Loved;
    }
    match song.play_count >= OFTEN_PLAYS {
        true => Guest::Often,
        false => Guest::Alike,
    }
}

/// The guest behind `host`: none that is queued or played lately, nor by an artist next to
/// it. Unheard and proven songs take turns; the first of the servers' order wins.
fn choose(
    songs: Vec<Song>,
    day: i64,
    queue: &Queue,
    history: &[Song],
    host: u32,
) -> Option<(Song, Guest)> {
    let entries = queue.entries();
    let at = entries.iter().position(|entry| entry.key == host)?;
    let neighbours = &entries[at..entries.len().min(at + 2)];
    let beside = |song: &Song| {
        let same = |other: &Song| !song.artist.is_empty() && other.artist == song.artist;
        neighbours.iter().any(|entry| same(&entry.song))
    };
    let known = |song: &Song| {
        let queued = entries.iter().any(|entry| entry.song.id == song.id);
        queued || history.iter().any(|played| played.id == song.id)
    };
    let lately = |song: &Song| {
        let last = song.played.as_deref().and_then(parse_day);
        last.is_some_and(|last| day - last < LATELY_DAYS)
    };

    let mut fit: Vec<(Song, Guest)> = songs
        .into_iter()
        .filter(|song| song.rating != UNWANTED_STARS)
        .filter(|song| !known(song) && !beside(song) && !lately(song))
        .map(|song| {
            let why = why(&song, day);
            (song, why)
        })
        .collect();
    let last = entries.iter().rev().find_map(|entry| entry.guest);
    let turns = match last.map(sort) {
        Some(Sort::Unheard) => [Sort::Proven, Sort::Unheard, Sort::Rest],
        _ => [Sort::Unheard, Sort::Proven, Sort::Rest],
    };
    let best = turns
        .iter()
        .find_map(|turn| fit.iter().position(|(_, why)| sort(*why) == *turn))?;

    Some(fit.swap_remove(best))
}
