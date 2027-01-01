//! One source on stage: its place in the scene, its level and curves, and where its audio
//! comes from: a deck while it can be heard, only its time while it cannot (virtual).
//!
//! ```text
//!  audible ──▶ deck in the pool, read per block; a loop opens its next round ahead
//!  inaudible ─▶ no deck: the time runs on, the level glides; audible again: reopened there
//! ```

use klang_dsp::{DeckFilter, DeckState, Place, Strip, StripFilter, WayBack, db};

use crate::deck::{Deck, Opener};
use crate::growing;
use crate::scene::{Ending, Ramp, Side, Source};
use crate::spatial::{Spatial, Spot};

mod told;

use super::bend::{self, Bend, Bent, Want};
use super::retune::Held;
use super::{CORRECT_S, glide, rescaled};

/// Frames a deck catching up skips per frame rendered, at most: eight at once stay near an
/// eighth of the render thread's time, and it still gains 31 s in a second.
const SKIP_AHEAD: usize = 32;
/// A deck reading a file from its start, this far behind once the file is whole, is sought
/// to its time instead.
const REOPEN_S: f64 = 5.0;
/// A level this close to its target, relative to it, is there (0.0001 dB).
const UNHEARD: f32 = 1e-5;

/// Below this level, curves included, a source cannot be heard: it gives up its deck.
const AUDIBLE: f32 = 1e-3;
/// A loop opens its next round this long before the end, so the seam has frames ready.
const LOOP_AHEAD_S: f64 = 1.0;
/// Seconds a second the position gives up of what a stretcher's joins left it off the
/// deck's: too little to be a tempo.
const SKEW_PER_S: f64 = 0.001;
/// Seconds the level it sounds at takes to fall to 1/e after the signal drops.
const RELEASE_S: f32 = 0.3;

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum State {
    /// Its deck decodes; it waits for its `begin`.
    Waiting,
    Sounding,
    /// Left out of the scene: gliding to silence.
    Leaving,
}

/// One ramp of a source while it plays: from which frame, through which filter.
#[derive(Default)]
pub(super) struct Run {
    pub(super) start: Option<u64>,
    pub(super) filter: Option<DeckFilter>,
    /// Seconds into the plan the ramp needs the stretcher.
    pub(super) stretched_s: f64,
}

pub(super) struct Live {
    pub(super) source: Source,
    /// None while virtual.
    deck: Option<Deck>,
    /// A loop's next round, opened ahead of the seam.
    next: Option<Deck>,
    /// Waiting while the output's rate changed: the same start at the new rate, taking over
    /// once it has something to play.
    fresh: Option<Deck>,
    /// Seconds into the track while virtual.
    at_s: f64,
    /// The track's length as its deck last told it.
    length_s: Option<f64>,
    /// The file's rate, once a deck told it: kept over a deck opened anew.
    file_rate: Option<u32>,
    /// Waiting though its turn has come: see `retune`.
    pub(super) held: Option<Held>,
    /// Heard again: its fresh deck moves on, unheard, to where its time is.
    catching_up: bool,
    /// Its deck had less than asked for in the last block.
    dry: bool,
    pub(super) state: State,
    /// The level heard now, gliding toward the target.
    pub(super) now: f32,
    /// The loudness correction heard now, linear, gliding toward the track's.
    correction: f32,
    /// Share of the gap to the target closed per frame.
    pub(super) glide: f32,
    /// One run per ramp of `source`, in the same order.
    pub(super) runs: Vec<Run>,
    /// The EQ of a ramp dropped while it ran, on its way to flat.
    pub(super) released: Option<DeckFilter>,
    /// Its peak after strip, gain and curve, released slowly; before the place's fall-off.
    sounding: f32,
    /// The frame it began to sound.
    pub(super) began: Option<u64>,
    /// Where in the segment just mixed it ran out, if it did: a single track's last frame.
    pub(super) ended_at: Option<usize>,
    /// Its strip while it is not neutral, and the strip it was set to.
    strip: Option<(StripFilter, Strip)>,
    /// Its state in the spatial renderer while it sounds at a point.
    spot: Spot,
    /// The stretcher it is played through while a plan bends it.
    bent: Option<Bent>,
    /// Seconds the position told lies from the deck's after a stretcher let go.
    skew_s: f64,
    /// Where it began, or was last sought to.
    pub(super) from_s: f64,
}

impl Live {
    /// A new source, waiting, its deck opened at its start.
    pub(super) fn open(source: Source, opener: Opener, glide: f32, spot: Spot) -> Live {
        let deck = deck_at(&source, opener, source.start_s.max(0.0));
        // Set from the start, a strip holds from the first frame.
        let strip = (!source.strip.is_neutral())
            .then(|| (StripFilter::new(opener.rate, &source.strip), source.strip));
        let runs = source.ramps.iter().map(|_| Run::default()).collect();
        Live {
            at_s: source.start_s.max(0.0),
            from_s: source.start_s.max(0.0),
            correction: db(source.track.gain_db),
            source,
            deck: Some(deck),
            next: None,
            fresh: None,
            length_s: None,
            file_rate: None,
            held: None,
            catching_up: false,
            dry: true,
            state: State::Waiting,
            now: 0.0,
            glide,
            sounding: 0.0,
            runs,
            released: None,
            began: None,
            ended_at: None,
            strip,
            spot,
            bent: None,
            skew_s: 0.0,
        }
    }

    /// Whether `source` is this one going on: the same id and audio. How loud it is made,
    /// and how much of its file is written, are not another song.
    pub(super) fn plays(&self, source: &Source) -> bool {
        let (old, new) = (&self.source.track, &source.track);
        self.source.id == source.id
            && old.id == new.id
            && old.path == new.path
            && old.length_s == new.length_s
            && old.stream == new.stream
    }

    /// Not heard yet: its correction holds from the first frame.
    pub(super) fn correct_at_once(&mut self) {
        self.correction = db(self.source.track.gain_db);
    }

    /// Its strip and place as if opened with them, not gliding from the old ones: it has
    /// not begun yet, or begins anew at another rate.
    pub(super) fn replace(&mut self, rate: u32, spot: Spot) {
        self.strip = (!self.source.strip.is_neutral()).then(|| {
            (
                StripFilter::new(rate, &self.source.strip),
                self.source.strip,
            )
        });
        self.spot = spot;
    }

    /// Plays on from `seconds`, with a fresh deck.
    pub(super) fn reopen(&mut self, opener: Opener, seconds: f64) {
        self.at_s = seconds.max(0.0);
        self.deck = Some(deck_at(&self.source, opener, self.at_s));
        // Sought, it is where it was asked to be: nothing left to catch up with.
        self.catching_up = false;
        self.next = None;
        self.fresh = None;
        self.bent = None;
        self.skew_s = 0.0;
    }

    /// Plays on at the rate of `opener` after the rate `was`; `clock` is the frame it is
    /// now, at the new one.
    pub(super) fn move_to(&mut self, opener: Opener, was: u32, clock: u64, spot: Spot) {
        let rate = opener.rate;
        for deck in self.deck.iter_mut().chain(&mut self.next) {
            deck.play_at(rate);
        }
        if let Some(held) = &mut self.held {
            held.since = rescaled(held.since, was, rate);
        }
        // A deck opened for this rate ahead of the change stays.
        let waits = self.state == State::Waiting
            && self.deck.as_ref().is_some_and(|deck| deck.rate() != rate);
        // A stream has one reader: its deck plays on, interpolated.
        let waits = waits && self.source.track.stream.is_none();
        self.fresh = waits.then(|| deck_at(&self.source, opener, self.at_s));

        if self.glide < 1.0 {
            self.glide = (self.glide * was as f32 / rate as f32).min(1.0);
        }
        self.began = self.began.map(|frame| rescaled(frame, was, rate));
        self.released = None;
        for (ramp, run) in self.source.ramps.iter().zip(&mut self.runs) {
            run.start = run.start.map(|frame| rescaled(frame, was, rate));
            // On its curve at once: from flat, a bass taken down would come through.
            run.filter = run.start.map(|start| {
                let t = clock.saturating_sub(start) as f64 / f64::from(rate);
                DeckFilter::starting(rate, ramp.plan.bands, &side_at(ramp, t))
            });
        }
        self.replace(rate, spot);
    }

    /// The file's rate; none while its deck has not opened it.
    pub(super) fn file_rate(&mut self) -> Option<u32> {
        // libfdk-aac knows the rate only after a frame, and a deck that decodes inside the
        // mixer core does so only when asked.
        if self.file_rate.is_none() {
            self.ready();
        }
        let told = self.deck.as_ref().and_then(Deck::file_rate);
        self.file_rate = told.or(self.file_rate);
        self.file_rate
    }

    /// Opens its deck for `rate` while the output still runs at `out`: it decodes ahead.
    /// Heard before the output changes, it would still play at the right speed.
    pub(super) fn prepare(&mut self, opener: Opener, rate: u32) {
        if self.deck.as_ref().is_some_and(|deck| deck.rate() == rate) {
            return;
        }
        let mut deck = deck_at(&self.source, Opener { rate, ..opener }, self.at_s);
        deck.play_at(opener.rate);
        self.deck = Some(deck);
        self.fresh = None;
    }

    /// Its deck decodes for another rate than the output's after all: a fresh one.
    pub(super) fn unprepare(&mut self, opener: Opener) {
        if self
            .deck
            .as_ref()
            .is_some_and(|deck| deck.rate() != opener.rate)
        {
            self.reopen(opener, self.at_s);
        }
    }

    /// Its decoder is through and nothing is left to read.
    pub(super) fn drained(&self) -> bool {
        self.deck.as_ref().is_some_and(Deck::drained)
    }

    /// Its deck has enough to begin with.
    pub(super) fn ready(&mut self) -> bool {
        self.deck.as_mut().is_some_and(Deck::ready)
    }

    pub(super) fn target(&self) -> f32 {
        match self.state {
            State::Leaving => 0.0,
            _ => self.source.gain,
        }
    }

    /// Seconds into the track of the frame heard next.
    pub(super) fn position(&self) -> f64 {
        match &self.deck {
            Some(deck) if !self.catching_up && self.bent.is_none() => deck.position() + self.skew_s,
            _ => self.at_s,
        }
    }

    pub(super) fn length(&self) -> Option<f64> {
        self.deck
            .as_ref()
            .and_then(Deck::length)
            .or(self.length_s)
            .or(self.source.track.length_s)
    }

    /// A stream that should be heard and has nothing to play.
    pub(super) fn waits_for_bytes(&self) -> bool {
        let due = match self.state {
            State::Sounding => self.dry,
            State::Waiting => self.held.is_some(),
            State::Leaving => false,
        };
        due && self.source.track.stream.is_some()
    }

    /// Whether its deck holds `frames` to give at once, or all there is.
    pub(super) fn stocked(&self, frames: usize) -> bool {
        self.deck.as_ref().is_none_or(|deck| deck.stocked(frames))
    }

    pub(super) fn failure(&self) -> Option<String> {
        self.deck.as_ref().and_then(Deck::failure)
    }

    /// Played to its end: every frame read, or, virtual, its time past the length.
    pub(super) fn finished(&self) -> bool {
        if let Some(bent) = self.bent {
            return bent.over;
        }
        match &self.deck {
            Some(deck) => deck.finished(),
            None => self.length().is_some_and(|length| self.at_s >= length),
        }
    }

    pub(super) fn is_virtual(&self) -> bool {
        self.deck.is_none()
    }

    /// Each running ramp with its seconds into the plan at frame `clock`.
    pub(super) fn running(
        &self,
        clock: u64,
        rate: u32,
    ) -> impl Iterator<Item = (usize, &Ramp, f64)> {
        running(&self.source.ramps, &self.runs, clock, rate)
    }

    /// The curves' values at `clock`: levels and speeds multiply (each EQ runs in turn in
    /// `filter`). None while no plan runs.
    pub(super) fn curve(&self, clock: u64, rate: u32) -> Option<DeckState> {
        curve_at(&self.source.ramps, &self.runs, clock, rate)
    }

    /// Its ways back to its own tempo and pitch, once it has begun.
    fn ways(&self) -> Option<Ways> {
        self.began.map(|began| Ways {
            tempo: self.source.way_back,
            pitch: self.source.pitch_back,
            began,
        })
    }

    /// The level heard now, curves included.
    pub(super) fn heard(&self, clock: u64, rate: u32) -> f32 {
        self.now * self.curve(clock, rate).map_or(1.0, |state| state.volume)
    }

    /// How loud it sounds now: the signal after its strip, gain and curve, scaled by the
    /// fall-off of its place (flat: 1). 0 while it has no deck.
    pub(super) fn loudness(&self) -> f32 {
        match self.source.place.finite() {
            Place::At(position) => self.sounding * position.falloff(),
            Place::Flat => self.sounding,
        }
    }

    /// Gives up its deck while it cannot be heard and takes one again when it can. A
    /// source keeps its deck while it waits (it must be ready to begin on the frame),
    /// while a plan's curve runs on it (it must stay on the plan's beat), and while its
    /// length is unknown (its time could not end or come round).
    pub(super) fn settle(&mut self, opener: Opener, clock: u64, rate: u32) {
        if self.state == State::Waiting {
            if self.fresh.as_mut().is_some_and(Deck::ready) {
                self.deck = self.fresh.take();
            }
            return;
        }
        // It began before that one was there.
        self.fresh = None;
        // What the stretcher holds is still to be heard.
        if self.bent.is_some() {
            return;
        }
        let scale = self.curve(clock, rate).map_or(1.0, |state| state.volume);
        let audible = self.now.max(self.target()) * scale >= AUDIBLE;
        match (&self.deck, audible) {
            (Some(deck), false) => {
                let length = deck.length();
                if length.is_none() || !self.source.ramps.is_empty() {
                    return;
                }
                self.at_s = self.position();
                self.length_s = length;
                self.deck = None;
                self.next = None;
                self.catching_up = false;
            }
            (None, true) => {
                self.deck = Some(deck_to_catch_up(&self.source, opener, self.at_s));
                self.catching_up = true;
                self.skew_s = 0.0;
            }
            _ => {}
        }
    }

    /// The stretcher it holds, if it does.
    pub(super) fn slot(&self) -> Option<usize> {
        self.bent.map(|bent| bent.slot)
    }

    /// What its plans ask of a stretcher that is `ahead` frames late.
    pub(super) fn want(&self, clock: u64, rate: u32, ahead: usize) -> Option<Want> {
        want(
            &self.source.ramps,
            &self.runs,
            self.ways(),
            clock,
            rate,
            ahead,
        )
    }

    /// Takes the stretcher `slot` if a plan asks for one from `clock` on and its deck can
    /// fill it. Without one the deck alone is read at the plan's speed, pitch and all.
    pub(super) fn bend(&mut self, slot: usize, bend: &mut Bend, clock: u64, rate: u32) {
        let once = self.source.ending == Ending::Once;
        let want = self.want(clock, rate, bend.ahead());
        let Some(want) = want.filter(|_| once && self.bent.is_none() && !self.catching_up) else {
            return;
        };
        let Some(deck) = self.deck.as_ref() else {
            return;
        };
        if !deck.stocked(bend.takes(want)) {
            return;
        }
        match self.began == Some(clock) {
            true => bend.start(want),
            false => bend.join(),
        }
        self.at_s = self.position();
        self.skew_s = 0.0;
        self.bent = Some(Bent { slot, over: false });
    }

    /// Mixes its next `out.len() / 2` frames into `out` through `scratch`, from frame
    /// `clock`; returns the frames its deck gave (all of them while virtual).
    pub(super) fn mix(
        &mut self,
        opener: Opener,
        spatial: &mut Spatial,
        clock: u64,
        bend: Option<&mut Bend>,
        out: &mut [f32],
        scratch: &mut [f32],
    ) -> usize {
        let rate = opener.rate;
        let curve = self.curve(clock, rate);
        let speed = speed_at(&self.source.ramps, &self.runs, self.ways(), clock, rate);
        let frames = out.len() / 2;
        if self.deck.is_none() || self.catching_up {
            self.pass(frames, speed, rate);
            self.sounding *= release(rate).powi(frames as i32);
            self.catch_up(frames, opener);
            return frames;
        }

        scratch.fill(0.0);
        let read = match bend {
            Some(bend) => self.read_bent(bend, opener, clock, speed, scratch),
            None => self.read(opener, speed, scratch),
        };
        let settled = SKEW_PER_S * read as f64 / f64::from(rate);
        self.skew_s -= self.skew_s.clamp(-settled, settled);
        self.dry = read < frames;
        if let Some(stream) = self.source.track.stream.as_ref().filter(|_| read > 0) {
            stream.heard();
        }
        filter(self, clock, rate, scratch);
        self.run_strip(rate, scratch);

        let gain = curve.map_or(1.0, |state| state.volume);
        self.level(gain, glide(CORRECT_S, rate), scratch);
        self.measure(rate, scratch);
        spatial.place(&mut self.spot, self.source.place, scratch, out);
        read
    }

    /// Reads through the stretcher; once it holds nothing more, the deck goes on alone
    /// at `speed`.
    fn read_bent(
        &mut self,
        bend: &mut Bend,
        opener: Opener,
        clock: u64,
        speed: f64,
        scratch: &mut [f32],
    ) -> usize {
        let ways = self.ways();
        let Some(deck) = self.deck.as_mut() else {
            return 0;
        };
        let (ramps, runs, rate) = (&self.source.ramps, &self.runs, opener.rate);
        let ahead = bend.ahead();
        let played = bend.play(deck, scratch, |from| {
            let clock = clock + from as u64;
            let now = speed_at(ramps, runs, ways, clock, rate);
            (now, want(ramps, runs, ways, clock, rate, ahead))
        });
        self.at_s += played.moved / f64::from(rate);

        match played.end {
            bend::End::Goes => played.frames,
            bend::End::Over => {
                if let Some(bent) = self.bent.as_mut() {
                    bent.over = true;
                }
                played.frames
            }
            bend::End::Released => {
                self.bent = None;
                self.skew_s = self.at_s - deck.position();
                let rest = &mut scratch[played.frames * 2..];
                played.frames + self.read(opener, speed, rest)
            }
        }
    }

    /// Its strip over `stereo`, set anew when the scene changed it. One put on later
    /// glides in from neutral.
    fn run_strip(&mut self, rate: u32, stereo: &mut [f32]) {
        let wanted = self.source.strip;
        if wanted.is_neutral() && self.strip.is_none() {
            return;
        }
        let neutral = Strip::default();
        let (filter, set) = self
            .strip
            .get_or_insert_with(|| (StripFilter::new(rate, &neutral), neutral));
        if *set != wanted {
            filter.set(&wanted);
            *set = wanted;
        }
        filter.process(stereo);
    }

    /// Scales `stereo` by its gliding level, and by its correction gliding at `correct`.
    fn level(&mut self, gain: f32, correct: f32, stereo: &mut [f32]) {
        let target = self.target();
        let correction = db(self.source.track.gain_db);
        // Both arrived, the common case: one factor for the block.
        if self.now == target && self.correction == correction {
            let level = target * correction * gain;
            for sample in stereo.iter_mut() {
                *sample *= level;
            }
            return;
        }

        for frame in stereo.as_chunks_mut::<2>().0 {
            self.now = toward(self.now, target, self.glide);
            self.correction = toward(self.correction, correction, correct);
            let level = self.now * self.correction * gain;
            frame[0] *= level;
            frame[1] *= level;
        }
    }

    /// Follows the peak of `stereo`: up at once, down with `RELEASE_S`.
    fn measure(&mut self, rate: u32, stereo: &[f32]) {
        let release = release(rate);
        for frame in stereo.as_chunks::<2>().0 {
            let peak = frame[0].abs().max(frame[1].abs());
            self.sounding = peak.max(self.sounding * release);
        }
    }

    /// Reads from the deck; a loop goes on into its next round within the same block.
    fn read(&mut self, opener: Opener, speed: f64, scratch: &mut [f32]) -> usize {
        let Some(deck) = self.deck.as_mut() else {
            return 0;
        };
        let read = deck.read(speed, scratch);
        if self.source.ending != Ending::Loop {
            return read;
        }

        let left = deck
            .length()
            .or(self.length_s)
            .map(|length| length - deck.position());
        if self.next.is_none() && opens_next(left) {
            self.next = Some(deck_at(&self.source, opener, 0.0));
        }
        if read * 2 == scratch.len() || !deck.drained() {
            return read;
        }
        // The round is over: the next carries on in the same window, within this block.
        let next = self
            .next
            .take()
            .unwrap_or_else(|| deck_at(&self.source, opener, 0.0));
        deck.carry_on(next);
        read + deck.read(speed, &mut scratch[read * 2..])
    }

    /// A fresh deck moves on to the source's time; a loop that came round meanwhile
    /// opens anew where its time is, and so does one still reading from the start a file
    /// that is whole by now.
    fn catch_up(&mut self, frames: usize, opener: Opener) {
        let Some(deck) = self.deck.as_mut().filter(|_| self.catching_up) else {
            return;
        };
        let growing = self.source.track.growing.as_ref();
        let whole = growing.is_some_and(|growing| growing.state() == growing::State::Done);
        let far = deck.started_s() == 0.0 && self.at_s - deck.position() > REOPEN_S;
        if self.at_s < deck.position() || (whole && far) {
            *deck = deck_to_catch_up(&self.source, opener, self.at_s);
            return;
        }
        // Only with stock beyond its time: heard with the last frames the pool had brought,
        // it runs dry at the next stall and stays behind from then on.
        let step = (frames * SKIP_AHEAD) as f64 / f64::from(opener.rate);
        let to = self.at_s.min(deck.position() + step);
        if deck.skip_to(to) && to >= self.at_s && deck.ready() {
            self.catching_up = false;
        }
    }

    /// Virtual: time moves on as if heard, the level glides down, a loop wraps. Rising to
    /// be heard (a deck on its way or catching up) the level holds: it glides once heard.
    fn pass(&mut self, frames: usize, speed: f64, rate: u32) {
        // Unheard, there is nothing to glide.
        self.correction = db(self.source.track.gain_db);
        self.at_s += frames as f64 * speed / f64::from(rate);
        if self.source.ending == Ending::Loop
            && let Some(length) = self.length().filter(|length| *length > 0.0)
        {
            self.at_s %= length;
        }
        if self.catching_up || self.target() >= AUDIBLE {
            return;
        }
        let keep = (1.0 - self.glide).powi(frames as i32);
        self.now = self.target() + (self.now - self.target()) * keep;
    }
}

/// Each running ramp with its index and its seconds into the plan at frame `clock`.
fn running<'a>(
    ramps: &'a [Ramp],
    runs: &'a [Run],
    clock: u64,
    rate: u32,
) -> impl Iterator<Item = (usize, &'a Ramp, f64)> {
    ramps
        .iter()
        .zip(runs)
        .enumerate()
        .filter_map(move |(index, (ramp, run))| {
            let t = clock.saturating_sub(run.start?) as f64 / f64::from(rate);
            Some((index, ramp, t))
        })
}

fn curve_at(ramps: &[Ramp], runs: &[Run], clock: u64, rate: u32) -> Option<DeckState> {
    running(ramps, runs, clock, rate)
        .map(|(_, ramp, t)| side_at(ramp, t))
        .reduce(|a, b| DeckState {
            volume: a.volume * b.volume,
            speed: a.speed * b.speed,
            ..b
        })
}

/// A source's ways back after a mix, counted from the frame it began.
#[derive(Clone, Copy)]
struct Ways {
    tempo: Option<WayBack>,
    pitch: Option<WayBack>,
    began: u64,
}

/// The song seconds heard in a second at frame `clock`: the curves' speeds and the way back's.
fn speed_at(ramps: &[Ramp], runs: &[Run], ways: Option<Ways>, clock: u64, rate: u32) -> f64 {
    let curve = curve_at(ramps, runs, clock, rate);
    let curves = curve.map_or(1.0, |state| f64::from(state.speed));
    let back = ways.and_then(|ways| Some(ways.tempo?.speed(since(ways.began, clock, rate))));
    let back = back.unwrap_or(1.0);
    curves * back
}

fn since(began: u64, clock: u64, rate: u32) -> f64 {
    clock.saturating_sub(began) as f64 / f64::from(rate)
}

/// What the plans and the ways back ask of the stretcher at frame `clock`, their values as
/// `ahead` frames on; none once none needs it any more.
fn want(
    ramps: &[Ramp],
    runs: &[Run],
    ways: Option<Ways>,
    clock: u64,
    rate: u32,
    ahead: usize,
) -> Option<Want> {
    let ramped = running(ramps, runs, clock, rate).any(|(at, _, t)| t < runs[at].stretched_s);
    let returning = ways.is_some_and(|ways| {
        let t = since(ways.began, clock, rate);
        let mut ways = [ways.tempo, ways.pitch].into_iter().flatten();
        ways.any(|way| t < way.end_s())
    });
    if !ramped && !returning {
        return None;
    }
    let then = clock + ahead as u64;
    let pitch = ways.and_then(|ways| Some(ways.pitch?.speed(since(ways.began, then, rate))));
    Some(Want {
        tempo: speed_at(ramps, runs, ways, then, rate),
        pitch: pitch.unwrap_or(1.0),
    })
}

/// `now` one frame nearer `target`, closing `share` of the gap; there once the rest cannot
/// be heard. Where `f32` rounds the step away (a slow glide would stall 0.01 dB short), it
/// moves by the smallest step there is.
fn toward(now: f32, target: f32, share: f32) -> f32 {
    let scale = match target == 0.0 {
        true => 1.0,
        false => target.abs(),
    };
    let mut next = now + (target - now) * share;
    if next == now && now < target {
        next = now.next_up();
    } else if next == now && now > target {
        next = now.next_down();
    }

    match (target - next).abs() <= UNHEARD * scale {
        true => target,
        false => next,
    }
}

/// The share of a peak left after one frame: the same fall per second at any block size.
fn release(rate: u32) -> f32 {
    (-1.0 / (RELEASE_S * rate as f32)).exp()
}

/// Whether a loop opens its next round now, `left` seconds before its end: soon enough
/// that the pool has frames at the seam, and at once when its length is unknown.
fn opens_next(left: Option<f64>) -> bool {
    left.is_none_or(|left| left < LOOP_AHEAD_S)
}

/// A deck for `source` from `seconds`: endless for a loop, so its rounds join.
fn deck_at(source: &Source, opener: Opener, seconds: f64) -> Deck {
    let deck = opener.open(source.track.clone(), seconds);
    match source.ending {
        Ending::Loop => deck.endless(),
        Ending::Once => deck,
    }
}

/// A deck to catch `source` up to `seconds`. A file still loading cannot be sought before
/// it is whole: read from its start and skipped through, it is there as soon as its bytes are.
fn deck_to_catch_up(source: &Source, opener: Opener, seconds: f64) -> Deck {
    let growing = source.track.growing.as_ref();
    let loading = growing.is_some_and(|growing| growing.state() != growing::State::Done);
    deck_at(source, opener, if loading { 0.0 } else { seconds })
}

pub(super) fn side_at(ramp: &Ramp, t: f64) -> DeckState {
    match ramp.side {
        Side::Outgoing => ramp.plan.outgoing_at(t),
        Side::Incoming => ramp.plan.incoming_at(t),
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
    if let Some(released) = &mut live.released {
        released.process(samples);
    }
}

#[cfg(test)]
mod tests;
