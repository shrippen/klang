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

use klang_dsp::{DeckFilter, DeckState, db};

use crate::Event;
use crate::deck::{Deck, Opener};
use crate::scene::{Begin, Ending, Ramp, Scene, Side, Source};

/// Sources at most; one more drops the least heard. Each costs a decoder.
pub(crate) const MAX_SOURCES: usize = 6;
/// Frames between two readings of a plan's curves.
const CURVE_STEP: usize = 64;
/// Below this a leaving source is gone.
const GONE: f32 = 1e-4;
/// A level reaches about 95 % of its target after the glide time: e^-3 ≈ 0.05.
const SETTLE: f32 = 3.0;

#[derive(Debug, Clone, Copy, PartialEq)]
enum State {
    /// Its deck decodes; it waits for its `begin`.
    Waiting,
    Sounding,
    /// Left out of the scene: gliding to silence.
    Leaving,
}

/// One ramp of a source while it plays: from which frame, through which filter.
#[derive(Default)]
struct Run {
    start: Option<u64>,
    filter: Option<DeckFilter>,
}

struct Live {
    source: Source,
    deck: Deck,
    state: State,
    /// The level heard now, gliding toward the target.
    now: f32,
    /// Share of the gap to the target closed per frame.
    glide: f32,
    /// One run per ramp of `source`, in the same order.
    runs: Vec<Run>,
    /// The frame it began to sound.
    began: Option<u64>,
    /// Where in the segment just mixed it ran out, if it did: a single track's last frame.
    ended_at: Option<usize>,
}

impl Live {
    fn target(&self) -> f32 {
        match self.state {
            State::Leaving => 0.0,
            _ => self.source.gain,
        }
    }

    /// Each running ramp with its seconds into the plan at frame `clock`.
    fn running(&self, clock: u64, rate: u32) -> impl Iterator<Item = (usize, &Ramp, f64)> {
        self.source
            .ramps
            .iter()
            .zip(&self.runs)
            .enumerate()
            .filter_map(move |(index, (ramp, run))| {
                let t = clock.saturating_sub(run.start?) as f64 / f64::from(rate);
                Some((index, ramp, t))
            })
    }

    /// The curves' values at `clock`: levels and speeds multiply (each EQ runs in turn in
    /// `filter`). None while no plan runs.
    fn curve(&self, clock: u64, rate: u32) -> Option<DeckState> {
        self.running(clock, rate)
            .map(|(_, ramp, t)| side_at(ramp, t))
            .reduce(|a, b| DeckState {
                volume: a.volume * b.volume,
                speed: a.speed * b.speed,
                ..b
            })
    }

    /// The level heard now, curves included.
    fn heard(&self, clock: u64, rate: u32) -> f32 {
        self.now * self.curve(clock, rate).map_or(1.0, |state| state.volume)
    }
}

fn side_at(ramp: &Ramp, t: f64) -> DeckState {
    match ramp.side {
        Side::Outgoing => ramp.plan.outgoing_at(t),
        Side::Incoming => ramp.plan.incoming_at(t),
    }
}

pub(crate) struct Stage {
    opener: Opener,
    lives: Vec<Live>,
    /// Frames rendered so far: the time triggers and plans are measured in.
    clock: u64,
    outbox: Vec<Event>,
}

impl Stage {
    pub(crate) fn new(opener: Opener) -> Stage {
        Stage {
            opener,
            lives: Vec::new(),
            clock: 0,
            outbox: Vec::new(),
        }
    }

    /// The events since the last call, in order.
    pub(crate) fn events(&mut self) -> std::vec::Drain<'_, Event> {
        self.outbox.drain(..)
    }

    /// What should sound from now on. A source whose id and track sound already keeps its
    /// deck and its level; a new one opens its deck and waits or glides in from silence;
    /// one left out glides out (at once when `glide_s` is 0). Sources already leaving keep
    /// their own glide.
    pub(crate) fn set(&mut self, scene: Scene) {
        let glide = glide(scene.glide_s, self.opener.rate);
        let mut next: Vec<Live> = Vec::new();

        for source in scene.sources {
            let kept = self
                .lives
                .iter()
                .position(|live| live.source.id == source.id && live.source.track == source.track);
            match kept {
                Some(index) => {
                    let mut live = self.lives.swap_remove(index);
                    self.update(&mut live, source, glide);
                    next.push(live);
                }
                // A new source at silence would only cost a decoder.
                None if source.gain <= 0.0 => {}
                None => next.push(self.open(source, glide)),
            }
        }

        for mut live in std::mem::take(&mut self.lives) {
            match live.state {
                State::Waiting => continue,
                State::Leaving => {}
                State::Sounding if glide >= 1.0 => continue,
                State::Sounding => {
                    live.state = State::Leaving;
                    live.glide = glide;
                }
            }
            next.push(live);
        }
        self.lives = next;
        self.thin_out();
        self.begin_due();
    }

    /// A source in the scene again: same deck; it glides anew only when its level changes,
    /// and goes on from the level heard when its curves change.
    fn update(&self, live: &mut Live, source: Source, glide: f32) {
        let (clock, rate) = (self.clock, self.opener.rate);
        if live.state == State::Waiting && live.source.start_s != source.start_s {
            live.deck = self.opener.open(source.track.clone(), source.start_s);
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

        // Curves dropped or changed: carry on from what is heard, not from the bare level.
        let changed = !old.is_empty();
        let scale = live.curve(clock, rate).map_or(1.0, |state| state.volume);
        if changed && scale > 0.0 {
            live.now = heard / scale;
            live.glide = glide;
        }
    }

    fn open(&self, source: Source, glide: f32) -> Live {
        let deck = self
            .opener
            .open(source.track.clone(), source.start_s.max(0.0));
        let runs = source.ramps.iter().map(|_| Run::default()).collect();
        Live {
            source,
            deck,
            state: State::Waiting,
            now: 0.0,
            glide,
            runs,
            began: None,
            ended_at: None,
        }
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

    /// Waiting sources whose moment has come begin, on this frame.
    pub(crate) fn begin_due(&mut self) {
        loop {
            let due = self.lives.iter().position(|live| {
                live.state == State::Waiting && self.until(&live.source.begin) == Some(0)
            });
            let Some(index) = due else {
                return;
            };
            self.begin(index);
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
        let position = anchor.deck.position();
        match begin {
            Begin::Now => Some(0),
            Begin::At { at_s, .. } => Some(frames(at_s - position)),
            Begin::BeforeEnd { seconds, .. } => {
                Some(frames(anchor.deck.length()? - seconds - position))
            }
            // At its end the anchor leaves; the frame after, this one begins.
            Begin::AfterEnd(_) => Some(frames(anchor.deck.length()? - position).max(1)),
        }
    }

    fn begin(&mut self, index: usize) {
        let (clock, rate) = (self.clock, self.opener.rate);
        let live = &mut self.lives[index];
        live.state = State::Sounding;
        live.began = Some(clock);
        if live.glide >= 1.0 {
            live.now = live.source.gain;
        }
        let id = live.source.id.clone();
        let once = live.source.ending == Ending::Once;

        // Every ramp that runs on this source's clock starts now.
        let mut from = None;
        for other in &mut self.lives {
            for (ramp, run) in other.source.ramps.iter().zip(&mut other.runs) {
                if ramp.clock != id {
                    continue;
                }
                run.start = Some(clock);
                run.filter = Some(DeckFilter::new(rate, ramp.plan.bands));
                if ramp.side == Side::Outgoing {
                    from = Some(other.source.id.clone());
                }
            }
        }

        if let Some(from) = from {
            self.outbox.push(Event::Mixing {
                from,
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
            .filter(|live| live.state == State::Waiting)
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
            self.begin(index);
            self.clock -= at as u64;
            self.mix(index, at, out, scratch);
        }
    }

    /// Mixes source `index` into `out` from frame `at` on.
    fn mix(&mut self, index: usize, at: usize, out: &mut [f32], scratch: &mut [f32]) {
        let (rate, opener) = (self.opener.rate, self.opener);
        let clock = self.clock + at as u64;
        let out = &mut out[at * 2..];
        let scratch = &mut scratch[..out.len()];
        let live = &mut self.lives[index];
        live.ended_at = None;
        if live.deck.failure().is_some() {
            return;
        }
        if live.deck.finished() && live.source.ending == Ending::Loop {
            live.deck = opener.open(live.source.track.clone(), 0.0);
        }

        let curve = live.curve(clock, rate);
        let speed = curve.map_or(1.0, |state| f64::from(state.speed));
        scratch.fill(0.0);
        let read = live.deck.read(speed, scratch);
        if read < out.len() / 2 && live.source.ending == Ending::Once && live.deck.finished() {
            live.ended_at = Some(at + read);
        }
        filter(live, clock, rate, scratch);

        let gain = curve.map_or(1.0, |state| state.volume) * db(live.source.track.gain_db);
        for (frame, read) in out
            .as_chunks_mut::<2>()
            .0
            .iter_mut()
            .zip(scratch.as_chunks::<2>().0)
        {
            live.now += (live.target() - live.now) * live.glide;
            let level = live.now * gain;
            frame[0] += read[0] * level;
            frame[1] += read[1] * level;
        }
    }

    /// A source waiting gapless for one that ran out inside this segment of `frames`, and
    /// the frame it ran out on.
    fn follower(&self, frames: usize) -> Option<(usize, usize)> {
        self.lives.iter().enumerate().find_map(|(index, live)| {
            let Begin::AfterEnd(anchor) = &live.source.begin else {
                return None;
            };
            if live.state != State::Waiting {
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
        let busy = !self.lives.is_empty();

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
            .position(|live| live.state != State::Waiting && live.deck.failure().is_some())
        {
            let live = self.lives.remove(index);
            voice |= live.source.ending == Ending::Loop;
            let id = live.source.id;
            self.lives.retain(|other| {
                other.state != State::Waiting || anchor(&other.source.begin) != Some(id.as_str())
            });
            let why = live.deck.failure().unwrap_or_default();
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
            live.source.ending == Ending::Once
                && live.state != State::Waiting
                && live.deck.finished()
        }) {
            let live = self.lives.remove(index);
            if live.state != State::Leaving {
                self.outbox.push(Event::Ended { id: live.source.id });
            }
        }
    }

    /// The deck of the source the player follows.
    pub(crate) fn lead(&self) -> Option<&Deck> {
        self.lead_live().map(|live| &live.deck)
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

    /// 0 to 1 while a source comes in along a plan.
    pub(crate) fn mixing(&self) -> Option<f32> {
        let (clock, rate) = (self.clock, self.opener.rate);
        self.lives.iter().find_map(|live| {
            live.running(clock, rate)
                .find(|(_, ramp, _)| ramp.side == Side::Incoming)
                .map(|(_, ramp, t)| (t / ramp.plan.length.max(f64::EPSILON)) as f32)
        })
    }

    /// Each source heard and its level, while any source loops (voices).
    pub(crate) fn levels(&self) -> impl Iterator<Item = (&str, f32)> {
        let voices = self.has_loops();
        self.lives
            .iter()
            .filter(move |live| voices && live.state != State::Waiting)
            .map(|live| (live.source.id.as_str(), live.now))
    }

    /// The sources as the scene holds them now (leaving ones aside), and whether each
    /// still waits, for a caller that changes one thing.
    pub(crate) fn sources(&self) -> impl Iterator<Item = (&Source, bool)> {
        self.lives
            .iter()
            .filter(|live| live.state != State::Leaving)
            .map(|live| (&live.source, live.state == State::Waiting))
    }

    /// Whether `id` sounds now.
    pub(crate) fn sounds(&self, id: &str) -> bool {
        self.lives
            .iter()
            .any(|live| live.source.id == id && live.state == State::Sounding)
    }

    /// Whether a source `id` is on stage, leaving ones too.
    pub(crate) fn holds(&self, id: &str) -> bool {
        self.lives.iter().any(|live| live.source.id == id)
    }

    /// Whether any source loops: voices sing.
    pub(crate) fn has_loops(&self) -> bool {
        self.lives
            .iter()
            .any(|live| live.state != State::Leaving && live.source.ending == Ending::Loop)
    }

    /// The lead plays on from `seconds`, out of any mix: what led out into it stops, its own
    /// curves in end. A mix it waits to lead out of stays prepared.
    pub(crate) fn seek(&mut self, seconds: f64) {
        let Some(id) = self.lead_id().map(str::to_string) else {
            return;
        };
        let (clock, rate, opener) = (self.clock, self.opener.rate, self.opener);
        self.lives.retain(|live| {
            live.source.id == id
                || !live
                    .running(clock, rate)
                    .any(|(_, ramp, _)| ramp.side == Side::Outgoing)
        });
        let Some(live) = self.lives.iter_mut().find(|live| live.source.id == id) else {
            return;
        };
        live.deck = opener.open(live.source.track.clone(), seconds.max(0.0));
        let running: Vec<usize> = live.running(clock, rate).map(|(at, ..)| at).collect();
        for at in running.into_iter().rev() {
            live.source.ramps.remove(at);
            live.runs.remove(at);
        }
        live.now = live.source.gain;
    }

    /// Gives a source another id, e.g. so the same track can follow itself.
    pub(crate) fn rename(&mut self, id: &str, to: &str) {
        for live in &mut self.lives {
            if live.source.id == id {
                live.source.id = to.to_string();
            }
            for ramp in &mut live.source.ramps {
                if ramp.clock == id {
                    ramp.clock = to.to_string();
                }
            }
        }
    }

    /// Ends everything at once, saying nothing: something else begins right away.
    pub(crate) fn cut(&mut self) {
        self.lives.clear();
    }

    /// Waiting sources leave.
    pub(crate) fn unqueue(&mut self) {
        self.lives.retain(|live| live.state != State::Waiting);
    }
}

/// Runs each running ramp's EQ over `samples`.
fn filter(live: &mut Live, clock: u64, rate: u32, samples: &mut [f32]) {
    for (ramp, run) in live.source.ramps.iter().zip(&mut live.runs) {
        let (Some(start), Some(filter)) = (run.start, run.filter.as_mut()) else {
            continue;
        };
        let t = clock.saturating_sub(start) as f64 / f64::from(rate);
        filter.set(&side_at(ramp, t));
        filter.process(samples);
    }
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

/// Share of the gap closed per frame to settle in `seconds`; 1 cuts.
fn glide(seconds: f32, rate: u32) -> f32 {
    if seconds <= 0.0 {
        return 1.0;
    }
    (SETTLE / (seconds * rate as f32)).min(1.0)
}
