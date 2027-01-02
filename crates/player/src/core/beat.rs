//! Skipping with smart mix on never cuts: "next" lets the song play to its next bar and
//! mixes the next song in there, where the bars of both are known already. A skip never
//! waits for an analysis: without the bars of the song playing it blends over at once.
//!
//! ```text
//!  asked ahead:  lead begins ─▶ its bars (whole song)    next is picked ─▶ bars of its start
//!
//!  skip ──── margin ────│ bar            a short plan from that bar on; called off (pause,
//!  lead  ───────────────┊▆▆▅▃▁           seek) the next song comes as it would have
//!  next                 ┊▁▃▅▆▇██
//!  tempo of next           lead's ‾‾‾╲___ its own: its way back after the mix
//!
//!  no mix on the beat      │▚▞ 1 s on the bar, both at their own tempo and pitch
//!  beats only, no bar one │▚▞ 1 s on the next beat
//!  neither              ▚▞ 1 s at once
//!
//!  skip in a transition of the player's own: nothing new comes, the old song just goes
//!  old   ▇▇▆▅▄▂▁ skip ▶▂▁           1 s
//!  new   ▁▂▃▄▅▆  skip ▶▇████         full within a third of a second, way back as before
//! ```

use std::path::PathBuf;

use klang_dsp::{Plan, WayBack};
use klang_engine::{Hurry, Side, Source};
use klang_navidrome::Song;
use klang_smartmix::{END_ROOM_S, EndBeats, SongBeats, Style};

use super::next::waiting;
use super::{Core, Effect, Lead, Next, Onset, Pick, Tempo, Want};
use crate::mixer::{Made, Transition, semitones};

/// Seconds of listening a bar line must lie ahead: the position known here is a tick old, and
/// the engine renders ahead and has to open the next song's deck at its new start.
const MARGIN_S: f64 = 0.5;
/// Length of the equal-power crossfade of a skip that does not mix on the beat.
const BLEND_S: f64 = 1.0;
/// How fast a song already on its way out goes when another skip comes: without a click. No
/// blend is shorter.
const STALE_S: f32 = 0.1;
/// How fast the song that stays reaches its level when "next" hurries a mix: three times as
/// fast as the other goes, so the two together stay about as loud as one.
const RISE_S: f32 = BLEND_S as f32 / 3.0;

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
    /// Of the song playing: beats, which of them is a bar's first unknown.
    Pulse(String, SongBeats),
}

/// The bars known, and the skip that waits for one.
#[derive(Default)]
pub(super) struct Beats {
    /// The song asked about, and what was found.
    grid: Option<(String, Option<SongBeats>)>,
    head: Option<(String, Option<EndBeats>)>,
    /// Of the song asked about, where only its beats are sure.
    pulse: Option<(String, Option<SongBeats>)>,
    /// The song a transition of the player's own brought, not a skip.
    own: Option<String>,
    /// For the next scene alone: how fast "next" wants it.
    hurry: Option<Hurry>,
    /// How the next song would have come, while it waits for a bar instead.
    waiting: Option<Waiting>,
    /// The song a skip goes to: it blends over what sounds as it is placed.
    blend: Option<String>,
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

    /// The source `id` came in by a transition no skip asked for, or (`None`) by one.
    pub(super) fn came_by_itself(&mut self, id: Option<String>) {
        self.own = id;
    }

    pub(super) fn take_hurry(&mut self) -> Option<Hurry> {
        self.hurry.take()
    }

    /// A song hurried out before does not stay for this press.
    fn drop_leaving(&mut self) {
        self.hurry = Some(Hurry {
            out_s: STALE_S,
            in_s: None,
        });
    }

    /// The skip goes to `song`.
    pub(super) fn blend_to(&mut self, song: &str) {
        self.blend = Some(song.to_string());
    }

    /// Other music was asked for: it comes as it would without a skip.
    pub(super) fn forget_blend(&mut self) {
        self.blend = None;
    }

    /// The source `old` that waits is `id` from now on.
    pub(super) fn renamed(&mut self, old: &str, id: &str) {
        if let Some(waited) = self.waiting.as_mut().filter(|waited| waited.id == old) {
            waited.id = id.to_string();
        }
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

/// Whether a song of `duration_s` that comes in at `entry` is back from `way` in time.
/// `tempo` is its way back to its own tempo, which `way` is heard at.
fn back_fits(way: &WayBack, tempo: Option<&WayBack>, entry: f64, duration_s: u32) -> bool {
    let end = way.end_s();
    let played = tempo.map_or(end, |tempo| tempo.played(end));
    entry + played <= f64::from(duration_s) - END_ROOM_S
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
            Found::Pulse(song, beats) => self.beats.pulse = Some((song, Some(beats))),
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
        let Some((plan, back, here)) = self.beat_plan() else {
            return false;
        };
        let Pick::Ready(next) = &mut self.pick else {
            return false;
        };
        self.beats.waiting = Some(Waiting {
            id: next.id.clone(),
            transition: std::mem::replace(&mut next.transition, Transition::OnBeat(plan, back)),
            made: std::mem::replace(&mut next.made, here),
        });
        self.beats.drop_leaving();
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

    /// What the next bar brings: the mix, or else the short blend; with only the beats of
    /// the song playing sure, there or in the whole song, the blend on its next beat. `None`
    /// with neither to wait for.
    fn beat_plan(&self) -> Option<(Plan, Option<WayBack>, Made)> {
        let style = self.tuning.skip?;
        let (lead, next) = self.skippable()?;
        let head = answered(&self.beats.head, &next.song.id);
        let tempo = self.tempo().unwrap_or(Tempo::NORMAL);
        let from_s = self.rendered_s() + MARGIN_S * tempo.ratio();

        let Some(grid) = answered(&self.beats.grid, &lead.song.id) else {
            let pulse = answered(&self.beats.pulse, &lead.song.id)?;
            let beat_s = klang_smartmix::next_beat(pulse, from_s)?;
            return self.blend_at(beat_s, head, "skipped on a beat");
        };
        let duration_s = next.song.duration_s;
        let mix = head.and_then(|head| self.mix_at(lead, grid, head, from_s, style, duration_s));
        if let Some((plan, back)) = mix {
            let here = Made::here(&plan);
            return Some((plan, back, here));
        }
        // Where the count slipped, the beats are still sure.
        if grid.doubts(from_s) {
            let beat_s = klang_smartmix::next_beat(grid, from_s)?;
            return self.blend_at(beat_s, head, "skipped on a beat");
        }
        let bar_s = klang_smartmix::next_bar(grid, from_s)?;
        self.blend_at(bar_s, head, "skipped on a bar")
    }

    /// The short blend from the lead's second `at_s`, into the first bar of `head`.
    fn blend_at(
        &self,
        at_s: f64,
        head: Option<&EndBeats>,
        why: &str,
    ) -> Option<(Plan, Option<WayBack>, Made)> {
        // No room left for one after `at_s`: at once.
        let length_s = self.lead_length();
        if length_s > 0.0 && length_s - at_s < f64::from(STALE_S) {
            return None;
        }
        let blend_s = self.blend_s(at_s);
        let mut plan = Plan::crossfade(blend_s, blend_s);
        plan.start = at_s;
        // Its first beat there, where known.
        let first = head.and_then(|head| head.downbeats.first());
        plan.entry = first.copied().unwrap_or(0.0);
        Some((plan, None, Made::Crossfade { why: why.into() }))
    }

    /// "Next" while a transition of the player's own runs: nothing further is skipped, the
    /// old song goes within `BLEND_S`, the new one is at its level within `RISE_S`. The engine
    /// glides out what leaves the scene, along its curves, and says nothing of its end.
    pub(super) fn hurry_mix(&mut self) -> bool {
        let Some(lead) = self.mixing_by_itself() else {
            return false;
        };
        let old: Vec<String> = self
            .scene
            .iter()
            .filter(|source| source.id != lead && !waiting(source))
            .map(|source| source.id.clone())
            .collect();
        for id in old {
            if let Some(song) = self.song(&id) {
                self.listen(&id, song);
            }
            self.leave(&id);
        }
        // What is shown of the mix no longer runs.
        self.mixed = None;
        self.beats.hurry = Some(Hurry {
            out_s: BLEND_S as f32,
            in_s: Some(RISE_S),
        });
        self.dirty = true;
        true
    }

    /// The lead, while a transition into it runs that no skip asked for.
    fn mixing_by_itself(&self) -> Option<String> {
        let lead = self.lead.as_ref().filter(|lead| lead.onset.on())?;
        let own = self.beats.own.as_ref() == Some(&lead.id);
        let single = matches!(self.want, Want::Single(_));
        let stands = self.paused || self.losses.deaf();
        // Another song asked for and still on its way: "next" goes on from that one.
        if !own || !single || stands || self.making_way() || self.parts_sound() {
            return None;
        }
        let since_s = self.mix_second(&lead.id);
        let runs = self.scene.iter().any(|source| {
            let mut ramps = source.ramps.iter();
            source.id != lead.id
                && !waiting(source)
                && ramps.any(|ramp| {
                    let out = ramp.side == Side::Outgoing && ramp.clock == lead.id;
                    out && since_s < ramp.plan.length
                })
        });
        runs.then(|| lead.id.clone())
    }

    /// The second of the mix into `id`: plans count in it, which a song on its way back
    /// runs apart from.
    fn mix_second(&self, id: &str) -> f64 {
        let (_, heard_s) = self.heard(id);
        let way = self.way_back(id);
        way.map_or(heard_s, |(_, back)| back.time_of(heard_s))
    }

    /// How long a blend out of the lead from its second `from_s` lasts: no longer than it
    /// has left, where that is known.
    fn blend_s(&self, from_s: f64) -> f64 {
        let length_s = self.lead_length();
        if length_s <= 0.0 {
            return BLEND_S;
        }
        (length_s - from_s).clamp(f64::from(STALE_S), BLEND_S)
    }

    /// The mix from the next bar on, into a song of `duration_s`.
    fn mix_at(
        &self,
        lead: &Lead,
        grid: &SongBeats,
        head: &EndBeats,
        from_s: f64,
        style: Style,
        duration_s: u32,
    ) -> Option<(Plan, Option<WayBack>)> {
        // Its bars as heard: on its own way back, it is not at its own tempo.
        let under = self.way_back(&lead.id);
        let heard_at = |second| match under {
            Some((entry, back)) => back.time_of(second - entry),
            None => second,
        };
        let moved = self.moved_at(&lead.id, from_s);
        let planned = klang_smartmix::plan_from(grid, from_s, head, &style, moved, heard_at);
        let (mut plan, back) = planned.ok()?;
        let entry = plan.entry;
        let fits = |way: &WayBack| back_fits(way, back.as_ref(), entry, duration_s);
        if !back.iter().all(fits) {
            return None;
        }
        // Too short to find its pitch again: it comes as it is.
        plan.pitch = plan.pitch.filter(fits);
        Some((plan, back))
    }

    /// Whether a skip now blends over instead of cutting: smart mix, and a song is heard
    /// alone, not a mode's or a station's.
    pub(super) fn blends(&self) -> bool {
        let sounds = self.lead.as_ref().is_some_and(|lead| lead.onset.on());
        let stands = self.paused || self.losses.deaf();
        let single = matches!(self.want, Want::Single(_));
        self.tuning.skip.is_some() && sounds && single && !stands && !self.parts_sound()
    }

    /// Whether `song`, placed now, is what a skip blends to.
    pub(super) fn takes_blend(&mut self, song: &str) -> bool {
        let skipped = self.beats.blend.take();
        skipped.is_some_and(|id| id == song) && self.blends()
    }

    /// `lead` blends over the one song still heard: skipped again and again, no songs pile
    /// up.
    pub(super) fn blend_over(&mut self, lead: Source) {
        let out = self.going_out();
        let stale: Vec<String> = self
            .scene
            .iter()
            .filter(|source| !waiting(source) && Some(&source.id) != out.as_ref())
            .map(|source| source.id.clone())
            .collect();
        for id in &stale {
            if let Some(song) = self.song(id) {
                self.listen(id, song);
            }
        }
        self.scene.retain(|source| !stale.contains(&source.id));

        // Before `lead` takes its place: the one still leading.
        let blend_s = self.blend_s(self.rendered_s());
        self.fade_in(lead, blend_s);
        self.glide_s = STALE_S;
        self.beats.drop_leaving();
    }

    /// The source that blends out: the lead, but in the first half of its way in, where it
    /// is the quieter one, the song it came over.
    fn going_out(&self) -> Option<String> {
        let lead = self.lead.as_ref()?;
        let since_s = self.mix_second(&lead.id);
        let older = self.scene.iter().rev().find(|source| {
            let mut ramps = source.ramps.iter();
            let quieter = ramps.any(|ramp| {
                let out = ramp.side == Side::Outgoing && ramp.clock == lead.id;
                out && since_s < ramp.plan.length / 2.0
            });
            source.id != lead.id && !waiting(source) && quieter
        });
        Some(older.map_or_else(|| lead.id.clone(), |older| older.id.clone()))
    }

    /// The semitones the source `id` is heard moved by at the second `at_s` of its song.
    fn moved_at(&self, id: &str, at_s: f64) -> i8 {
        let Some(source) = self.scene.iter().find(|source| source.id == id) else {
            return 0;
        };
        let Some(pitch) = source.pitch_back else {
            return 0;
        };
        let since = at_s - source.start_s;
        let heard = source.way_back.map_or(since, |tempo| tempo.time_of(since));
        semitones(pitch.speed(heard))
    }

    /// The way back of the source `id` to its own tempo, and the second of its song it began at.
    pub(super) fn way_back(&self, id: &str) -> Option<(f64, WayBack)> {
        let source = self.scene.iter().find(|source| source.id == id)?;
        Some((source.start_s, source.way_back?))
    }

    /// The second of the source `id` at which its tempo and pitch are its own again.
    pub(super) fn back_at(&self, id: &str) -> Option<f64> {
        let source = self.scene.iter().find(|source| source.id == id)?;
        let ways = [source.way_back, source.pitch_back];
        let ends = ways.into_iter().flatten().map(|way| way.end_s());
        let end = ends.reduce(f64::max)?;
        let played = source.way_back.map_or(end, |tempo| tempo.played(end));
        Some(source.start_s + played)
    }

    /// The music jumps: from there it is at its own tempo and pitch.
    pub(super) fn end_way_back(&mut self, id: &str) {
        for source in self.scene.iter_mut().filter(|source| source.id == id) {
            source.way_back = None;
            source.pitch_back = None;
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
