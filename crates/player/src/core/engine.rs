//! What the engine reports: a source began, ended, failed, or nothing sounds any more.

use std::time::Instant;

use klang_engine::{Begin, Ending, Event as EngineEvent, Loss, Ramp, Side, Source};
use klang_navidrome::{Scrobble, Song};

use super::next::{waiting, waits_on};
use super::{Core, Effect, Input, LOST_AGAIN, Lead, Onset, Outlet, Pick, Piece, TICK, Tempo, Want};
use crate::Event;
use crate::fetches::Unplayable;

/// A song counts as played after this much of it (Last.fm's rule: half, or 4 minutes).
const PLAYED_SHARE: f64 = 0.5;
const PLAYED_MAX_S: f64 = 240.0;

/// Losses of the output, and what may be asked for after the next.
#[derive(Default)]
pub(super) struct Losses {
    lost: bool,
    /// Since when an output is open again after the last loss.
    back: Option<Instant>,
    /// Losses in a row before the last.
    count: u32,
    /// Another program asked for the card: it has it until the person asks again.
    given_up: bool,
}

impl Losses {
    pub(super) fn opened(&mut self, now: Instant) {
        self.back = Some(now);
    }

    /// Whether the output is gone and none has opened since: nothing is rendered.
    pub(super) fn deaf(&self) -> bool {
        self.lost && self.back.is_none()
    }

    /// Opened anew: the chosen device, then the default one (a card just pulled out may still
    /// be listed), then no more. In a row are losses with no output open in between, or one
    /// that held less than [`LOST_AGAIN`]. A card given up is not asked for.
    fn next(&mut self, cause: Loss, now: Instant) -> Option<Outlet> {
        let held = |back: Instant| now.duration_since(back) >= LOST_AGAIN;
        let again = self.lost && !self.back.is_some_and(held);
        self.count = match cause {
            Loss::TakenBack => 1,
            Loss::Gone if again => self.count + 1,
            Loss::Gone => 0,
        };
        self.given_up |= cause == Loss::TakenBack;
        self.lost = true;
        self.back = None;

        match self.count {
            0 if !self.given_up => Some(Outlet::Chosen),
            0 | 1 => Some(Outlet::Default),
            _ => None,
        }
    }
}

impl Core {
    pub(super) fn engine(&mut self, event: EngineEvent, now: Instant) {
        match event {
            EngineEvent::Started { id } => self.started(&id),
            EngineEvent::Mixing { from, to, from_s } => {
                self.mix_began = Some((to.clone(), from_s));
                // The one going out is heard up to here, told that far or not yet.
                self.heard_to(&from, from_s);
                if let (Some(from), Some(to)) = (self.song(&from), self.song(&to)) {
                    self.emit(Event::Mixing { from, to });
                }
            }
            EngineEvent::Ended { id } => self.ended(&id),
            EngineEvent::Failed { id, why } => self.failed(&id, why, now),
            EngineEvent::Idle => {
                if self.done() {
                    self.emit(Event::Idle);
                }
            }
            EngineEvent::DeviceLost { why, cause } => {
                self.emit(Event::Trouble(format!("audio device: {why}")));
                self.lost(cause, now);
            }
            EngineEvent::OutputFailed { why, .. } => {
                self.emit(Event::Trouble(format!(
                    "the chosen output did not open: {why}"
                )));
            }
        }
    }

    /// The output is gone: opened anew as [`Losses::next`] says.
    fn lost(&mut self, cause: Loss, now: Instant) {
        if let Some(outlet) = self.losses.next(cause, now) {
            self.effects.push(Effect::Output(outlet));
        }
        // No bar comes without an output.
        self.keeping_skip(|core| {
            core.beats.settle();
        });
    }

    /// Whether an output opened since the last loss.
    #[cfg(all(test, feature = "demo"))]
    pub(crate) fn output_back(&self) -> bool {
        self.losses.back.is_some()
    }

    /// The outlet to play through where nothing new is asked for.
    pub(crate) fn outlet(&self) -> Outlet {
        match self.losses.given_up {
            true => Outlet::Default,
            false => Outlet::Chosen,
        }
    }

    fn started(&mut self, id: &str) {
        // It sounds now: no longer waiting for the song it followed.
        if let Some(source) = self.scene.iter_mut().find(|source| source.id == id) {
            source.begin = Begin::Now;
        }
        if matches!(&self.pick, Pick::Ready(next) if next.id == id) {
            self.take_over();
        }
        let Some(lead) = self.lead.as_mut().filter(|lead| lead.id == id) else {
            return;
        };
        lead.onset = Onset::Begun;
        let song = lead.song.clone();
        self.effects
            .push(Effect::Scrobble(song.clone(), Scrobble::NowPlaying));
        self.emit(Event::Playing(song));
        match self.pick {
            // Kept while the song was fetched again: it follows as before.
            Pick::Ready(_) => self.queue_next(),
            Pick::Asking(_) | Pick::Empty | Pick::Failed => {}
            Pick::None => self.ask(),
        }
    }

    /// What follows is the lead from now on, not begun yet.
    fn take_over(&mut self) {
        self.note_mixed();
        let skipped = self.beats.settle();
        let Pick::Ready(next) = std::mem::replace(&mut self.pick, Pick::None) else {
            return;
        };
        if let Some(old) = self.lead.take() {
            self.history.push(old.song);
        }
        // A song mixing into itself (repeat) is no transition a skip would only hurry.
        let again = self.follows.is_some() && self.follows == self.queue.playing();
        let own = !skipped && !again;
        self.advance(&next);
        self.beats.came_by_itself(own.then(|| next.id.clone()));
        self.want = Want::Single(next.song.clone());
        self.lead = Some(Lead {
            id: next.id,
            song: next.song,
            key: self.queue.playing(),
            position_s: 0.0,
            length_s: None,
            onset: Onset::Follows,
        });
    }

    /// Source `id` left the engine. The mix it led out of is over: the song that came
    /// in plays on as it is; a song waiting next keeps the curve it will come in along.
    pub(super) fn leave(&mut self, id: &str) {
        let mix = self
            .scene
            .iter()
            .find(|source| source.id == id)
            .and_then(|source| source.ramps.iter().find(|ramp| ramp.side == Side::Outgoing))
            .map(|ramp| ramp.clock.clone());
        self.scene.retain(|source| source.id != id);
        let Some(clock) = mix else {
            return;
        };
        for source in &mut self.scene {
            source
                .ramps
                .retain(|ramp| ramp.side != Side::Incoming || ramp.clock != clock);
        }
    }

    /// A jump in `lead`, which sounds, cuts its mix off: what leads out leaves, as in the
    /// engine. At once, so that no scene sent before the engine says so brings it back;
    /// it is logged when the engine does.
    pub(super) fn leave_behind(&mut self, lead: &str) {
        let out: Vec<String> = self
            .scene
            .iter()
            .filter(|source| source.id != lead && self.leads_out(source))
            .map(|source| source.id.clone())
            .collect();
        for id in out {
            self.leave(&id);
        }
    }

    /// Whether a mix out of `source` runs.
    fn leads_out(&self, source: &Source) -> bool {
        // A curve runs from when the source it counts by has begun.
        let runs = |ramp: &Ramp| {
            let clock = self.scene.iter().find(|source| source.id == ramp.clock);
            clock.is_none_or(|source| !waiting(source))
        };
        let mut ramps = source.ramps.iter();
        ramps.any(|ramp| ramp.side == Side::Outgoing && runs(ramp))
    }

    /// Heard to `second`; nothing of a source gone from the scene, logged already.
    fn heard_to(&mut self, id: &str, second: f64) {
        if self.scene.iter().all(|source| source.id != id) {
            return;
        }
        let heard = self.heard.entry(id.to_string()).or_insert(0.0);
        *heard = heard.max(second);
    }

    /// `id` ended. By itself, neither cut nor mixed out, all that was rendered of it is
    /// heard: the place told lags behind. No further than the last look saw it and a tick:
    /// a file cut short ends long before its length. Only of a source the engine followed.
    fn heard_out(&mut self, id: &str) {
        let source = self.scene.iter().find(|source| source.id == id);
        if source.is_none_or(|source| self.leads_out(source)) {
            return;
        }
        let Some(rendered_s) = self.rendered.get(id) else {
            return;
        };
        let ratio = self.tempo().map_or(1.0, Tempo::ratio);
        let end_s = rendered_s + TICK.as_secs_f64() * ratio;
        let lead = self.lead.as_ref().filter(|lead| lead.id == id);
        let measured = lead.and_then(|lead| lead.length_s);
        let told = || self.song(id).map(|song| f64::from(song.duration_s));
        let length_s = measured.or_else(told).filter(|length| *length > 0.0);
        self.heard_to(id, length_s.map_or(end_s, |length| end_s.min(length)));
    }

    fn ended(&mut self, id: &str) {
        // A station gone for good has played its tape.
        if self.air_over(id) {
            return;
        }
        // A scene sent before this was heard here may have started it again: told anew. The
        // engine says nothing of a source left out, so no further end follows.
        self.dirty |= self.scene.iter().any(|source| source.id == id);
        self.heard_out(id);
        self.leave(id);
        self.part_ended(id);
        match self.song(id) {
            Some(song) => self.listen(id, song),
            // A sound counts for nothing: what was heard of it goes.
            None => {
                self.heard.remove(id);
                self.rendered.remove(id);
            }
        }
        if self.own_lead().is_some_and(|lead| lead.id == id) {
            self.queue_mut().end();
        }
        if self.lead.as_ref().is_none_or(|lead| lead.id != id) {
            return;
        }
        // What follows is in place and begins on its own: it leads already, so that what
        // is shown and done until it does (the card may change its rate first) is its.
        let queued = matches!(&self.pick, Pick::Ready(next)
            if self.scene.iter().any(|source| source.id == next.id));
        match (queued, self.ends_here()) {
            (true, _) => {
                // It ran out with no mix begun: what follows meets it at its end.
                if let Pick::Ready(next) = &self.pick {
                    self.mix_began = Some((next.id.clone(), self.lead_length()));
                }
                self.take_over();
            }
            (false, true) => self.rest_here(),
            (false, false) => self.move_on(),
        }
    }

    /// A source that would not play. The first time its file is fetched again (the
    /// source comes back with it); fresh and still unplayable the song is reported, and
    /// a lead makes way for what follows.
    fn failed(&mut self, id: &str, why: String, now: Instant) {
        let Some(piece) = self.names.get(id).cloned() else {
            return;
        };
        if matches!(piece, Piece::Live { .. }) {
            return self.air_failed(id, &why);
        }
        // The engine dropped it, and whatever waited for it and had not begun (a source
        // that began waits for nothing). The mix it led out of goes on in the engine: the
        // incoming song keeps its curve.
        self.scene
            .retain(|source| source.id != id && !waits_on(source, id));
        self.dirty = true;
        // Only a song follows a lead or takes over from one.
        if let Some(song) = piece.song().filter(|_| self.took_over(id)) {
            return self.drop_follower(song.clone(), why);
        }
        let lead = self.lead.as_ref().is_some_and(|lead| lead.id == id);
        if lead {
            self.park();
            self.lead = None;
        }
        if let Some(song) = piece.song()
            && matches!(&self.pick, Pick::Ready(next) if next.id == id)
        {
            return self.drop_failed_next(song.clone(), why);
        }
        // A song on its way out that nobody wants any more is not fetched again.
        let voice = matches!(&self.want, Want::Scene { parts, .. }
            if parts.iter().any(|part| part.piece.id() == piece.id()));
        if !lead && !voice {
            return;
        }
        match self.fetches.unplayable(piece.id(), now) {
            Unplayable::Again => self.effects.push(Effect::Refetch(piece)),
            Unplayable::Pending => {}
            Unplayable::Broken => self.broken(piece, lead, why),
        }
    }

    /// Fresh and still unplayable: reported, and a lead makes way for what follows.
    fn broken(&mut self, piece: Piece, lead: bool, why: String) {
        let song = match piece {
            Piece::Song(song) => song,
            // No song: told as trouble, under the mode's name.
            Piece::Ambience { ref mode, .. } => {
                self.emit(Event::Trouble(format!("{mode}: {why}")));
                return self.no_ambience(&piece, &why);
            }
            // See `air_failed`.
            Piece::Live { .. } => return,
        };
        if lead {
            self.spoil(&song);
        }
        self.emit(Event::Failed { song, why });
        if lead {
            self.move_on();
        }
    }

    /// What follows failed before it began: reported, and another is asked. With the lead
    /// already over that is the next lead.
    fn drop_failed_next(&mut self, song: Song, why: String) {
        self.pick = Pick::None;
        if let Some(key) = self.follows.take() {
            self.queue_mut().mark(key, true);
        }
        self.emit(Event::Failed { song, why });
        // A skip that waited for its bar goes on to what comes instead.
        self.skip |= self.beats.settle();
        let over = self
            .lead
            .as_ref()
            .is_none_or(|lead| !self.scene.iter().any(|source| source.id == lead.id));
        if over {
            return self.move_on();
        }
        self.ask();
    }

    /// Whether `id` took over as the lead and never began.
    fn took_over(&self, id: &str) -> bool {
        let lead = self.lead.as_ref();
        lead.is_some_and(|lead| lead.id == id && lead.onset == Onset::Follows)
    }

    /// The lead that never began would not play: reported and passed over, like any song
    /// that failed while it waited.
    fn drop_follower(&mut self, song: Song, why: String) {
        self.lead = None;
        self.spoil(&song);
        self.emit(Event::Failed { song, why });
        self.move_on();
    }

    /// Nothing more is coming: no lead, no song on its way, nothing being chosen.
    pub(super) fn done(&self) -> bool {
        let fetching = self.coming();
        let voices = self.parts_sound();
        let asking = matches!(self.pick, Pick::Asking(_));
        self.lead.is_none() && !fetching && !voices && !asking && !self.airing()
    }

    /// Where the engine stands in what it plays.
    pub(super) fn place_fact(&mut self, fact: Input) {
        match fact {
            Input::Position { id, seconds } => self.position(id, seconds),
            Input::Ahead(seconds) => self.ahead_s = seconds.max(0.0),
            _ => {}
        }
    }

    fn position(&mut self, id: String, seconds: f64) {
        // Gone from the scene it is logged already: a place still unread adds nothing.
        if self.scene.iter().all(|source| source.id != id) {
            return;
        }
        if let Some(lead) = self.lead.as_mut().filter(|lead| lead.id == id) {
            lead.position_s = seconds;
        }
        self.rendered.insert(id.clone(), seconds + self.ahead_s);
        // Gone back before where it began: from there on it is heard.
        if let Some(begun) = self.begun.get_mut(&id) {
            *begun = begun.min(seconds);
        }
        let heard = self.heard.entry(id).or_insert(0.0);
        *heard = heard.max(seconds);
    }

    /// Single songs sounding are cut away: the engine says nothing of them, so they are
    /// logged here as if they had ended.
    pub(super) fn log_cut(&mut self) {
        let cut: Vec<String> = self
            .scene
            .iter()
            .filter(|source| source.ending == Ending::Once && !waiting(source))
            .map(|source| source.id.clone())
            .collect();
        for id in cut {
            if let Some(song) = self.song(&id) {
                self.listen(&id, song);
            }
        }
    }

    /// How far this source was heard, and how much of that since it began.
    pub(super) fn heard(&self, id: &str) -> (f64, f64) {
        let furthest = self.heard.get(id).copied().unwrap_or(0.0);
        let begun = self.begun.get(id).copied().unwrap_or(0.0);
        (furthest, (furthest - begun).max(0.0))
    }

    /// Cut off now, this source counts as played.
    pub(super) fn counts(&self, id: &str, song: &Song) -> bool {
        let (furthest, heard) = self.heard(id);
        // Once counted, only the part heard now counts; else how far it was heard, part of it
        // perhaps in the run before.
        let reached = match self.recounted.contains(id) {
            true => heard,
            false => furthest,
        };
        reached >= (f64::from(song.duration_s) * PLAYED_SHARE).min(PLAYED_MAX_S)
    }

    pub(super) fn listen(&mut self, id: &str, song: Song) {
        let (_, heard) = self.heard(id);
        let counts = self.counts(id, &song);
        self.heard.remove(id);
        self.rendered.remove(id);
        self.begun.remove(id);
        let before = self.recounted.remove(id);
        if counts || before {
            let waiting = self.queue.waits().and(self.queue.playing());
            let at = waiting.and_then(|key| self.queue.song(key));
            // Another song ending while the waiting one is fetched says nothing of that one.
            if at.is_none_or(|at| at.id == song.id) {
                self.counted = waiting;
            }
        }
        if counts {
            self.aside.count(id);
            self.effects
                .push(Effect::Scrobble(song.clone(), Scrobble::Played));
        }
        // Cut before a moment of it was heard: nobody listened to it.
        if heard > 0.0 {
            self.effects.push(Effect::Listen(song, heard));
        }
    }
}
