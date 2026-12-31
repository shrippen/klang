//! Queues the person put on and left before their end: each waits with its place until it is
//! taken up again.
//!
//! ```text
//!   put on B over A at 3:12  ──▶  [A 3:12]            newest first, A under "Weiterhören"
//!   take up A, B at 0:40     ──▶  [B 0:40]            A plays on, B waits in its place
//! ```
//! A mode's queues are not kept: only what the person put on.

use std::sync::Arc;
use std::time::Instant;

use klang_navidrome::Song;

use super::queue::{By, Guests};
use super::undo::Undo;
use super::{Core, Input, Kept, Owed, Pause, Want};
use crate::Start;
use crate::settings::Dj;

/// More than this and the oldest is dropped.
const MOST: usize = 5;
/// Heard less of its first song, a queue was only looked into.
pub(super) const LOOKED_INTO_S: f64 = 30.0;

/// A queue laid aside.
#[derive(Debug, Clone, PartialEq)]
pub struct Begun {
    pub id: u32,
    kept: Kept,
    /// The source its song still sounds under, until that is cut off.
    source: Option<String>,
}

/// What a queue laid aside is, for its name.
#[derive(Debug, Clone, PartialEq)]
pub enum What<'a> {
    Album(&'a Song),
    /// Songs that sound alike, after this one ended.
    Radio(&'a Song),
    /// Songs of several albums; how many.
    Songs(usize),
}

impl Begun {
    pub fn what(&self) -> What<'_> {
        self.kept.what()
    }

    /// The song it waits at.
    pub fn song(&self) -> Option<&Song> {
        self.kept.songs.get(self.kept.at?)
    }

    pub fn position_s(&self) -> f64 {
        self.kept.position_s
    }

    /// The device it was saved on, if it came from the server.
    pub fn device(&self) -> Option<&str> {
        self.kept.from.as_deref()
    }

    /// When that device saved it, in Unix seconds.
    pub fn saved_at(&self) -> Option<i64> {
        self.kept.changed
    }

    /// What to write for the next run.
    pub(crate) fn kept(&self) -> &Kept {
        &self.kept
    }
}

impl Kept {
    pub(super) fn what(&self) -> What<'_> {
        let own = self.own();
        let beyond = self.at.is_some_and(|at| self.alike.contains(&at));
        match own[..] {
            [.., last] if beyond || own.len() == 1 => What::Radio(last),
            [first, ..] if one_album(&own) => What::Album(first),
            _ => What::Songs(own.len()),
        }
    }
}

fn one_album(songs: &[&Song]) -> bool {
    let album = &songs[0].album_id;
    !album.is_empty() && songs.iter().all(|song| &song.album_id == album)
}

/// All of them, newest first.
#[derive(Debug, Default)]
pub(super) struct Aside {
    /// A change makes a new one (`Arc::ptr_eq`).
    list: Arc<Vec<Begun>>,
    last_id: u32,
    /// The queue the last put on replaced, until when it may come back.
    pub(super) undo: Option<(Arc<Undo>, Instant)>,
}

impl Aside {
    /// Takes the guests to come out of every queue laid aside, also the one an undo holds.
    pub(super) fn drop_guests(&mut self) {
        for begun in Arc::make_mut(&mut self.list) {
            begun.kept.drop_guests();
        }
        if let Some((undo, _)) = &mut self.undo {
            Arc::make_mut(undo).kept.drop_guests();
        }
    }

    /// `kept` goes to the front, in place of the same songs laid aside before; those of
    /// this device and of another keep their own places.
    fn lay(&mut self, kept: Kept, source: Option<String>) {
        let replaced = |begun: &Begun| {
            begun.kept.same(&kept) && begun.kept.from.is_some() == kept.from.is_some()
        };
        if self.list.iter().any(replaced) {
            Arc::make_mut(&mut self.list).retain(|begun| !replaced(begun));
        }
        self.last_id += 1;
        let id = self.last_id;
        let list = Arc::make_mut(&mut self.list);
        list.insert(0, Begun { id, kept, source });
    }

    /// The queue from the server: the only one of another device.
    fn offer(&mut self, mut kept: Kept) {
        // Taken up it is the person's own: left again, it is laid aside too.
        kept.by = By::Person;
        if self.list.iter().any(|begun| begun.kept.from.is_some()) {
            Arc::make_mut(&mut self.list).retain(|begun| begun.kept.from.is_none());
        }
        self.lay(kept, None);
    }

    /// This source counted as played: the queue whose song it is need not count it again.
    pub(super) fn count(&mut self, source: &str) {
        let of = |begun: &Begun| begun.source.as_deref() == Some(source);
        if let Some(index) = self.list.iter().position(of) {
            Arc::make_mut(&mut self.list)[index].kept.counted = true;
        }
        // The queue an undo would bring back holds the same song.
        let undo = self.undo.as_mut().map(|(undo, _)| undo);
        if let Some(undo) = undo.filter(|undo| undo.source.as_deref() == Some(source)) {
            Arc::make_mut(undo).kept.counted = true;
        }
    }

    /// Only once a command is done: putting the same songs on again lays aside and drops.
    /// The one from another device comes on top of the most kept.
    pub(super) fn trim(&mut self) {
        let own = self.list.iter().filter(|begun| begun.kept.from.is_none());
        if own.count() <= MOST {
            return;
        }
        let mut kept = 0;
        Arc::make_mut(&mut self.list).retain(|begun| {
            kept += usize::from(begun.kept.from.is_none());
            begun.kept.from.is_some() || kept <= MOST
        });
    }

    /// The same songs put on again: the old place is of no more use.
    pub(super) fn drop_same(&mut self, kept: &Kept) {
        if self.list.iter().any(|begun| begun.kept.same(kept)) {
            Arc::make_mut(&mut self.list).retain(|begun| !begun.kept.same(kept));
        }
    }

    fn take(&mut self, id: u32) -> Option<Begun> {
        let index = self.list.iter().position(|begun| begun.id == id)?;
        Some(Arc::make_mut(&mut self.list).remove(index))
    }
}

impl Core {
    pub(crate) fn begun(&self) -> Arc<Vec<Begun>> {
        self.aside.list.clone()
    }

    /// What the person does with queues of their own; any other input comes back.
    pub(super) fn own_queues(&mut self, input: Input, now: Instant) -> Option<Input> {
        match input {
            Input::PutOn { songs, at, guests } => self.put_on(songs, at, guests, now),
            Input::Undo => self.undo(now),
            Input::TakeUp(id) => self.take_up(id),
            Input::Forget(id) => self.forget(id),
            Input::LayAside(kept) => self.lay_all(kept),
            Input::FromServer(kept) => self.aside.offer(kept),
            other => return Some(other),
        }
        None
    }

    /// Those of the last run, newest first.
    fn lay_all(&mut self, kept: Vec<Kept>) {
        // A file changed by hand may name no song to wait at.
        let whole = |one: &Kept| one.at.is_some_and(|at| at < one.songs.len());
        for mut one in kept.into_iter().rev().filter(whole) {
            if self.tuning.dj == Dj::Off {
                one.drop_guests();
            }
            self.aside.lay(one, None);
        }
    }

    /// The person puts on `songs`, played from the one at `at`, also out of a pause.
    fn put_on(&mut self, songs: Vec<Song>, at: usize, guests: Guests, now: Instant) {
        if songs.is_empty() {
            return;
        }
        let replaced = self.kept();
        let source = self.own_lead().map(|lead| lead.id.clone());
        self.play_list(songs, at, Start::Cut, Pause::End);
        self.replaced_by_put_on(replaced, source, now);
        self.queue_mut().own(guests);
        let kept = self.kept();
        self.aside.drop_same(&kept);
    }

    /// Before other songs take the place of these; only if heard for `least_s`.
    pub(super) fn lay_aside(&mut self, least_s: f64) {
        let kept = self.kept();
        if !kept.begun(least_s) {
            return;
        }
        let source = self.own_lead().map(|lead| lead.id.clone());
        self.aside.lay(kept, source);
    }

    /// The queue plays, waits, or goes on as soon as its next song is there.
    pub(super) fn unfinished(&self) -> bool {
        let called = matches!(self.want, Want::Single(_)) && self.coming();
        let goes_on = self.skip || !matches!(self.owed, Owed::Nothing) || self.air_owes();
        self.queue.waits().is_some() || self.lead.is_some() || called || goes_on
    }

    /// A queue laid aside plays on where it was, also out of a pause; the one now waits
    /// in its place.
    fn take_up(&mut self, id: u32) {
        let Some(begun) = self.aside.take(id) else {
            return;
        };
        self.aside.undo = None;
        self.lay_aside(LOOKED_INTO_S);
        let kept = self.again(begun.kept, begun.source.as_ref());
        self.bring_back(kept);
        if let Some(key) = self.queue.playing() {
            self.call(key, Start::Cut, Pause::End);
        }
    }

    /// `kept` as it comes back. Its song may sound still under `source`, the one to follow
    /// it not being there yet: then it goes on from where the engine has rendered it to
    /// (what is under way is heard out, not repeated; not back to where it was replaced) and counts as played if it reached that meanwhile.
    pub(super) fn again(&self, kept: Kept, source: Option<&String>) -> Kept {
        let lead = self.lead.as_ref();
        let Some(lead) = lead.filter(|lead| source == Some(&lead.id)) else {
            return kept;
        };
        Kept {
            counted: kept.counted || self.counts(&lead.id, &lead.song),
            position_s: self.rendered_s(),
            ..kept
        }
    }

    fn forget(&mut self, id: u32) {
        self.aside.take(id);
    }
}
