//! Skipping on the beat: with smart mix on, "next" lets the song play to its next bar and
//! mixes the next song in there, where the bars of both are known already. A skip never
//! waits for an analysis: without one it cuts at once.
//!
//! ```text
//!  asked ahead:  lead begins ─▶ its bars (whole song)    next is picked ─▶ bars of its start
//!
//!  skip ──── margin ────│ bar            a short plan from that bar on; called off (pause,
//!  lead  ───────────────┊▆▆▅▃▁           seek) the next song comes as it would have
//!  next                 ┊▁▃▅▆▇██
//!  tempo of next           lead's ‾‾‾╲___ its own: it glides back after the mix
//! ```

use std::path::PathBuf;

use klang_dsp::Plan;
use klang_engine::{Ramp, Side};
use klang_navidrome::Song;
use klang_smartmix::{EndBeats, SongBeats};

use super::next::waiting;
use super::{Core, Effect, Lead, Next, Onset, Pick, Tempo, Want};
use crate::mixer::{Made, Transition};

/// Seconds of listening a bar line must lie ahead: the position known here is a tick old, and
/// the engine renders ahead and has to open the next song's deck at its new start.
const MARGIN_S: f64 = 0.5;
/// Seconds of the next song left after its tempo is back: its own mix at the end is planned
/// for its own tempo.
const END_ROOM_S: f64 = 30.0;

/// What a job analyses for a skip to come.
#[derive(Debug)]
pub(crate) enum Wanted {
    /// The bars of the whole song playing.
    Grid(Song),
    /// The bars of the start of the next one, its file at this path.
    Head(Song, PathBuf),
}

/// What it found, under the song's id; `None`: no bars worth trusting.
pub(crate) enum Found {
    Grid(String, Option<SongBeats>),
    Head(String, Option<EndBeats>),
}

/// The bars known, and the skip that waits for one.
#[derive(Default)]
pub(super) struct Beats {
    /// The song asked about, and what was found.
    grid: Option<(String, Option<SongBeats>)>,
    head: Option<(String, Option<EndBeats>)>,
    /// How the next song would have come, while it waits for a bar instead.
    waiting: Option<Waiting>,
}

struct Waiting {
    /// The next song's source.
    id: String,
    transition: Transition,
    made: Made,
}

impl Beats {
    pub(super) fn waits(&self) -> bool {
        self.waiting.is_some()
    }

    /// Whether the source `id` waits for a bar.
    pub(super) fn holds(&self, id: &str) -> bool {
        self.waiting.as_ref().is_some_and(|waited| waited.id == id)
    }

    /// The wait is over, however: whether there was one.
    pub(super) fn settle(&mut self) -> bool {
        self.waiting.take().is_some()
    }

    /// A transition planned for the source that waits: kept for when the wait is called off.
    pub(super) fn set_aside(&mut self, id: &str, transition: &Transition, made: &Made) -> bool {
        let Some(waited) = self.waiting.as_mut().filter(|waited| waited.id == id) else {
            return false;
        };
        waited.transition = transition.clone();
        waited.made = made.clone();
        true
    }
}

fn answered<'a, B>(kept: &'a Option<(String, Option<B>)>, song: &str) -> Option<&'a B> {
    let (id, beats) = kept.as_ref()?;
    beats.as_ref().filter(|_| id == song)
}

fn asked<B>(kept: &Option<(String, Option<B>)>, song: &str) -> bool {
    kept.as_ref().is_some_and(|(id, _)| id == song)
}

fn answer<B>(kept: &mut Option<(String, Option<B>)>, song: &str, found: Option<B>) {
    if let Some((_, beats)) = kept.as_mut().filter(|(id, _)| id == song) {
        *beats = found;
    }
}

impl Core {
    pub(crate) fn skip_waits(&self) -> bool {
        self.beats.waits()
    }

    pub(super) fn found(&mut self, found: Found) {
        match found {
            Found::Grid(song, beats) => answer(&mut self.beats.grid, &song, beats),
            Found::Head(song, beats) => answer(&mut self.beats.head, &song, beats),
        }
    }

    /// Asks ahead for what a skip on the beat needs, once per song.
    pub(super) fn want_beats(&mut self) {
        if self.tuning.skip.is_none() {
            return;
        }
        let lead = self.own_lead().filter(|lead| lead.onset == Onset::Begun);
        if let Some(song) = lead.map(|lead| &lead.song)
            && !asked(&self.beats.grid, &song.id)
        {
            let song = song.clone();
            self.beats.grid = Some((song.id.clone(), None));
            self.effects.push(Effect::Beats(Wanted::Grid(song)));
        }
        if let Pick::Ready(next) = &self.pick
            && !asked(&self.beats.head, &next.song.id)
        {
            let wanted = Wanted::Head(next.song.clone(), next.path.clone());
            self.beats.head = Some((next.song.id.clone(), None));
            self.effects.push(Effect::Beats(wanted));
        }
    }

    /// The next song waits for the next bar of the one playing; false where it cannot.
    pub(super) fn skip_on_beat(&mut self) -> bool {
        let Some(plan) = self.beat_plan() else {
            return false;
        };
        let Pick::Ready(next) = &mut self.pick else {
            return false;
        };
        self.beats.waiting = Some(Waiting {
            id: next.id.clone(),
            transition: std::mem::replace(&mut next.transition, Transition::Plan(plan)),
            made: std::mem::replace(&mut next.made, Made::Here),
        });
        self.queue_next();
        true
    }

    /// The song heard and the one picked, where a skip may wait for a bar: out of a queue's
    /// song heard alone and running, into another one. Not over a pause, without an output, a
    /// mode, a mix, the timer's last song.
    fn skippable(&self) -> Option<(&Lead, &Next)> {
        let lead = self.own_lead().filter(|lead| lead.onset == Onset::Begun)?;
        let wanted = matches!(&self.want, Want::Single(song) if song.id == lead.song.id);
        let mut others = self.scene.iter().filter(|source| source.id != lead.id);
        let stands = self.paused || self.losses.deaf();
        if !wanted || stands || self.ends_here() || !others.all(waiting) {
            return None;
        }
        // The song lined up behind itself (repeat) is not what a skip goes to.
        if self.follows.is_some() && self.follows == self.queue.playing() {
            return None;
        }
        match &self.pick {
            Pick::Ready(next) => Some((lead, next)),
            _ => None,
        }
    }

    /// The mix from the next bar on.
    fn beat_plan(&self) -> Option<Plan> {
        let style = self.tuning.skip?;
        let (lead, next) = self.skippable()?;
        let grid = answered(&self.beats.grid, &lead.song.id)?;
        let head = answered(&self.beats.head, &next.song.id)?;
        let tempo = self.tempo().unwrap_or(Tempo::NORMAL);
        let from_s = lead.position_s + MARGIN_S * tempo.ratio();
        // Its bars as heard: itself still gliding back, it is not at its own tempo.
        let glide = self.glide(&lead.id);
        let heard_at = |second| glide.map_or(second, |glide| glide.incoming_time(second));
        let plan = klang_smartmix::plan_from(grid, from_s, head, &style, heard_at).ok()?;
        let back_s = plan.incoming_second(plan.incoming_end());
        let room = back_s <= f64::from(next.song.duration_s) - END_ROOM_S;
        (!plan.glides() || room).then_some(plan)
    }

    /// What of the source `id`'s ramps still moves its tempo.
    pub(super) fn glide_ramps(&self, id: &str) -> Vec<Ramp> {
        let sounding = self.scene.iter().filter(|source| source.id == id);
        let ramps = sounding.flat_map(|source| &source.ramps);
        ramps.filter(|ramp| ramp.plan.glides()).cloned().collect()
    }

    /// The plan by whose tempo the source `id` glides back to its own.
    pub(super) fn glide(&self, id: &str) -> Option<&Plan> {
        let source = self.scene.iter().find(|source| source.id == id)?;
        let mut ramps = source.ramps.iter();
        let ramp = ramps.find(|ramp| ramp.side == Side::Incoming && ramp.plan.glides())?;
        Some(&ramp.plan)
    }

    /// The second of the source `id` at which its tempo is its own again.
    pub(super) fn back_at(&self, id: &str) -> Option<f64> {
        let glide = self.glide(id)?;
        Some(glide.incoming_second(glide.incoming_end()))
    }

    /// The glide of the source `id` is over, or the music jumps and the engine drops it:
    /// so does the scene.
    pub(super) fn end_glide(&mut self, id: &str) {
        for source in self.scene.iter_mut().filter(|source| source.id == id) {
            source.ramps.retain(|ramp| !ramp.plan.glides());
        }
    }

    /// The wait ends without a mix (a pause, a seek): the next song comes as it would have.
    pub(super) fn call_off(&mut self) {
        let Some(waited) = self.beats.waiting.take() else {
            return;
        };
        let Pick::Ready(next) = &mut self.pick else {
            return;
        };
        if next.id != waited.id {
            return;
        }
        next.transition = waited.transition;
        next.made = waited.made;
        self.queue_next();
    }
}
