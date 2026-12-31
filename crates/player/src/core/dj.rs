//! The DJ: guests between the person's own songs.
//!
//! ```text
//!   playing a, own b, own c      a ──▶ like b? ──▶ the runner asks the servers
//!   often: every second song     a b G c …          one guest, behind the next own song
//! ```
//! One guest ahead at a time; which of the servers' songs it is, is decided here.

mod modes;

use std::collections::HashSet;

use klang_navidrome::Song;

use super::{Core, Edit, Effect, Entry, Guest, Guests, Input, Queue, Repeat, Want};
use crate::settings::{Dj, DjMode};
use modes::Beside;
pub(crate) use modes::{Ask, Take};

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

/// What no mode brings, as the queue stood when it was asked for.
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
}

/// What the DJ of `mode` asks the servers for: songs to follow `like` and go before `after`.
#[derive(Debug, Clone)]
pub(crate) struct Wish {
    pub(crate) mode: DjMode,
    pub(crate) like: Song,
    pub(crate) after: Song,
    pub(crate) taste: Taste,
}

impl Wish {
    pub(crate) fn ask(&self) -> Ask {
        (modes::of(self.mode).ask)(self)
    }

    pub(crate) fn pick(&self) -> Take {
        modes::of(self.mode).pick
    }

    /// Songs one visit brings.
    pub(crate) fn block(&self) -> usize {
        modes::of(self.mode).block
    }

    /// Whether `songs` already give a whole visit, by the rules the guests are chosen by.
    pub(crate) fn filled(&self, songs: &[Song], day: i64) -> bool {
        let fit = fitting(songs.to_vec(), day, self);
        run_of(fit, self.block()).len() >= self.block()
    }

    pub(crate) fn knows(&self, id: &str) -> bool {
        self.taste.known.contains(id)
    }

    /// Why `song` may be a guest on `day` (days since 1970); none if it may not.
    pub(crate) fn why(&self, song: &Song, day: i64) -> Option<Guest> {
        let mode = modes::of(self.mode);
        let beside = mode.beside == Beside::Differs
            && !song.artist.is_empty()
            && self.taste.beside.contains(&song.artist);
        if song.rating == UNWANTED_STARS || self.knows(&song.id) || beside {
            return None;
        }

        (mode.why)(self, song, day)
    }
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
        let wish = self.wish(&host.song, &after.song);
        self.effects.push(Effect::Company {
            ask: self.asks,
            wish,
        });
    }

    /// What is wished for between `host` and `after`, as the queue stands.
    fn wish(&self, host: &Song, after: &Song) -> Wish {
        Wish {
            mode: self.tuning.dj_mode,
            like: host.clone(),
            after: after.clone(),
            taste: self.taste(host, after),
        }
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
        let wish = self.wish(&host.song, &after.song);
        let guests = choose(songs, day, &wish, &self.queue);
        if guests.is_empty() {
            return;
        }

        self.queue_mut().invite(host.key, guests);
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

    /// The level or the mode changed: ask anew. With the DJ off or of another mode the
    /// guests to come leave.
    pub(super) fn booth_changed(&mut self, was: DjMode) {
        self.booth = Booth::default();
        if self.tuning.dj != Dj::Off && self.tuning.dj_mode == was {
            return;
        }
        self.keeping_skip(|core| {
            core.queue_mut().drop_guests();
            core.aside.drop_guests();
            core.recheck();
        });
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

/// Heard never or not for long.
fn unheard(why: Guest) -> bool {
    matches!(why, Guest::NeverHeard | Guest::LongAgo)
}

/// Those of `songs` that may be guests, and why.
fn fitting(songs: Vec<Song>, day: i64, wish: &Wish) -> Vec<(Song, Guest)> {
    songs
        .into_iter()
        .filter_map(|song| wish.why(&song, day).map(|why| (song, why)))
        .collect()
}

/// The guests of the servers' songs, as the mode of `wish` picks them.
fn choose(songs: Vec<Song>, day: i64, wish: &Wish, queue: &Queue) -> Vec<(Song, Guest)> {
    let mut fit = fitting(songs, day, wish);
    if fit.is_empty() {
        return fit;
    }

    let at = match wish.pick() {
        Take::First => return run_of(fit, wish.block()),
        Take::Middle => fit.len() / 2,
        Take::Turns => {
            let last = queue.entries().iter().rev().find_map(|entry| entry.guest);
            let turn = !last.is_some_and(unheard);
            let due = fit.iter().position(|(_, why)| unheard(*why) == turn);
            due.unwrap_or(0)
        }
    };
    vec![fit.swap_remove(at)]
}

/// Up to `count` of `fit` in order, no song twice and no artist twice in a row.
fn run_of(fit: Vec<(Song, Guest)>, count: usize) -> Vec<(Song, Guest)> {
    let mut run: Vec<(Song, Guest)> = Vec::new();
    for (song, why) in fit {
        let again = run.iter().any(|(one, _)| one.id == song.id);
        let same = count > 1
            && !song.artist.is_empty()
            && run.last().is_some_and(|(one, _)| one.artist == song.artist);
        if again || same {
            continue;
        }

        run.push((song, why));
        if run.len() == count {
            break;
        }
    }
    run
}
