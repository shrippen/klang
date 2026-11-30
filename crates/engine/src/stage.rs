//! The scene while it plays: each source with its deck, the level it glides to, the moment
//! it waits for and the plan curves it follows. One model for a single track, a mix of
//! two, and many voices at once.
//!
//! ```text
//!  set(scene) ─▶ reconcile by id ─▶ lives: Waiting ──trigger──▶ Sounding ──▶ Leaving ─▶ gone
//!  render:  trigger due waits ─▶ segment (until the next trigger or curve step)
//!           ─▶ fill (decks × level × curves) ─▶ advance (clock, ends, failures)
//! ```

use crossbeam_channel::Sender;
use klang_dsp::{DeckFilter, DeckState, db};

use crate::Event;
use crate::deck::{Deck, Opener};
use crate::scene::{Begin, Ending, Scene, Side, Source};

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

struct Live {
    source: Source,
    deck: Deck,
    state: State,
    /// The level heard now, gliding toward the target.
    now: f32,
    /// Share of the gap to the target closed per frame.
    glide: f32,
    /// The frame its plan's time began, once its clock source began.
    ramp_start: Option<u64>,
    filter: Option<DeckFilter>,
    /// The frame it began to sound.
    began: Option<u64>,
}

impl Live {
    fn target(&self) -> f32 {
        match self.state {
            State::Leaving => 0.0,
            _ => self.source.gain,
        }
    }

    /// Seconds into its plan at frame `clock`, while the plan runs.
    fn ramp_t(&self, clock: u64, rate: u32) -> Option<f64> {
        let start = self.ramp_start?;
        self.source.ramp.as_ref()?;
        Some(clock.saturating_sub(start) as f64 / f64::from(rate))
    }

    /// Its plan's values at `t`.
    fn curve(&self, t: f64) -> Option<DeckState> {
        let ramp = self.source.ramp.as_ref()?;
        Some(match ramp.side {
            Side::Outgoing => ramp.plan.outgoing_at(t),
            Side::Incoming => ramp.plan.incoming_at(t),
        })
    }
}

pub(crate) struct Stage {
    opener: Opener,
    events: Sender<Event>,
    lives: Vec<Live>,
    /// Frames rendered so far: the time triggers and plans are measured in.
    clock: u64,
}

impl Stage {
    pub(crate) fn new(opener: Opener, events: Sender<Event>) -> Stage {
        Stage {
            opener,
            events,
            lives: Vec::new(),
            clock: 0,
        }
    }

    /// What should sound from now on. A source whose id and track sound already keeps its
    /// deck; a new one opens its deck and waits or glides in from silence; one left out
    /// glides out (at once when `glide_s` is 0).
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
            if live.state == State::Waiting || glide >= 1.0 {
                continue;
            }
            live.state = State::Leaving;
            live.glide = glide;
            next.push(live);
        }
        self.lives = next;
        self.thin_out();
        self.begin_due();
    }

    fn update(&self, live: &mut Live, source: Source, glide: f32) {
        if live.state == State::Waiting && live.source.start_s != source.start_s {
            live.deck = self.opener.open(source.track.clone(), source.start_s);
        }
        if live.state == State::Leaving {
            live.state = State::Sounding;
        }
        if live.source.ramp != source.ramp {
            live.ramp_start = None;
            live.filter = None;
        }
        live.glide = glide;
        live.source = source;
    }

    fn open(&self, source: Source, glide: f32) -> Live {
        let deck = self
            .opener
            .open(source.track.clone(), source.start_s.max(0.0));
        Live {
            source,
            deck,
            state: State::Waiting,
            now: 0.0,
            glide,
            ramp_start: None,
            filter: None,
            began: None,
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
        let at = |id: &str| self.lives.iter().find(|live| live.source.id == id);
        let frames = |seconds: f64| (seconds * rate).ceil().max(0.0) as usize;
        match begin {
            Begin::Now => Some(0),
            // Its anchor gone (ended, failed, never there): nothing to wait for.
            Begin::At { source, at_s } => match at(source) {
                None => Some(0),
                Some(anchor) => Some(frames(at_s - anchor.deck.position())),
            },
            Begin::BeforeEnd { source, seconds } => match at(source) {
                None => Some(0),
                Some(anchor) => {
                    let length = anchor.deck.length()?;
                    Some(frames(length - seconds - anchor.deck.position()))
                }
            },
            Begin::AfterEnd(source) => match at(source) {
                None => Some(0),
                Some(anchor) => {
                    let length = anchor.deck.length()?;
                    // At its end the anchor leaves; the frame after, this one begins.
                    Some(frames(length - anchor.deck.position()).max(1))
                }
            },
        }
    }

    fn begin(&mut self, index: usize) {
        let clock = self.clock;
        let live = &mut self.lives[index];
        live.state = State::Sounding;
        live.began = Some(clock);
        if live.glide >= 1.0 {
            live.now = live.source.gain;
        }
        let id = live.source.id.clone();
        let once = live.source.ending == Ending::Once;

        // Every source whose plan runs on this one's clock starts its curves now.
        let rate = self.opener.rate;
        let mut from = None;
        for other in &mut self.lives {
            let Some(ramp) = other.source.ramp.as_ref() else {
                continue;
            };
            if ramp.clock != id {
                continue;
            }
            other.ramp_start = Some(clock);
            other.filter = Some(DeckFilter::new(rate, ramp.plan.bands));
            if ramp.side == Side::Outgoing {
                from = Some(other.source.id.clone());
            }
        }

        if let Some(from) = from {
            self.emit(Event::Mixing {
                from,
                to: id.clone(),
            });
        }
        if once {
            self.emit(Event::Started { id });
        }
    }

    /// Frames until something changes, at most `rest`: a wait comes due, a plan's curves
    /// move on, a track a gapless one waits for ends.
    pub(crate) fn segment(&self, rest: usize) -> usize {
        let mut frames = rest;
        let ramping = self
            .lives
            .iter()
            .any(|live| live.ramp_t(self.clock, self.opener.rate).is_some());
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

    /// Mixes every sounding source into `out` (stereo) through `scratch`. Returns the
    /// frames covered: fewer when a track ends early inside them, so what follows it
    /// begins on the next frame.
    pub(crate) fn fill(&mut self, out: &mut [f32], scratch: &mut [f32]) -> usize {
        let frames = out.len() / 2;
        let (clock, rate, opener) = (self.clock, self.opener.rate, self.opener);
        let mut covered = frames;

        for live in self
            .lives
            .iter_mut()
            .filter(|live| live.state != State::Waiting)
        {
            if live.deck.failure().is_some() {
                continue;
            }
            if live.deck.finished() && live.source.ending == Ending::Loop {
                live.deck = opener.open(live.source.track.clone(), 0.0);
            }

            let curve = live.ramp_t(clock, rate).and_then(|t| live.curve(t));
            let speed = curve.map_or(1.0, |state| f64::from(state.speed));
            scratch.fill(0.0);
            let got = live.deck.read(speed, scratch);
            if got < frames && live.deck.finished() {
                covered = covered.min(got);
            }
            if let (Some(filter), Some(state)) = (live.filter.as_mut(), curve) {
                filter.set(&state);
                filter.process(scratch);
            }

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
        covered
    }

    /// After `frames` frames: time moves on, finished and failed sources leave, waits that
    /// came due begin.
    pub(crate) fn advance(&mut self, frames: usize) {
        self.clock += frames as u64;
        let busy = !self.lives.is_empty();

        self.drop_failed();
        self.drop_ended();
        self.lives
            .retain(|live| live.state != State::Leaving || live.now > GONE);
        self.begin_due();

        if busy && self.lives.is_empty() {
            self.emit(Event::Idle);
        }
    }

    /// A source that cannot be decoded leaves, and whatever waits for it too.
    fn drop_failed(&mut self) {
        while let Some(index) = self
            .lives
            .iter()
            .position(|live| live.deck.failure().is_some())
        {
            let live = self.lives.remove(index);
            let id = live.source.id;
            self.lives.retain(|other| {
                other.state != State::Waiting || anchor(&other.source.begin) != Some(id.as_str())
            });
            let why = live.deck.failure().unwrap_or_default();
            self.emit(Event::Failed { id, why });
        }
    }

    /// A track played once to its end, or a plan led it out: it ends.
    fn drop_ended(&mut self) {
        let (clock, rate) = (self.clock, self.opener.rate);
        let mut index = 0;
        while index < self.lives.len() {
            let live = &mut self.lives[index];
            let ramp_over = live
                .ramp_t(clock, rate)
                .zip(live.source.ramp.as_ref())
                .is_some_and(|(t, ramp)| t >= ramp.plan.length);
            if ramp_over
                && live
                    .source
                    .ramp
                    .as_ref()
                    .is_some_and(|r| r.side == Side::Incoming)
            {
                // In: the plan is over, the source plays on as it is.
                live.source.ramp = None;
                live.ramp_start = None;
                live.filter = None;
            }
            let led_out = ramp_over && live.source.ramp.is_some();
            let over = live.source.ending == Ending::Once
                && live.state != State::Waiting
                && live.deck.finished();
            if !(led_out || over) {
                index += 1;
                continue;
            }
            let live = self.lives.remove(index);
            if live.state != State::Leaving {
                self.emit(Event::Ended { id: live.source.id });
            }
        }
    }

    /// Where the lead source stands and what else plays, into the status fields.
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
            let ramp = live.source.ramp.as_ref()?;
            if ramp.side != Side::Incoming {
                return None;
            }
            let t = live.ramp_t(clock, rate)?;
            Some((t / ramp.plan.length.max(f64::EPSILON)) as f32)
        })
    }

    /// Each source heard and its level, while any source loops (voices).
    pub(crate) fn levels(&self) -> impl Iterator<Item = (&str, f32)> {
        let voices = self
            .lives
            .iter()
            .any(|live| live.source.ending == Ending::Loop);
        self.lives
            .iter()
            .filter(move |live| voices && live.state != State::Waiting)
            .map(|live| (live.source.id.as_str(), live.now))
    }

    /// The sources as the scene holds them now, for a caller that changes one thing.
    pub(crate) fn sources(&self) -> impl Iterator<Item = (&Source, bool)> {
        self.lives
            .iter()
            .filter(|live| live.state != State::Leaving)
            .map(|live| (&live.source, live.state == State::Waiting))
    }

    /// The lead plays on from `seconds`; curves leading out of it stop.
    pub(crate) fn seek(&mut self, seconds: f64) {
        let Some(id) = self.lead_id().map(str::to_string) else {
            return;
        };
        self.lives.retain(|live| {
            live.source
                .ramp
                .as_ref()
                .is_none_or(|ramp| ramp.side != Side::Outgoing)
        });
        let opener = self.opener;
        let Some(live) = self.lives.iter_mut().find(|live| live.source.id == id) else {
            return;
        };
        live.deck = opener.open(live.source.track.clone(), seconds.max(0.0));
        live.source.ramp = None;
        live.ramp_start = None;
        live.filter = None;
    }

    /// Whether any source loops: voices sing.
    pub(crate) fn has_loops(&self) -> bool {
        self.lives
            .iter()
            .any(|live| live.state != State::Leaving && live.source.ending == Ending::Loop)
    }

    /// Gives a source another id, e.g. so the same track can follow itself.
    pub(crate) fn rename(&mut self, id: &str, to: &str) {
        let renamed = to.to_string();
        for live in &mut self.lives {
            if live.source.id == id {
                live.source.id = renamed.clone();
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

    fn emit(&self, event: Event) {
        let _ = self.events.send(event);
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
