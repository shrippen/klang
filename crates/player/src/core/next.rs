//! What comes after the lead: asked for, picked, joined to the scene, dropped.

use std::time::Instant;

use klang_dsp::Plan;
use klang_engine::{Begin, Ramp, Side, Source};

use super::{
    Core, Edit, Effect, Entry, GAPLESS_FADE_S, Input, Next, Onset, Owed, PICK_TRIES, PLAN_MARGIN_S,
    Pick, Piece, Repeat, Want,
};
use crate::mixer::{Made, Transition};
use crate::{Event, Song, Start};

impl Core {
    /// What follows is asked for as a complete file (no handle, whatever the song playing
    /// now has): a smart mix enters it somewhere inside, and a start point above 0 would
    /// wait for the whole download.
    pub(super) fn ask(&mut self) {
        let queued = self.lined_up().map(|entry| (entry.key, entry.song.clone()));
        self.ask_about(queued);
    }

    /// Asks what follows: the queue's entry `queued` (key, song), or the chooser's song.
    pub(super) fn ask_about(&mut self, queued: Option<(u32, Song)>) {
        self.asks += 1;
        self.pick = Pick::Asking(self.asks);
        let current = self.lead.as_ref().map(|lead| lead.song.clone());
        let lead = self.lead.as_ref();
        self.asked_for = lead.map(|lead| (lead.key, lead.song.id.clone()));
        self.follows = queued.as_ref().map(|(key, _)| *key);
        self.effects.push(Effect::Ask {
            ask: self.asks,
            queued: queued.map(|(_, song)| song),
            current,
            history: self.history.clone(),
        });
    }

    /// The entry to line up behind the song playing: the song itself with repeat one,
    /// except while the person skips, who wants what really comes next.
    pub(super) fn lined_up(&self) -> Option<&Entry> {
        match self.skip {
            true => self.queue.next(),
            false => self.queue.after(),
        }
    }

    /// The queue changed: if another entry comes next now, the song picked before makes
    /// way for it.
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

    /// Whether the song playing was brought, not lined up by hand (`Queue::brought`).
    pub(crate) fn brought(&self) -> bool {
        self.queue.brought()
    }

    /// What follows could not be fetched: reported. An entry of the queue is passed over
    /// for the one after it; the chooser is asked anew only while nothing plays. Both a
    /// few times, then once more when the lead ends.
    fn pick_failed(&mut self, ask: u64, song: Song, why: String) {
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

    pub(super) fn picked(&mut self, mut next: Next, now: Instant) {
        self.fetches
            .arrived_at(next.song.id.clone(), next.path.clone(), None, now);
        let current = match &self.pick {
            Pick::Asking(ask) => *ask == next.ask,
            // The plan after the quick crossfade, for the same pick.
            Pick::Ready(ready) => ready.ask == next.ask && ready.song.id == next.song.id,
            Pick::None | Pick::Empty | Pick::Failed => false,
        };
        if !current {
            return;
        }
        // Planned while the skip waits for its bar: how the song would have come.
        let waiting = matches!(&self.pick, Pick::Ready(ready)
            if self.beats.set_aside(&ready.id, &next.transition, &next.made));
        if waiting {
            return;
        }
        let back_s = self.lead.as_ref().and_then(|lead| self.back_at(&lead.id));
        settle(
            &mut next,
            self.rendered_s(),
            back_s,
            self.tuning.crossfade_s,
        );
        self.failed_picks = 0;
        next.id = match &self.pick {
            Pick::Ready(ready) => ready.id.clone(),
            _ => self.name(&next.song),
        };
        self.emit(Event::Next(next.song.clone(), next.made.clone()));
        self.pick = Pick::Ready(next);

        if std::mem::take(&mut self.skip) {
            return self.take_next();
        }
        if self
            .lead
            .as_ref()
            .is_some_and(|lead| lead.onset == Onset::Begun)
        {
            self.queue_next();
        }
    }

    /// What the job that picks tells besides its pick.
    pub(super) fn pick_fact(&mut self, fact: Input) {
        match fact {
            Input::PickFailed { ask, song, why } => self.pick_failed(ask, song, why),
            Input::Beats(found) => self.found(found),
            Input::NothingMore { ask } => self.nothing_more(ask),
            Input::AlbumPair { first, then } => {
                self.pairs.insert((first, then));
            }
            _ => {}
        }
    }

    fn nothing_more(&mut self, ask: u64) {
        if !matches!(self.pick, Pick::Asking(asked) if asked == ask) {
            return;
        }
        self.pick = Pick::Empty;
        self.run_dry();
    }

    /// What follows becomes the lead now: cut in, or over the voices as its transition says.
    pub(super) fn take_next(&mut self) {
        let Pick::Ready(next) = std::mem::replace(&mut self.pick, Pick::None) else {
            return;
        };
        let voices = self.parts_sound();
        self.how = match (&next.transition, voices) {
            (_, false) => Start::Cut,
            (Transition::Crossfade(seconds), true) => Start::Fade(*seconds),
            (Transition::Plan(plan) | Transition::OnBeat(plan, _), true) => {
                Start::Fade(plan.length)
            }
            (Transition::Gapless, true) => Start::Fade(GAPLESS_FADE_S),
        };
        // Over a song heard alone, only a skip comes here: it blends instead.
        if !voices {
            self.beats.blend_to(&next.song.id);
        }
        self.advance(&next);
        self.drop_next();
        self.want = Want::Single(next.song.clone());
        self.place(next.song, next.path);
    }

    /// Puts what follows into the scene after the lead, as its transition says. A plan
    /// whose start has (nearly) passed becomes a crossfade.
    pub(super) fn queue_next(&mut self) {
        // Nothing joins behind a lead that makes way: it could overtake the song coming.
        if self.ends_here() || self.making_way() {
            return;
        }
        let back_s = self.lead.as_ref().and_then(|lead| self.back_at(&lead.id));
        let rendered_s = self.rendered_s();
        let (Some(lead), Pick::Ready(next)) = (self.lead.as_ref(), &mut self.pick) else {
            return;
        };
        // A mix onto the next bar starts sooner than a planned one may.
        if !self.beats.holds(&next.id) {
            settle(next, rendered_s, back_s, self.tuning.crossfade_s);
        }
        let (lead_id, next_id) = (lead.id.clone(), next.id.clone());
        let (begin, plan, start_s) = next.transition.follow(&lead_id);
        let back = match next.transition {
            Transition::OnBeat(_, back) => back,
            _ => None,
        };
        let (song, path) = (next.song.clone(), next.path.clone());
        let mut source = self.source(&next_id, &Piece::Song(song.clone()), &path);
        source.begin = begin;
        source.start_s = start_s;
        source.way_back = back;
        source.pitch_back = plan.as_ref().and_then(|plan| plan.pitch);
        if self.comes_otherwise(&source, plan.as_ref()) {
            source.id = self.renew_next(&song);
        }
        let next_id = source.id.clone();
        // It comes in there: what lies before is not heard.
        self.begun.insert(next_id.clone(), start_s);

        self.scene.retain(|source| source.id != next_id);
        let mut lead = self.scene.iter_mut().find(|source| source.id == lead_id);
        // The way out of a transition planned before.
        if let Some(lead) = &mut lead {
            lead.ramps.retain(|ramp| ramp.side == Side::Incoming);
        }
        if let Some(plan) = plan {
            let ramp = |side| Ramp {
                plan: plan.clone(),
                side,
                clock: next_id.clone(),
            };
            source.ramps.push(ramp(Side::Incoming));
            if let Some(lead) = lead {
                lead.ramps.push(ramp(Side::Outgoing));
            }
        }
        self.scene.push(source);
        self.dirty = true;
    }

    /// Whether the scene has `source` coming in another way: its begin, its start, its
    /// way back or the plan along which it comes in.
    fn comes_otherwise(&self, source: &Source, plan: Option<&Plan>) -> bool {
        let queued = self.scene.iter().find(|queued| queued.id == source.id);
        queued.is_some_and(|queued| {
            let mut ramps = queued.ramps.iter();
            let had = ramps.find(|ramp| ramp.side == Side::Incoming);
            queued.begin != source.begin
                || queued.start_s != source.start_s
                || queued.way_back != source.way_back
                || had.map(|ramp| &ramp.plan) != plan
        })
    }

    /// One id stands for one way in: what follows gets a new one, under its `song`. The
    /// engine may have begun the old source without the core knowing yet, and curves
    /// changed under a sounding source never run: both songs at full level. A source with
    /// another id is another one; the engine drops the old.
    fn renew_next(&mut self, song: &Song) -> String {
        let id = self.name(song);
        if let Pick::Ready(next) = &mut self.pick {
            let old = std::mem::replace(&mut next.id, id.clone());
            self.scene.retain(|source| source.id != old);
            self.beats.renamed(&old, &id);
        }
        id
    }

    /// Takes what follows out of the scene; the pick itself is dropped too.
    pub(super) fn drop_next(&mut self) {
        if let Pick::Ready(next) = &self.pick {
            let id = next.id.clone();
            self.scene.retain(|source| source.id != id);
            self.begun.remove(&id);
            for source in &mut self.scene {
                source.ramps.retain(|ramp| ramp.clock != id);
            }
            self.dirty = true;
        }
        self.pick = Pick::None;
        self.beats.settle();
    }
}

/// A plan starting before `rendered_s` of the lead plus a margin becomes a crossfade of
/// `crossfade_s`; so does one starting before `back_s`, where the lead's tempo is its own
/// again: planned for that tempo, it would lie off the beat.
fn settle(next: &mut Next, rendered_s: f64, back_s: Option<f64>, crossfade_s: f64) {
    let Transition::Plan(plan) = &next.transition else {
        return;
    };
    let why = if plan.start < rendered_s + PLAN_MARGIN_S {
        "the mix point had passed"
    } else if back_s.is_some_and(|back| plan.start < back) {
        "the tempo or pitch was still gliding back"
    } else {
        return;
    };
    next.transition = Transition::Crossfade(crossfade_s);
    next.made = Made::Crossfade { why: why.into() };
}

/// Whether `source` has not begun yet when placed: it waits for another.
pub(super) fn waiting(source: &Source) -> bool {
    !matches!(source.begin, Begin::Now)
}

/// Whether `source` waits for `id` to begin.
pub(super) fn waits_on(source: &Source, id: &str) -> bool {
    match &source.begin {
        Begin::Now => false,
        Begin::At { source, .. } | Begin::BeforeEnd { source, .. } | Begin::AfterEnd(source) => {
            source == id
        }
    }
}
