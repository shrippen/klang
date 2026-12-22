//! The queue and what plays: jumping, going back, and keeping the picked next song true
//! when the queue changes under it.

use std::sync::Arc;
use std::time::Instant;

use super::begun::LOOKED_INTO_S;
use super::{
    Core, Edit, Effect, Entry, Input, Kept, Lead, Next, Owed, PICK_TRIES, Pause, Pick, Queue,
    Repeat, Want,
};
use crate::{Event, Song, Start};

/// Going back later than this into a song starts it over instead.
const RESTART_S: f64 = 3.0;

impl Core {
    /// Does what the person wants; any other input comes back.
    pub(super) fn person(&mut self, input: Input, now: Instant) -> Option<Input> {
        match input {
            Input::Start { song, how } => self.play_list(vec![song], 0, how, Pause::Keep),
            Input::List {
                songs,
                at,
                how,
                pause,
            } => self.play_list(songs, at, how, pause),
            Input::Scene { parts, fade_s } => self.sing(parts, fade_s),
            Input::ToQueue { fade_s } => self.give_way(fade_s),
            Input::Choose(songs) => self.choose(songs),
            Input::Edit(edit) => self.edit(edit),
            Input::Jump(key) => self.jump(key),
            Input::Skip => self.skip(),
            Input::Back { position_s } => self.back(position_s),
            Input::Paused => self.paused(),
            Input::Resumed => self.go_on(),
            Input::Restore(kept) => self.restore(kept),
            Input::Stop => self.stop(),
            other => {
                if let Some(fact) = self.own_queues(other, now) {
                    return Some(fact);
                }
            }
        }
        // The person chose anew: picks that failed before are forgotten.
        self.failed_picks = 0;
        self.aside.trim();
        None
    }

    pub(crate) fn queue(&self) -> Arc<Queue> {
        self.queue.clone()
    }

    /// A shared queue is copied first, so a reader sees a change by its new address.
    pub(super) fn queue_mut(&mut self) -> &mut Queue {
        Arc::make_mut(&mut self.queue)
    }

    /// A new queue, played from its entry `at` (the last one if there are fewer).
    pub(super) fn play_list(&mut self, songs: Vec<Song>, at: usize, how: Start, pause: Pause) {
        if songs.is_empty() {
            return;
        }
        self.lay_aside(LOOKED_INTO_S);
        self.queue_mut().replace(songs);
        let entries = self.queue.entries();
        let key = entries[at.min(entries.len() - 1)].key;
        self.go(key, how, pause);
    }

    /// The entry plays from its start as soon as its file is there.
    fn go(&mut self, key: u32, how: Start, pause: Pause) {
        self.queue_mut().go(key);
        self.call(key, how, pause);
    }

    /// The queue's current entry plays as soon as its file is there, from where it waits.
    pub(super) fn call(&mut self, key: u32, how: Start, pause: Pause) {
        let Some(song) = self.queue.song(key).cloned() else {
            return;
        };
        self.queue_mut().mark(key, false);
        self.fetches.forgive(&song.id);
        self.wake = pause == Pause::End;
        self.start(song, how);
    }

    /// A silent queue goes on: where it waits, with its first song if none was played yet,
    /// or played to its end with its last song anew. Not over a scene that has parts, nor while something is on its way.
    fn go_on(&mut self) {
        let scene = self.in_scene();
        if scene || !self.done() {
            return;
        }
        if let Some(key) = self.queue.playing() {
            return self.call(key, Start::Cut, Pause::End);
        }
        if let Some(key) = self.queue.next().map(|entry| entry.key) {
            self.go(key, Start::Cut, Pause::End);
        }
    }

    /// The mode's scene is over, what of it still loads never sounds. What it kept from
    /// playing comes now, else voices that sound give way to the queue's song where that
    /// waits. Without any of it, the song playing plays on, and silence stays. A pause
    /// stays too.
    fn give_way(&mut self, fade_s: f32) {
        if !matches!(self.want, Want::Scene { .. }) {
            return;
        }
        let voices = self.parts_sound();
        let owed = std::mem::replace(&mut self.owed, Owed::Nothing);
        let key = match owed {
            Owed::Asked(key, _) => Some(key),
            Owed::Next => self.queue.next().map(|entry| entry.key),
            Owed::Nothing if voices => self.queue.waits().and(self.queue.playing()),
            Owed::Nothing => None,
        };
        let song = key.and_then(|key| self.queue.song(key));
        // Into a song still to be fetched nothing blends: it may never come.
        if voices && song.is_none_or(|song| self.fetches.path(&song.id).is_none()) {
            self.sing(Vec::new(), fade_s);
        }
        if let Some(key) = key {
            if matches!(owed, Owed::Next) {
                self.queue_mut().go(key);
            }
            let how = match voices {
                true => Start::Fade(f64::from(fade_s)),
                false => Start::Cut,
            };
            let pause = match owed {
                Owed::Asked(_, pause) => pause,
                _ => Pause::Keep,
            };
            return self.call(key, how, pause);
        }

        self.leave_scene();
        self.want = self
            .lead
            .as_ref()
            .map_or(Want::Nothing, |lead| Want::Single(lead.song.clone()));
        // The queue is at its end: what the chooser finds follows the song that ended.
        // It may take a while: another scene until then still owes it.
        self.skip = matches!(owed, Owed::Next);
        self.owed = owed;
        if self.skip || self.lead.is_some() {
            self.ask();
        }
    }

    /// The queue of the last run, unless there is one already.
    fn restore(&mut self, kept: Kept) {
        if self.queue.entries().is_empty() {
            self.queue_mut().edit(Edit::Repeat(kept.repeat));
            self.bring_back(kept);
        }
    }

    pub(super) fn bring_back(&mut self, kept: Kept) {
        let counted = kept.counted;
        self.queue_mut().restore(kept);
        if counted {
            self.counted = self.queue.playing();
        }
    }

    pub(crate) fn kept(&self) -> Kept {
        let mut kept = self.queue.kept(self.position_s());
        kept.counted = match self.own_lead() {
            Some(lead) => self.recounted.contains(&lead.id),
            None => self.counted.is_some() && self.counted == self.queue.playing(),
        };
        // Never loaded or stopped before, its song still waits to be heard.
        if !self.unfinished() && self.queue.heard_out() {
            kept.went_silent();
        }
        kept
    }

    /// The second to keep: where the queue waits, or its song is.
    pub(crate) fn kept_s(&self) -> f64 {
        self.queue.waits().unwrap_or_else(|| self.position_s())
    }

    /// Where the queue's song is; 0 while it is still on its way.
    fn position_s(&self) -> f64 {
        self.own_lead().map_or(0.0, |lead| lead.position_s)
    }

    /// The lead, if it is the queue's current entry.
    pub(super) fn own_lead(&self) -> Option<&Lead> {
        let lead = self.lead.as_ref();
        lead.filter(|lead| lead.key.is_some() && lead.key == self.queue.playing())
    }

    /// The lead goes silent (a stop, a scene's parts, its file spoiled): its queue waits
    /// there. Called before the lead is dropped.
    pub(super) fn park(&mut self) {
        let Some(lead) = &self.lead else {
            return;
        };
        // Taken up and still on its way, it waits already, at its own second.
        if self.queue.waits().is_some() && lead.key != self.queue.playing() {
            return;
        }
        let position_s = self.position_s();
        self.queue_mut().wait(position_s);
    }

    fn jump(&mut self, key: u32) {
        self.go(key, Start::Cut, Pause::End);
    }

    /// The song failed or ran out without a successor in place: what follows comes now.
    pub(super) fn move_on(&mut self) {
        // The chooser goes by it, also when asked later.
        if let Some(old) = self.lead.take() {
            self.history.push(old.song);
        }
        // What the person asked for is on its way: it comes, not the chooser's.
        if self.coming() {
            if matches!(
                (&self.want, &self.owed),
                (Want::Scene { .. }, Owed::Nothing)
            ) {
                self.owed = Owed::Next;
            }
            return;
        }
        // Tapped before a scene that has nothing to play: the song tapped comes.
        if let Owed::Asked(key, pause) = self.owed
            && self.queue.song(key).is_some()
        {
            return self.call(key, Start::Cut, pause);
        }
        match self.pick {
            Pick::Ready(_) => return self.take_next(),
            Pick::Asking(_) => self.skip = true,
            Pick::Empty => return,
            Pick::None | Pick::Failed => {
                self.failed_picks = 0;
                self.skip = true;
                self.ask();
            }
        }
        // A scene that comes before what follows is there takes its place meanwhile.
        self.owed = Owed::Next;
    }

    /// Nothing follows for now: the wish to go on is over, not a jump still on its way.
    pub(super) fn run_dry(&mut self) {
        self.skip = false;
        if matches!(self.owed, Owed::Next) {
            self.owed = Owed::Nothing;
        }
        self.wake &= matches!(self.want, Want::Single(_)) && self.coming();
        if self.done() {
            self.emit(Event::Idle);
        }
    }

    /// The song before this one; well into a song, or with none before, this one anew.
    /// A song still on its way counts as not begun.
    fn back(&mut self, position_s: f64) {
        if matches!(self.want, Want::Scene { .. }) {
            return;
        }
        let begun = match &self.want {
            Want::Single(song) => self.leads(&song.id) && position_s > RESTART_S,
            _ => false,
        };
        match self.queue.previous().map(|entry| entry.key) {
            Some(key) if !begun => self.jump(key),
            _ if self.lead.is_some() => self.effects.push(Effect::Seek(0.0)),
            _ => {}
        }
    }

    fn skip(&mut self) {
        self.wake = true;
        // A song lined up behind itself (repeat) is not what a skip goes to.
        let again = self.follows.is_some() && self.follows == self.queue.playing();
        if matches!(self.pick, Pick::Ready(_)) && !again {
            return self.take_next();
        }
        // Straight to the next entry: pressed again, it goes one further.
        if let Some(key) = self.queue.next().map(|entry| entry.key) {
            return self.jump(key);
        }
        self.skip = true;
        self.owed = Owed::Next;
        // At the queue's end the copy of itself goes: the chooser's song comes at once.
        if again {
            self.drop_next();
            return self.ask_about(None);
        }
        if matches!(self.pick, Pick::None | Pick::Empty | Pick::Failed) {
            self.ask();
        }
    }

    /// Asks what follows: the queue's entry `queued` (key, song), or the chooser's song.
    pub(super) fn ask_about(&mut self, queued: Option<(u32, Song)>) {
        self.asks += 1;
        self.pick = Pick::Asking(self.asks);
        let current = self.lead.as_ref().map(|lead| lead.song.clone());
        self.follows = queued.as_ref().map(|(key, _)| *key);
        self.effects.push(Effect::Ask {
            ask: self.asks,
            queued: queued.map(|(_, song)| song),
            current,
            history: self.history.clone(),
        });
    }

    fn edit(&mut self, edit: Edit) {
        self.queue_mut().edit(edit);
        self.recheck();
    }

    /// The queue changed: if another entry comes next now, the song picked before makes
    /// way for it.
    /// The entry to line up behind the song playing: the song itself with repeat one,
    /// except while the person skips, who wants what really comes next.
    pub(super) fn lined_up(&self) -> Option<&Entry> {
        match self.skip {
            true => self.queue.next(),
            false => self.queue.after(),
        }
    }

    pub(super) fn recheck(&mut self) {
        let next = self.lined_up().map(|entry| entry.key);
        if next == self.follows || matches!(self.pick, Pick::None) {
            return;
        }
        self.drop_next();
        if self.lead.is_some() || self.skip {
            self.ask();
        }
    }

    /// What follows begins: it is the queue's entry playing now. The chooser's song was
    /// not in the queue and joins it.
    pub(super) fn advance(&mut self, next: &Next) {
        self.owed = Owed::Nothing;
        match self.follows.take() {
            Some(key) => self.queue_mut().go(key),
            None => self.queue_mut().go_new(next.song.clone()),
        }
    }

    /// `song` could not be fetched or played. Only the queue's current entry is marked: the
    /// song before may fail while the one asked for is still on its way.
    pub(super) fn spoil(&mut self, song: &Song) {
        let Some(key) = self.queue.playing() else {
            return;
        };
        if self.queue.song(key).is_some_and(|at| at.id == song.id) {
            self.queue_mut().mark(key, true);
        }
    }

    /// What follows could not be fetched: reported. An entry of the queue is passed over
    /// for the one after it; the chooser is asked anew only while nothing plays. Both a
    /// few times, then once more when the lead ends.
    pub(super) fn pick_failed(&mut self, ask: u64, song: Song, why: String) {
        self.emit(Event::Failed { song, why });
        if !matches!(self.pick, Pick::Asking(asked) if asked == ask) {
            return;
        }
        let queued = self.follows.take();
        // The copy of the song playing failed: the repeat ends, the song is fine.
        if queued.is_some() && queued == self.queue.playing() {
            self.queue_mut().edit(Edit::Repeat(Repeat::Off));
            return self.ask();
        }
        if let Some(key) = queued {
            self.queue_mut().mark(key, true);
        }
        let again = queued.is_some() || self.lead.is_none();
        if again && self.failed_picks < PICK_TRIES {
            self.failed_picks += 1;
            return self.ask();
        }
        self.pick = Pick::Failed;
        self.run_dry();
    }
}
