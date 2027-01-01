//! The scene while it plays: each source with its deck, the level it glides to, the moment
//! it waits for and the plan curves it follows. One model for a single track, a mix of
//! two, and many voices at once.
//!
//! ```text
//!  set(scene) ─▶ reconcile by id ─▶ lives: Waiting ──trigger──▶ Sounding ──▶ Leaving ─▶ gone
//!  render:  trigger due waits ─▶ segment (until the next trigger or curve step)
//!           ─▶ fill (decks × level × curves) ─▶ advance (clock, ends, failures)
//! ```
//! Events go to an outbox the mixer empties, so it can name sources as its caller does.

use klang_dsp::{DeckFilter, DeckState, Head, Hearing};

use crate::deck::Opener;
use crate::rates::Offered;
use crate::scene::{Begin, Ending, Ramp, Scene, Side, Source};
use crate::spatial::Spatial;
use crate::{Event, Signal};

mod bend;
mod live;
mod retune;

use bend::Bend;
use live::{Live, Run, State};

/// Sources at most; one more drops the least heard. Those that cannot be heard are
/// virtual: no deck, no decoding.
pub(crate) const MAX_SOURCES: usize = 255;
/// Frames between two readings of a plan's curves.
const CURVE_STEP: usize = 64;
/// Below this a leaving source is gone.
const GONE: f32 = 1e-4;
/// A level reaches about 95 % of its target after the glide time: e^-3 ≈ 0.05.
const SETTLE: f32 = 3.0;
/// Seconds a song's level takes to a new loudness correction: heard as a change, no click.
const CORRECT_S: f32 = 0.1;
/// A source whose curve was dropped reaches its level this fast at most: at once it would
/// jump, as when the song it mixed with ran out early.
const DROPPED_S: f32 = 0.1;

pub(crate) struct Stage {
    opener: Opener,
    spatial: Spatial,
    lives: Vec<Live>,
    /// The stretchers of the songs a plan bends, made ahead: a source holds one by its
    /// place here.
    bends: Vec<Bend>,
    /// Frames rendered so far: the time triggers and plans are measured in.
    clock: u64,
    /// Frames of the current block mixed so far.
    in_block: usize,
    outbox: Vec<Event>,
    /// The rates the card can follow songs with; none: the rate stays.
    offered: Offered,
}

impl Stage {
    pub(crate) fn new(opener: Opener, hearing: Hearing) -> Stage {
        Stage {
            opener,
            spatial: Spatial::new(opener.rate, hearing),
            lives: Vec::new(),
            bends: bend::pool(opener.rate),
            clock: 0,
            in_block: 0,
            outbox: Vec::new(),
            offered: Offered::default(),
        }
    }

    pub(crate) fn hear(&mut self, hearing: Hearing) {
        self.spatial.hear(hearing);
    }

    /// Counts in frames of `rate` from now on: the clock and every moment on it, the glides,
    /// the filters, how fast each deck is read.
    pub(crate) fn move_to(&mut self, rate: u32) {
        let was = self.opener.rate;
        self.opener.rate = rate;
        let head = self.spatial.followed();
        let old = std::mem::replace(&mut self.bends, bend::pool(rate));
        self.spatial = Spatial::new(rate, self.spatial.wanted());
        self.spatial.follow(head);
        self.clock = rescaled(self.clock, was, rate);
        for live in &mut self.lives {
            let spot = self.spatial.spot(rate, live.source.place);
            live.move_to(self.opener, was, self.clock, spot);
            let Some(slot) = live.slot() else {
                continue;
            };
            let want = live.want(self.clock, rate, self.bends[slot].ahead());
            self.bends[slot].take_over(&old[slot], was, rate, want);
        }
    }

    /// Points can be heard binaurally at this rate.
    pub(crate) fn binaural(&self) -> bool {
        self.spatial.binaural()
    }

    /// The block is mixed: what the ears hear of the points on the bus goes to `ears`.
    pub(crate) fn finish(&mut self, ears: &mut [f32]) {
        self.in_block = 0;
        self.spatial.finish(ears);
    }

    /// The listener's head from now on; none: it is not followed.
    pub(crate) fn follow_head(&mut self, head: Option<Head>) {
        self.spatial.follow(head);
    }

    pub(crate) fn head(&self) -> Option<Head> {
        self.spatial.followed()
    }

    /// The flat mix is heard in the room.
    pub(crate) fn roomed(&self) -> bool {
        self.spatial.roomed()
    }

    /// Once per block of output: see [`Spatial::room`].
    pub(crate) fn room(&mut self, flat: &mut [f32], ears: &mut [f32]) {
        self.spatial.room(flat, ears);
    }

    /// The events since the last call, in order.
    pub(crate) fn events(&mut self) -> std::vec::Drain<'_, Event> {
        self.outbox.drain(..)
    }

    /// What should sound from now on. A source whose id and audio sound already keeps its
    /// deck and its level; a new one opens its deck and waits or glides in from silence;
    /// one left out glides out (at once when `glide_s` is 0). Sources already leaving keep
    /// their own glide. A scene in a hurry ([`Scene::hurry`]) has its own times instead:
    /// nothing is cut, and what leaves is gone within them. Whether what was heard before is
    /// cut off: nothing sounded, or a sounding source went at once.
    pub(crate) fn set(&mut self, scene: Scene) -> bool {
        let mut cut = self.lives.iter().all(|live| live.state == State::Waiting);
        let glide = glide(scene.glide_s, self.opener.rate);
        let hurry = |seconds| self::glide(seconds, self.opener.rate);
        let gone = scene.hurry.map(|times| hurry(times.out_s));
        let rise = scene.hurry.and_then(|times| times.in_s).map(hurry);
        let mut next: Vec<Live> = Vec::new();

        for source in scene.sources {
            let source = as_played(Source {
                place: source.place.finite(),
                strip: source.strip.finite(),
                ..source
            });
            let kept = self.lives.iter().position(|live| live.plays(&source));
            match kept {
                Some(index) => {
                    let mut live = self.lives.swap_remove(index);
                    self.update(&mut live, source, glide, rise);
                    next.push(live);
                }
                // A new source at silence would only cost a decoder.
                None if source.gain <= 0.0 => {}
                None => next.push(self.open(source, glide)),
            }
        }

        let mut held_dropped = false;
        for mut live in std::mem::take(&mut self.lives) {
            match live.state {
                State::Waiting => {
                    held_dropped |= live.held.is_some();
                    continue;
                }
                State::Leaving => live.glide = gone.map_or(live.glide, |gone| live.glide.max(gone)),
                State::Sounding if gone.is_none() && glide >= 1.0 => {
                    cut = true;
                    continue;
                }
                State::Sounding => {
                    live.state = State::Leaving;
                    live.glide = gone.unwrap_or(glide);
                }
            }
            next.push(live);
        }
        self.lives = next;
        // A held source has nothing to glide out: nothing left would ever end.
        if held_dropped && self.lives.is_empty() && glide < 1.0 {
            self.outbox.push(Event::Idle);
        }
        self.thin_out();
        self.begin_due();
        cut
    }

    /// Nothing sounds and nothing waits.
    pub(crate) fn is_empty(&self) -> bool {
        self.lives.is_empty()
    }

    /// The first `frames` of the block are not the stage's to fill.
    pub(crate) fn skip(&mut self, frames: usize) {
        self.in_block += frames;
    }

    /// Whether every sounding source holds `frames` it can give at once.
    pub(crate) fn stocked(&self, frames: usize) -> bool {
        self.lives
            .iter()
            .filter(|live| live.state != State::Waiting)
            .all(|live| live.stocked(frames))
    }

    /// A source in the scene again: same deck; it glides anew only when its level changes,
    /// and goes on from the level heard when its curves change.
    fn update(&self, live: &mut Live, source: Source, glide: f32, rise: Option<f32>) {
        let (clock, rate) = (self.clock, self.opener.rate);
        if live.state == State::Waiting && live.source.start_s != source.start_s {
            live.reopen(self.opener, source.start_s);
        }
        // Its turn is another now: judged afresh when that comes, its old wish with it.
        if live.source.begin != source.begin && live.held.take().is_some() {
            live.unprepare(self.opener);
        }
        if live.source.gain != source.gain || live.state == State::Leaving {
            live.glide = glide;
        }
        if live.state == State::Leaving {
            live.state = State::Sounding;
        }

        let heard = live.heard(clock, rate);
        let mut old: Vec<(Ramp, Run)> = std::mem::take(&mut live.source.ramps)
            .into_iter()
            .zip(std::mem::take(&mut live.runs))
            .collect();
        live.runs = source
            .ramps
            .iter()
            .map(|ramp| {
                old.iter()
                    .position(|(kept, _)| kept == ramp)
                    .map(|index| old.swap_remove(index).1)
                    .unwrap_or_default()
            })
            .collect();
        live.source = source;
        // Snapped back to flat, what a dropped curve held back would click.
        let dropped = old.iter_mut().filter(|_| rise.is_some());
        if let Some(mut eq) = dropped.into_iter().find_map(|(_, run)| run.filter.take()) {
            eq.set(&DeckState::PLAIN);
            live.released = Some(eq);
        }
        if live.state == State::Waiting {
            live.correct_at_once();
            live.replace(rate, self.spatial.spot(rate, live.source.place));
        }

        // Curves dropped or changed: carry on from what is heard, not from the bare level.
        let changed = !old.is_empty();
        let scale = live.curve(clock, rate).map_or(1.0, |state| state.volume);
        // Nothing is heard of a waiting source: it begins as asked.
        if changed && scale > 0.0 && live.state != State::Waiting {
            live.now = heard / scale;
            // This source alone: one opened in the same scene begins as asked.
            live.glide = rise.unwrap_or(glide.min(self::glide(DROPPED_S, rate)));
        }
    }

    fn open(&self, source: Source, glide: f32) -> Live {
        let spot = self.spatial.spot(self.opener.rate, source.place);
        Live::open(source, self.opener, glide, spot)
    }

    /// Too many sources: the least heard go first.
    fn thin_out(&mut self) {
        while self.lives.len() > MAX_SOURCES {
            let quietest = self
                .lives
                .iter()
                .enumerate()
                .min_by(|(_, a), (_, b)| {
                    a.now
                        .total_cmp(&b.now)
                        .then(a.target().total_cmp(&b.target()))
                })
                .map(|(index, _)| index);
            let Some(index) = quietest else {
                return;
            };
            self.lives.remove(index);
        }
    }

    /// Waiting sources whose moment has come begin, on this frame, unless one is held for
    /// the card's rate.
    pub(crate) fn begin_due(&mut self) {
        let mut from = 0;
        loop {
            let due = self.lives.iter().skip(from).position(|live| {
                live.state == State::Waiting && self.until(&live.source.begin) == Some(0)
            });
            let Some(index) = due.map(|index| from + index) else {
                return;
            };
            if !self.admit(index) {
                from = index + 1;
                continue;
            }
            self.begin(index);
            // It may have made others due.
            from = 0;
        }
    }

    /// Frames until `begin` comes; `Some(0)` when it is due, `None` while it cannot be told.
    fn until(&self, begin: &Begin) -> Option<usize> {
        let rate = f64::from(self.opener.rate);
        let frames = |seconds: f64| (seconds * rate).ceil().max(0.0) as usize;
        let Some(anchor) = anchor(begin) else {
            return Some(0);
        };
        // Its anchor gone (ended, failed, never there): nothing to wait for.
        let Some(anchor) = self.lives.iter().find(|live| live.source.id == anchor) else {
            return Some(0);
        };
        // Not begun yet: nothing counts from it.
        if anchor.held.is_some() {
            return None;
        }
        let position = anchor.position();
        match begin {
            Begin::Now => Some(0),
            Begin::At { at_s, .. } => Some(frames(at_s - position)),
            Begin::BeforeEnd { seconds, .. } => Some(frames(anchor.length()? - seconds - position)),
            // At its end the anchor leaves; the frame after, this one begins.
            Begin::AfterEnd(_) => Some(frames(anchor.length()? - position).max(1)),
        }
    }

    fn begin(&mut self, index: usize) {
        let (clock, rate) = (self.clock, self.opener.rate);
        let live = &mut self.lives[index];
        live.state = State::Sounding;
        live.began = Some(clock);
        live.from_s = live.position();
        if live.glide >= 1.0 {
            live.now = live.source.gain;
        }
        let id = live.source.id.clone();
        let once = live.source.ending == Ending::Once;

        // Every ramp that runs on this source's clock starts now.
        let mut from = None;
        for other in &mut self.lives {
            let at_s = other.position();
            for (ramp, run) in other.source.ramps.iter().zip(&mut other.runs) {
                if ramp.clock != id {
                    continue;
                }
                run.start = Some(clock);
                run.stretched_s = bend::needed_s(ramp);
                run.filter = Some(DeckFilter::new(rate, ramp.plan.bands));
                if ramp.side == Side::Outgoing {
                    from = Some((other.source.id.clone(), at_s));
                }
            }
        }

        if let Some((from, from_s)) = from {
            self.outbox.push(Event::Mixing {
                from,
                from_s,
                to: id.clone(),
            });
        }
        if once {
            self.outbox.push(Event::Started { id });
        }
    }

    /// Frames until something changes, at most `rest`: a wait comes due, a plan's curves
    /// move on, a track a gapless one waits for ends.
    pub(crate) fn segment(&self, rest: usize) -> usize {
        let (clock, rate) = (self.clock, self.opener.rate);
        let mut frames = rest;
        let ramping = self
            .lives
            .iter()
            .any(|live| live.running(clock, rate).next().is_some());
        if ramping {
            frames = frames.min(CURVE_STEP);
        }
        for live in self
            .lives
            .iter()
            .filter(|live| live.state == State::Waiting && live.held.is_none())
        {
            if let Some(until) = self.until(&live.source.begin) {
                frames = frames.min(until.max(1));
            }
        }
        frames
    }

    /// Mixes every sounding source into `out` (stereo) through `scratch`. A single track
    /// that runs out inside the segment hands over to the one waiting gapless for it on the
    /// next frame, whatever its length said.
    pub(crate) fn fill(&mut self, out: &mut [f32], scratch: &mut [f32]) {
        let frames = out.len() / 2;
        for index in 0..self.lives.len() {
            if self.lives[index].state != State::Waiting {
                self.mix(index, 0, out, scratch);
            }
        }
        while let Some((index, at)) = self.follower(frames) {
            // It begins on the frame after the end: its clock and curves start there.
            self.clock += at as u64;
            if !self.admit(index) {
                self.clock -= at as u64;
                continue;
            }
            self.begin(index);
            self.clock -= at as u64;
            self.mix(index, at, out, scratch);
        }
    }

    /// Mixes source `index` into `out` from frame `at` on.
    fn mix(&mut self, index: usize, at: usize, out: &mut [f32], scratch: &mut [f32]) {
        let (clock, opener) = (self.clock + at as u64, self.opener);
        let out = &mut out[at * 2..];
        let scratch = &mut scratch[..out.len()];
        let free = self.free_slot(index);
        let live = &mut self.lives[index];
        live.ended_at = None;
        if live.failure().is_some() {
            return;
        }
        self.spatial.seek(self.in_block + at);
        if let Some(slot) = free {
            live.bend(slot, &mut self.bends[slot], clock, opener.rate);
        }
        let bend = live.slot().map(|slot| &mut self.bends[slot]);
        let read = live.mix(opener, &mut self.spatial, clock, bend, out, scratch);
        let once = live.source.ending == Ending::Once;
        if read < out.len() / 2 && once && !live.is_virtual() && live.finished() {
            live.ended_at = Some(at + read);
        }
    }

    /// A stretcher nobody holds, for source `index` if a plan may still ask for one.
    fn free_slot(&self, index: usize) -> Option<usize> {
        let live = &self.lives[index];
        // A song moved in pitch needs one also without a plan.
        let plain = live.source.ramps.is_empty() && live.source.pitch_back.is_none();
        if plain || live.slot().is_some() {
            return None;
        }
        (0..self.bends.len()).find(|slot| self.lives.iter().all(|live| live.slot() != Some(*slot)))
    }

    /// A source waiting gapless for one that ran out inside this segment of `frames`, and
    /// the frame it ran out on.
    fn follower(&self, frames: usize) -> Option<(usize, usize)> {
        self.lives.iter().enumerate().find_map(|(index, live)| {
            let Begin::AfterEnd(anchor) = &live.source.begin else {
                return None;
            };
            if live.state != State::Waiting || live.held.is_some() {
                return None;
            }
            let anchor = self.lives.iter().find(|other| &other.source.id == anchor)?;
            let at = anchor.ended_at?;
            (at < frames).then_some((index, at))
        })
    }

    /// After `frames` frames: time moves on, finished and failed sources leave, waits that
    /// came due begin.
    pub(crate) fn advance(&mut self, frames: usize) {
        self.clock += frames as u64;
        self.in_block += frames;
        let busy = !self.lives.is_empty();
        let (opener, clock, rate) = (self.opener, self.clock, self.opener.rate);
        for live in &mut self.lives {
            live.settle(opener, clock, rate);
        }

        let voice_failed = self.drop_failed();
        self.end_ramps();
        self.drop_ended();
        self.lives
            .retain(|live| live.state != State::Leaving || live.now > GONE);
        self.begin_due();

        // A voice that failed is fetched again by the caller; the music has not stopped.
        if busy && self.lives.is_empty() && !voice_failed {
            self.outbox.push(Event::Idle);
        }
    }

    /// A sounding source that cannot be decoded leaves, and whatever waits for it too.
    /// A waiting one is told when its turn comes. Whether a looping one failed.
    fn drop_failed(&mut self) -> bool {
        let mut voice = false;
        while let Some(index) = self
            .lives
            .iter()
            .position(|live| live.state != State::Waiting && live.failure().is_some())
        {
            let live = self.lives.remove(index);
            voice |= live.source.ending == Ending::Loop;
            let why = live.failure().unwrap_or_default();
            let id = live.source.id;
            self.lives.retain(|other| {
                other.state != State::Waiting || anchor(&other.source.begin) != Some(id.as_str())
            });
            self.outbox.push(Event::Failed { id, why });
        }
        voice
    }

    /// Plans that are over: one leading in is done (the source plays on as it is); one
    /// leading out ends its source.
    fn end_ramps(&mut self) {
        let (clock, rate) = (self.clock, self.opener.rate);
        let mut ended = Vec::new();
        for (index, live) in self.lives.iter_mut().enumerate() {
            let over: Vec<(usize, Side)> = live
                .running(clock, rate)
                .filter(|(_, ramp, t)| *t >= ramp.plan.length)
                .map(|(at, ramp, _)| (at, ramp.side))
                .collect();
            for (at, side) in over.into_iter().rev() {
                live.source.ramps.remove(at);
                live.runs.remove(at);
                if side == Side::Outgoing {
                    ended.push(index);
                }
            }
        }
        for index in ended.into_iter().rev() {
            let live = self.lives.remove(index);
            if live.state != State::Leaving {
                self.outbox.push(Event::Ended { id: live.source.id });
            }
        }
    }

    /// A track played once to its end leaves.
    fn drop_ended(&mut self) {
        while let Some(index) = self.lives.iter().position(|live| {
            live.source.ending == Ending::Once && live.state != State::Waiting && live.finished()
        }) {
            let live = self.lives.remove(index);
            if live.state != State::Leaving {
                self.outbox.push(Event::Ended { id: live.source.id });
            }
        }
    }

    /// Where the source the player follows is, and how long its track is.
    pub(crate) fn lead(&self) -> Option<Lead> {
        self.lead_live().map(|live| Lead {
            position_s: live.position(),
            from_s: live.from_s,
            length_s: live.length(),
        })
    }

    /// What becomes of the source the player follows; `joined` while another sounds too.
    pub(crate) fn signal(&self) -> Option<Signal> {
        let signal = self.lead_live()?.signal(self.clock, self.opener.rate)?;
        // Any song of the mix through its stretcher counts, not only the one followed.
        let (clock, rate) = (self.clock, self.opener.rate);
        let stretched = self.lives.iter().any(|live| live.retimed(clock, rate));
        let pitched = self.lives.iter().any(|live| live.pitched(clock, rate));
        let sounding = self
            .lives
            .iter()
            .filter(|live| live.state != State::Waiting);
        Some(Signal {
            joined: signal.joined || sounding.count() > 1,
            stretched,
            pitched,
            ..signal
        })
    }

    /// The source the player follows: the newest single track still sounding, or else the
    /// loudest source.
    fn lead_live(&self) -> Option<&Live> {
        let sounding = || {
            self.lives
                .iter()
                .filter(|live| live.state == State::Sounding)
        };
        let newest = sounding()
            .filter(|live| live.source.ending == Ending::Once)
            .max_by_key(|live| live.began);
        newest.or_else(|| sounding().max_by(|a, b| a.now.total_cmp(&b.now)))
    }

    /// The frame of the last `block` rendered on which the lead began, if it did.
    pub(crate) fn onset(&self, block: usize) -> Option<usize> {
        let start = self.clock.checked_sub(block as u64)?;
        let at = self.lead_live()?.began?.checked_sub(start)? as usize;
        (at < block).then_some(at)
    }

    pub(crate) fn lead_id(&self) -> Option<&str> {
        self.lead_live().map(|live| live.source.id.as_str())
    }

    /// The first source waiting to begin.
    pub(crate) fn waiting_id(&self) -> Option<&str> {
        self.lives
            .iter()
            .find(|live| live.state == State::Waiting)
            .map(|live| live.source.id.as_str())
    }

    /// Whether a stream has nothing to play yet.
    pub(crate) fn waiting(&self) -> bool {
        self.lives.iter().any(Live::waits_for_bytes)
    }

    /// 0 to 1 while a source comes in along a plan.
    pub(crate) fn mixing(&self) -> Option<f32> {
        let (clock, rate) = (self.clock, self.opener.rate);
        self.lives.iter().find_map(|live| {
            live.running(clock, rate)
                .find(|(_, ramp, _)| ramp.side == Side::Incoming)
                .map(|(_, ramp, t)| (t / ramp.plan.length.max(f64::EPSILON)) as f32)
        })
    }

    /// Each source heard with its level and how loud it sounds, while any source loops
    /// (voices).
    pub(crate) fn levels(&self) -> impl Iterator<Item = (&str, f32, f32)> {
        let voices = self.has_loops();
        self.lives
            .iter()
            .filter(move |live| voices && live.state != State::Waiting)
            .map(|live| (live.source.id.as_str(), live.now, live.loudness()))
    }

    /// Whether any source loops: voices sing.
    pub(crate) fn has_loops(&self) -> bool {
        self.lives
            .iter()
            .any(|live| live.state != State::Leaving && live.source.ending == Ending::Loop)
    }

    /// The lead plays on from `seconds`, out of any mix: what led out into it stops, its own
    /// curves in end. A mix it waits to lead out of stays prepared.
    ///
    /// Whoever holds the scene is told of each source gone, or its next one would start it
    /// again from the beginning.
    pub(crate) fn seek(&mut self, seconds: f64) {
        let Some(id) = self.lead_id().map(str::to_string) else {
            self.seek_held(seconds);
            return;
        };
        let (clock, rate, opener) = (self.clock, self.opener.rate, self.opener);
        let streams = |live: &Live| live.source.id == id && live.source.track.stream.is_some();
        if self.lives.iter().any(streams) {
            return;
        }
        let outbox = &mut self.outbox;
        self.lives.retain_mut(|live| {
            let stays = live.source.id == id
                || !live
                    .running(clock, rate)
                    .any(|(_, ramp, _)| ramp.side == Side::Outgoing);
            // One left out of the scene already is nobody's news.
            if !stays && live.state != State::Leaving {
                let id = std::mem::take(&mut live.source.id);
                outbox.push(Event::Ended { id });
            }
            stays
        });
        let Some(live) = self.lives.iter_mut().find(|live| live.source.id == id) else {
            return;
        };
        live.reopen(opener, seconds);
        live.from_s = seconds.max(0.0);
        // The music jumps: from here it is at its own tempo and pitch.
        live.source.way_back = None;
        live.source.pitch_back = None;
        let running: Vec<usize> = live.running(clock, rate).map(|(at, ..)| at).collect();
        for at in running.into_iter().rev() {
            live.source.ramps.remove(at);
            live.runs.remove(at);
        }
        live.now = live.source.gain;
    }

    /// Ends everything at once, saying nothing: something else begins right away.
    pub(crate) fn cut(&mut self) {
        self.lives.clear();
    }
}

/// The source the player follows, in seconds of its track.
#[derive(Clone, Copy)]
pub(crate) struct Lead {
    pub(crate) position_s: f64,
    /// Where it began, or was last sought to.
    pub(crate) from_s: f64,
    pub(crate) length_s: Option<f64>,
}

/// A stream has no start point, no length and no second round.
fn as_played(mut source: Source) -> Source {
    if source.track.stream.is_none() {
        return source;
    }
    source.start_s = 0.0;
    source.track.length_s = None;
    source.ending = Ending::Once;
    source
}

/// The source a begin waits on.
fn anchor(begin: &Begin) -> Option<&str> {
    match begin {
        Begin::Now => None,
        Begin::At { source, .. } | Begin::BeforeEnd { source, .. } | Begin::AfterEnd(source) => {
            Some(source)
        }
    }
}

/// `frames` at `from` per second, the same time in frames at `to`.
fn rescaled(frames: u64, from: u32, to: u32) -> u64 {
    (frames as f64 * f64::from(to) / f64::from(from)).round() as u64
}

/// Share of the gap closed per frame to settle in `seconds`; 1 cuts.
fn glide(seconds: f32, rate: u32) -> f32 {
    if seconds <= 0.0 {
        return 1.0;
    }
    (SETTLE / (seconds * rate as f32)).min(1.0)
}

#[cfg(test)]
mod tests;
