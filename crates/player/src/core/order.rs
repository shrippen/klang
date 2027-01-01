//! The queue and what plays: jumping and going back.

use std::sync::Arc;
use std::time::Instant;

use super::ambience::BACK_S;
use super::begun::LOOKED_INTO_S;
use super::piece::ScenePart;
use super::{Before, Core, Edit, Home, Input, Kept, Lead, Owed, Pause, Pick, Queue, Want};
use crate::settings::Dj;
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
            scene @ (Input::Scene { .. } | Input::Ambience { .. } | Input::ToQueue { .. }) => {
                self.scenes(scene)
            }
            Input::Choose(songs) => self.choose(songs),
            Input::Edit(edit) => self.edit(edit),
            Input::Jump(key) => self.jump(key),
            Input::Skip => self.skip(),
            Input::Back { position_s } => self.back(position_s),
            Input::Paused => self.paused(),
            Input::Resumed => self.go_on(),
            Input::Restore(kept) => self.restore(kept),
            Input::Stop => self.stop(),
            station @ (Input::Live(..) | Input::LiveBack(..) | Input::LeaveLive) => {
                self.stations(station)
            }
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

    /// The person's choice of an internet radio, or of leaving it.
    fn stations(&mut self, input: Input) {
        match input {
            Input::Live(radio, origin) => self.tune_live(radio, origin),
            Input::LiveBack(radio, origin) => self.bring_back_air(radio, origin),
            Input::LeaveLive if matches!(self.want, Want::Live) => self.off_air(),
            _ => {}
        }
    }

    /// What a mode does with a scene of its own.
    fn scenes(&mut self, input: Input) {
        match input {
            // An empty scene plays nothing: the mode's ambience stays.
            Input::Scene { parts, .. } if parts.is_empty() && self.ambient().is_some() => {}
            Input::Scene { parts, fade_s } => {
                self.sing(parts.into_iter().map(ScenePart::from).collect(), fade_s)
            }
            Input::Ambience { mode, fade_s } => self.ambience(&mode, fade_s),
            Input::ToQueue { fade_s } => self.give_way(fade_s),
            _ => {}
        }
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
        self.beats.forget_blend();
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
    /// or played to its end with its last song anew. Under an ambience the waiting song comes
    /// back. Not over a mode's own scene, nor while something is on its way.
    fn go_on(&mut self) {
        self.paused = false;
        if matches!(self.want, Want::Live) {
            return self.resume_air();
        }
        let waits = self.queue.waits().is_some() || self.air.is_some();
        let back = self.ambient().is_some() && waits;
        // Asked for: whatever it was before the mode, it plays from now on. A silent queue stays
        // so if it is empty, or if it is the mode's own sound that goes on.
        let stays = self.parts_sound() || self.queue.entries().is_empty();
        if back || !stays || self.before != Some(Before::Silent) {
            self.before = self.before.map(|_| Before::Playing);
        }
        if back {
            self.retry_air();
            return self.give_way(BACK_S);
        }
        // A scene without a voice heard (empty, broken, still on its way) leaves the station
        // the music; voices that come take its place then.
        let scene = matches!(self.want, Want::Scene { .. });
        if scene && self.air.is_some() && !self.parts_sound() {
            return self.resume_air();
        }
        self.wake_queue();
    }

    /// The queue goes on if nothing is heard or on its way.
    fn wake_queue(&mut self) {
        if self.in_scene() || !self.done() {
            return;
        }
        if let Some(key) = self.queue.playing() {
            return self.call(key, Start::Cut, Pause::End);
        }
        if let Some(key) = self.queue.next().map(|entry| entry.key) {
            self.go(key, Start::Cut, Pause::End);
        }
    }

    /// What the queue plays once a scene is over: what the scene kept from playing, else the
    /// song that waits.
    fn due(&self) -> Option<u32> {
        match self.owed {
            Owed::Asked(key, _) => Some(key),
            Owed::Next(_) => self.queue.next().map(|entry| entry.key),
            Owed::Nothing => self.queue.waits().and(self.queue.playing()),
        }
    }

    /// What leaving the mode brings, decided here alone: `give_way` does it, `rests` tells it.
    ///
    /// ```text
    ///  asked for, or next after a song that ended ──▶ Comes
    ///  voices sound over a queue that waits       ──▶ Comes, unless it was silent before
    ///  what sounded broke, the queue waits        ──▶ the same
    ///  none of it                                 ──▶ Stays: the song playing, else silence
    /// ```
    pub(super) fn homeward(&self) -> Home {
        let owed = !matches!(self.owed, Owed::Nothing);
        // The scene has the music's place while it sounds, and after what of it sounded broke
        // (a part that ran out is no longer in `parts`).
        let displaced = self.parts_sound() || (self.lead.is_none() && !self.parts.is_empty());
        if !owed && (!displaced || self.before == Some(Before::Silent)) {
            return Home::Stays;
        }
        let Some(key) = self.due().filter(|key| self.queue.song(*key).is_some()) else {
            return Home::Stays;
        };

        let pause = match self.owed {
            Owed::Asked(_, pause) | Owed::Next(pause) => pause,
            Owed::Nothing => Pause::Keep,
        };
        Home::Comes { key, pause }
    }

    /// The mode's scene is over, what of it still loads never sounds, and what `homeward`
    /// says comes: voices that sound give way to it. A pause stays.
    pub(super) fn give_way(&mut self, fade_s: f32) {
        match self.want {
            // No mode to leave: only `LeaveLive` leaves a station.
            Want::Live => {}
            Want::Scene { .. } if self.air.is_some() => self.back_on_air(fade_s),
            Want::Scene { .. } => self.come_home(fade_s),
            Want::Nothing | Want::Single(_) => {}
        }
    }

    /// Over a queue, not a station.
    fn come_home(&mut self, fade_s: f32) {
        let home = self.homeward();
        let voices = self.parts_sound();
        // Nothing of the scene sounds: parts that broke end with it.
        if !voices {
            self.parts.clear();
        }
        let before = self.before.take();
        let owed = std::mem::replace(&mut self.owed, Owed::Nothing);
        let next = matches!(owed, Owed::Next(_));

        let coming = match home {
            Home::Comes { key, .. } => self.queue.song(key),
            Home::Stays => None,
        };
        // Into a song still to be fetched nothing blends: it may never come.
        if voices && coming.is_none_or(|song| self.fetches.path(&song.id).is_none()) {
            self.sing(Vec::new(), fade_s);
        }
        if let Home::Comes { key, pause } = home {
            if next {
                self.queue_mut().go(key);
            }
            let how = match voices {
                true => Start::Fade(f64::from(fade_s)),
                false => Start::Cut,
            };
            self.repause = before == Some(Before::Paused) && pause == Pause::Keep;
            return self.call(key, how, pause);
        }

        self.leave_scene();
        self.want = self
            .lead
            .as_ref()
            .map_or(Want::Nothing, |lead| Want::Single(lead.song.clone()));
        // The queue is at its end: what the chooser finds follows the song that ended.
        // It may take a while: another scene until then still owes it.
        self.skip = next;
        if let Owed::Next(pause) = owed {
            self.owed = owed;
            self.wake = pause == Pause::End;
            self.repause = before == Some(Before::Paused) && pause == Pause::Keep;
        }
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

    pub(super) fn bring_back(&mut self, mut kept: Kept) {
        if self.tuning.dj == Dj::Off {
            kept.drop_guests();
        }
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
        self.beats.forget_blend();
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
                self.owed = Owed::Next(Pause::Keep);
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
        self.owed = Owed::Next(Pause::Keep);
    }

    /// Nothing follows for now: the wish to go on is over, not a jump still on its way.
    pub(super) fn run_dry(&mut self) {
        self.skip = false;
        if matches!(self.owed, Owed::Next(_)) {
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
        if matches!(self.want, Want::Scene { .. } | Want::Live) {
            return;
        }
        // A song not begun yet has no position in the engine.
        let position_s = self.unbegun_s().unwrap_or(position_s);
        let begun = match &self.want {
            Want::Single(song) => self.leads(&song.id) && position_s > RESTART_S,
            _ => false,
        };
        match self.queue.previous().map(|entry| entry.key) {
            Some(key) if !begun => self.jump(key),
            _ if self.lead.is_some() => {
                self.sought(0.0);
                self.rewind = true;
            }
            _ => {}
        }
    }

    fn skip(&mut self) {
        if matches!(self.want, Want::Live) {
            return;
        }
        if self.hurry_mix() {
            return;
        }
        // Pressed again while it waits for its bar: at once.
        if !self.beats.settle() && self.skip_on_beat() {
            return;
        }
        self.wake = true;
        // A song lined up behind itself (repeat) is not what a skip goes to.
        let again = self.follows.is_some() && self.follows == self.queue.playing();
        if matches!(self.pick, Pick::Ready(_)) && !again {
            return self.take_next();
        }
        // Straight to the next entry: pressed again, it goes one further.
        if let Some((key, id)) = self
            .queue
            .next()
            .map(|entry| (entry.key, entry.song.id.clone()))
        {
            self.beats.blend_to(&id);
            return self.go(key, Start::Cut, Pause::End);
        }
        self.skip = true;
        self.owed = Owed::Next(Pause::End);
        // At the queue's end the copy of itself goes: the chooser's song comes at once.
        if again {
            self.drop_next();
            return self.ask_about(None);
        }
        if matches!(self.pick, Pick::None | Pick::Empty | Pick::Failed) {
            self.ask();
        }
    }

    fn edit(&mut self, edit: Edit) {
        self.keeping_skip(|core| {
            core.before_edit(&edit);
            core.queue_mut().edit(edit);
            core.recheck();
        });
    }

    /// Makes a `change`; a skip that waited for its bar and lost it by that (another song
    /// comes next, the bar will not come) goes on at once.
    pub(super) fn keeping_skip(&mut self, change: impl FnOnce(&mut Self)) {
        let waited = self.beats.waits();
        change(self);
        if waited && !self.beats.waits() {
            self.skip();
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
}
