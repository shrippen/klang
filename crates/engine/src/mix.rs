//! The mixer: commands in, blocks of finished audio out. No device, no clock, no thread:
//! the render thread drives it in real time, an offline engine as fast as it likes.
//!
//! ```text
//!  commands ─▶ scene ─▶ Stage
//!  block ─▶ segments (until the next trigger or curve step) ─▶ Stage::fill
//!        ─▶ Tempo (only off normal: as many song blocks as the output block takes)
//!        ─▶ Analyzer (levels) ─▶ Chain (between its halves: the room, for a head that is
//!        followed) ─▶ volume, pause ramp ─▶ the block
//! ```
//! Where the chain rings (Klangzauber), a pause fades what goes into it instead, so the tail
//! sounds on; meanwhile the stage stands. A card that waits to change its rate fades a tail out.
//! A segment ends where something changes (a source begins, a track ends), so a mix
//! starts on the exact frame its plan names.

use std::collections::VecDeque;

use crossbeam_channel::Sender;
use klang_dsp::settings::Crossfeed;
use klang_dsp::{Analyzer, Chain, DspSettings, Head, Layout, Levels};

use crate::deck::Opener;
use crate::rates::Offered;
use crate::stage::Stage;
use crate::tempo::{Tempo, Turn};
use crate::{Command, Config, Event, Scene, Signal, Status};

/// Events that wait to be heard, at most: allocated once.
const EVENTS: usize = 64;
/// Frames rendered at once: about 11 ms at 48 kHz.
pub(crate) const BLOCK: usize = 512;
/// Seconds a pause or resume fades.
const PAUSE_FADE_S: f32 = 0.02;
/// Seconds a tail fades when a card waits to change its rate: it must not hold up the next song.
const TAIL_CUT_S: f32 = 0.3;
/// Seconds filters begun anew sound wrong: they start from silence.
const FILTERS_S: f32 = 0.02;
/// Seconds a full-scale volume change takes: long enough that a jump (0.04 to 1.0 is
/// 28 dB) does not click, short enough to feel direct.
const VOLUME_GLIDE_S: f32 = 0.05;

#[derive(PartialEq)]
pub(crate) enum Flow {
    Go,
    Quit,
}

mod heard;
mod limited;
#[cfg(test)]
mod tests;
use heard::{Heard, Place, Tempos};
use limited::Limited;

pub(crate) struct Mixer {
    opener: Opener,
    layout: Layout,
    events: Sender<Event>,
    /// As the person set it; `chain` has it but for what a room replaces (`set_chain`).
    dsp: DspSettings,
    chain: Chain,
    limited: Limited,
    place: Heard,
    tempos: Tempos,
    /// Frames rendered since the stage stands: a pause's tail, or nothing at all.
    stood: usize,
    analyzer: Analyzer,
    /// Volume ramp: the gain now and where it heads.
    volume: f32,
    volume_target: f32,
    /// Pause ramp: the gain now and where it heads.
    pause_gain: f32,
    pause_target: f32,
    /// The pause ramp fades what goes into the chain, not what comes out: its tail rings.
    rings_out: bool,
    /// Gain over a tail that stands in a card's way: down to 0 before the card changes.
    tail_gain: f32,
    /// Frames still kept silent while the filters find in.
    muted: usize,
    /// Frames of silence rendered since the stage wished for another rate.
    quiet: usize,
    stage: Stage,
    tempo: Tempo,
    /// The stage's events, each with the song frames the stretcher had taken by then: told
    /// once all of them are heard.
    untold: VecDeque<(u64, Event)>,
    mix: Vec<f32>,
    /// What the ears hear of the points on headphones: it joins the chain after width
    /// and crossfeed.
    ears: Vec<f32>,
    /// The mix and the ears together, for the levels.
    heard: Vec<f32>,
    scratch: Vec<f32>,
    rendered: Vec<f32>,
}

impl Mixer {
    pub(crate) fn new(
        opener: Opener,
        layout: Layout,
        config: &Config,
        events: Sender<Event>,
    ) -> Mixer {
        Mixer {
            opener,
            layout,
            stage: Stage::new(opener, config.dsp.hearing),
            tempo: Tempo::new(opener.rate, BLOCK),
            untold: VecDeque::with_capacity(EVENTS),
            events,
            dsp: config.dsp.clone(),
            chain: Chain::new(opener.rate, layout, &config.dsp),
            limited: Limited::default(),
            place: Heard::default(),
            tempos: Tempos::new(),
            stood: 0,
            analyzer: Analyzer::new(opener.rate),
            volume: config.volume,
            volume_target: config.volume,
            pause_gain: 1.0,
            pause_target: 1.0,
            rings_out: false,
            tail_gain: 1.0,
            muted: 0,
            quiet: 0,
            mix: vec![0.0; BLOCK * 2],
            ears: vec![0.0; BLOCK * 2],
            heard: vec![0.0; BLOCK * 2],
            scratch: vec![0.0; BLOCK * 2],
            rendered: vec![0.0; BLOCK * layout.channels()],
        }
    }

    #[cfg(test)]
    pub(crate) fn layout(&self) -> Layout {
        self.layout
    }

    pub(crate) fn channels(&self) -> usize {
        self.layout.channels()
    }

    /// Frames the sound chain holds back (lookahead).
    pub(crate) fn latency(&self) -> usize {
        self.chain.latency()
    }

    /// Paused down to silence: there is nothing to render.
    pub(crate) fn silent(&self) -> bool {
        let faded = self.pause_target == 0.0 && self.pause_gain == 0.0;
        faded && !(self.rings_out && self.chain.rings())
    }

    pub(crate) fn handle(&mut self, command: Command) -> Flow {
        let flow = self.command(command);
        self.queue_events();
        self.tell();
        flow
    }

    fn command(&mut self, command: Command) -> Flow {
        match command {
            Command::Set(scene) => self.set(scene),
            Command::Tempo(tempo) => self.tempo.set(tempo),
            Command::Pause => self.pause(),
            Command::Resume => self.pause_target = 1.0,
            Command::Seek(seconds) => {
                self.analyzer.reset();
                self.drop_held();
                self.stage.seek(seconds);
                self.place.jumped();
                self.limited.anew(self.chain.latency());
            }
            Command::Stop => {
                self.drop_held();
                self.stage.cut();
                self.emit(Event::Idle);
            }
            Command::Volume(volume) => self.volume_target = volume,
            Command::Dsp(settings) => {
                self.stage.hear(settings.hearing);
                self.dsp = *settings;
                self.set_chain();
                // Paused, its fade out is not rendered: the reason goes at once.
                if self.silent() && !self.dsp.limiter.enabled {
                    self.limited.forget();
                }
            }
            Command::Head(head) => self.follow_head(head),
            // The render thread opens the device and moves the mixer there itself.
            Command::Output(wanted) => self.move_to(self.opener.rate, wanted.layout),
            Command::Quit => return Flow::Quit,
        }
        Flow::Go
    }

    fn follow_head(&mut self, head: Option<Head>) {
        let followed = self.stage.head().is_some();
        self.stage.follow_head(head);
        if followed != head.is_some() {
            self.set_chain();
        }
    }

    /// The chain takes the settings. Speakers in a room reach both ears by themselves: a
    /// crossfeed would do it twice.
    fn set_chain(&mut self) {
        self.chain.update(&self.dsp);
        if self.stage.head().is_some() {
            self.chain.cross(Crossfeed::Off);
        }
    }

    /// The head is followed: what is rendered should be heard soon.
    pub(crate) fn hurried(&self) -> bool {
        self.stage.head().is_some()
    }

    fn pause(&mut self) {
        // Asked again, the ramp stays where it was chosen: a jump of it would click.
        if self.pause_target > 0.0 {
            self.rings_out = self.chain.rings();
        }
        self.pause_target = 0.0;
    }

    /// A source whose end is still to be heard has left the stage: a caller that does not
    /// know yet names it again, and it must not begin anew.
    fn set(&mut self, mut scene: Scene) {
        let named = scene.sources.len();
        scene.sources.retain(|source| !self.over(&source.id));
        let over = scene.sources.len() < named;
        // What is held is of what was cut: never heard. Not so while its end is awaited.
        if self.stage.set(scene) && !over {
            self.drop_held();
        }
        // Something is on again: that nothing is must not be told after it.
        if !self.stage.is_empty() {
            self.untold.retain(|(_, event)| *event != Event::Idle);
        }
    }

    /// Whether `id` ended or failed and that is not told yet.
    fn over(&self, id: &str) -> bool {
        self.untold.iter().any(|(_, event)| {
            matches!(event, Event::Ended { id: over } | Event::Failed { id: over, .. } if over == id)
        })
    }

    /// Goes on at another output's rate and layout, every source from where it stands. It
    /// comes in over the pause fade.
    pub(crate) fn move_to(&mut self, rate: u32, layout: Layout) {
        self.pause_gain = 0.0;
        // What rang is lost with what the old output had not played.
        self.rings_out = false;
        if rate == self.opener.rate && layout == self.layout {
            return;
        }
        if rate != self.opener.rate {
            self.opener.rate = rate;
            self.stage.move_to(rate);
            self.analyzer = Analyzer::new(rate);
            self.tempos.clear();
            // What it held is of the old rate: lost like what the old output had not played.
            self.tell_all();
            self.tempo = self.tempo.anew(rate);
        }
        self.layout = layout;
        self.chain = Chain::new(rate, layout, &self.dsp);
        self.set_chain();
        // The new chain has no tail.
        self.tail_gain = 1.0;
        self.muted = self.chain.latency() + (FILTERS_S * rate as f32) as usize;
        self.rendered = vec![0.0; BLOCK * layout.channels()];
    }

    /// The card offers these rates to follow songs with; none: the rate stays.
    pub(crate) fn follow(&mut self, offered: Offered) {
        self.stage.follow(offered);
        // The next wish waits for its own silence.
        self.quiet = 0;
    }

    /// The output is asked for anew: refused rates may be tried again.
    pub(crate) fn forget_refused(&mut self) {
        self.stage.forget_refused();
    }

    /// The rate the card should change to now: nothing sounds, what the chain held back
    /// is rendered, a tail is faded out. None while paused.
    pub(crate) fn wish(&self) -> Option<u32> {
        let tail_heard = self.chain.rings() && self.tail_gain > 0.0;
        let ready = self.flushed() && !tail_heard && self.pause_target > 0.0;
        self.stage.wish().filter(|_| ready)
    }

    /// Whether the song's last frames are out of the chain since the stage wished.
    fn flushed(&self) -> bool {
        // The block the wish came in may still hold the last frames.
        let held = self.tempo.output_frames(self.tempo.held());
        self.quiet >= self.chain.latency() + held + BLOCK
    }

    /// Whether only a tail stands between the stage and the rate it wishes for.
    fn tail_in_the_way(&self) -> bool {
        let playing = self.pause_target > 0.0;
        playing && self.chain.rings() && self.flushed() && self.stage.wish().is_some()
    }

    /// The card changed its rate from silence: no fade, the next song's first frame is
    /// heard as it is.
    pub(crate) fn retune(&mut self, rate: u32, layout: Layout) {
        self.move_to(rate, layout);
        self.pause_gain = self.pause_target;
        self.muted = 0;
        self.quiet = 0;
    }

    #[cfg(test)]
    pub(crate) fn offers(&self, rate: u32) -> bool {
        self.stage.offers(rate)
    }

    /// The card did not open at `rate`: what waits for it is converted instead.
    pub(crate) fn refuse(&mut self, rate: u32) {
        self.stage.refuse(rate);
    }

    /// `frames` more went out without the stage: what it rendered before nears the ear.
    pub(crate) fn stand(&mut self, frames: usize) {
        self.stood = self.stood.saturating_add(frames);
        self.tempos.rendered(frames, self.tempo.ratio());
    }

    /// Renders one block of `BLOCK` frames in the output layout. `levels` gets what the
    /// analyzer measured, in order.
    pub(crate) fn render(&mut self, levels: impl FnMut(Levels)) -> &[f32] {
        // Faded out and ringing: the stage stands, silence goes into the chain.
        let held = self.rings_out && self.pause_target == 0.0 && self.pause_gain == 0.0;
        match (held, self.tempo.idle()) {
            (true, _) => {
                self.mix.fill(0.0);
                self.ears.fill(0.0);
            }
            (false, true) => self.mix_song(0),
            (false, false) => self.mix_stretched(),
        }
        match held {
            true => self.stand(BLOCK),
            false => {
                self.stood = 0;
                self.tempos.rendered(BLOCK, self.tempo.ratio());
            }
        }
        if self.rings_out {
            self.fade_in_front();
        }
        self.queue_events();
        self.tell();
        self.quiet = match self.stage.wish() {
            Some(_) => self.quiet.saturating_add(BLOCK),
            None => 0,
        };

        // The levels are of all that is heard: the flat mix and the ears.
        for ((heard, mix), ear) in self.heard.iter_mut().zip(&self.mix).zip(&self.ears) {
            *heard = mix + ear;
        }
        self.analyzer.feed(&self.heard, levels);
        self.chain.shape(&mut self.mix, &mut self.ears);
        self.stage.room(&mut self.mix, &mut self.ears);
        let limiting = self
            .chain
            .finish(&mut self.mix, &self.ears, &mut self.rendered);
        let ahead = self.ahead();
        self.limited
            .block(self.stage.lead_id(), limiting, BLOCK, ahead);
        self.apply_gain();
        &self.rendered
    }

    /// The next block of the stage into `mix` and `ears`, in the sources' own time, from
    /// frame `from` of it on.
    fn mix_song(&mut self, from: usize) {
        self.mix.fill(0.0);
        self.stage.skip(from);
        let mut done = from;
        while done < BLOCK {
            self.stage.begin_due();
            let segment = self.stage.segment(BLOCK - done);
            let out = &mut self.mix[done * 2..(done + segment) * 2];
            self.stage.fill(out, &mut self.scratch[..segment * 2]);
            done += segment;
            self.stage.advance(segment);
        }
        self.stage.finish(&mut self.ears);
    }

    /// A block at another tempo: song blocks go in until the stretcher has what it takes.
    /// The ears are stretched with the rest, so width and crossfeed reach them too: songs
    /// are flat, only a mode's points have ears, and a mode plays at normal tempo.
    fn mix_stretched(&mut self) {
        let stage = &self.stage;
        if self.tempo.turn(BLOCK, |frames| stage.stocked(frames)) == Turn::Rests {
            self.mix.fill(0.0);
            self.ears.fill(0.0);
            return;
        }
        if let Some(left) = self.tempo.rest(BLOCK) {
            self.mix_song(left);
            self.tempo.drain(&mut self.mix);
            return;
        }
        while self.tempo.wants(BLOCK) {
            self.mix_song(0);
            for (mix, ear) in self.mix.iter_mut().zip(&self.ears) {
                *mix += ear;
            }
            self.tempo.push(&self.mix);
            self.queue_events();
        }
        self.tempo.pull(&mut self.mix);
        self.ears.fill(0.0);
    }

    /// Frames from this block's start on that hold nothing of the song now led: what came
    /// before it in the block, and what the chain still holds back. Where its start is not
    /// known, the whole block counts as before: rather miss a peak than blame it wrongly.
    fn ahead(&self) -> usize {
        let latency = self.chain.latency();
        if !self.tempo.idle() {
            return BLOCK + latency + self.tempo.output_frames(self.tempo.held());
        }
        latency + self.stage.onset(BLOCK).unwrap_or(BLOCK)
    }

    /// The pause ramp on what goes into the chain.
    fn fade_in_front(&mut self) {
        let step = 1.0 / (PAUSE_FADE_S * self.opener.rate as f32);
        for i in 0..BLOCK {
            self.pause_gain = toward(self.pause_gain, self.pause_target, step);
            let gain = self.pause_gain;
            for sample in &mut self.mix[i * 2..i * 2 + 2] {
                *sample *= gain;
            }
            for sample in &mut self.ears[i * 2..i * 2 + 2] {
                *sample *= gain;
            }
        }
    }

    /// Volume and the pause ramp, per frame so neither clicks.
    fn apply_gain(&mut self) {
        let channels = self.layout.channels();
        let rate = self.opener.rate as f32;
        let step = 1.0 / (PAUSE_FADE_S * rate);
        let volume_step = 1.0 / (VOLUME_GLIDE_S * rate);
        let (tail_target, tail_step) = match self.tail_in_the_way() {
            true => (0.0, 1.0 / (TAIL_CUT_S * rate)),
            false => (1.0, step),
        };

        let muted = self.muted.min(BLOCK);
        self.muted -= muted;
        let (silent, heard) = self.rendered.split_at_mut(muted * channels);
        silent.fill(0.0);
        for frame in heard.chunks_exact_mut(channels) {
            // In front of a ringing chain the ramp is done already.
            let pause = match self.rings_out {
                true => 1.0,
                false => {
                    self.pause_gain = toward(self.pause_gain, self.pause_target, step);
                    self.pause_gain
                }
            };
            self.volume = match self.volume < self.volume_target {
                true => (self.volume + volume_step).min(self.volume_target),
                false => (self.volume - volume_step).max(self.volume_target),
            };
            self.tail_gain = toward(self.tail_gain, tail_target, tail_step);
            let gain = self.volume * pause * self.tail_gain;
            frame.iter_mut().for_each(|sample| *sample *= gain);
        }
    }

    /// Where playback stands, into `status`. `unheard` frames of what was rendered are
    /// still on their way out. Ids are copied only when they change: no allocation per
    /// block.
    pub(crate) fn publish(&mut self, status: &mut Status, unheard: usize) {
        let lead = self.stage.lead();
        self.voices(&mut status.voices);
        let changed = status.playing.as_deref() != self.stage.lead_id();
        renew(&mut status.playing, self.stage.lead_id());
        renew(&mut status.queued, self.stage.waiting_id());
        // The stage is ahead of the speaker by what the stretcher holds, and by what
        // chain, ring and device have not let out.
        let rate = f64::from(self.opener.rate);
        let held = self.tempo.held() as f64;
        let way = unheard + self.chain.latency();
        let ratio = self.tempo.ratio();
        let behind_s = (held + self.tempos.song_frames(way, self.stood, ratio)) / rate;
        let stage_s = lead.map_or(0.0, |lead| lead.position_s);
        let from_s = lead.map_or(0.0, |lead| lead.from_s);
        status.rendered_s = (stage_s - held / rate).max(0.0);
        let place = Place {
            stage_s,
            from_s,
            behind_s,
        };
        status.position_s = self.place.told(place, changed);
        status.length_s = lead.and_then(|lead| lead.length_s);
        status.paused = self.pause_target == 0.0;
        status.mixing = self.stage.mixing();
        status.waiting = self.stage.waiting();
        status.rate = self.opener.rate;
        status.layout = self.layout;
        status.binaural = self.stage.binaural();
        let stretched = !self.tempo.idle();
        status.signal = self.stage.signal().map(|signal| Signal {
            stretched: stretched || signal.stretched,
            room: self.stage.roomed(),
            limited: self.limited.hit(),
            ..signal
        });
    }

    fn emit(&self, event: Event) {
        let _ = self.events.send(event);
    }

    /// The stage's events, to be told once what they tell of is heard.
    fn queue_events(&mut self) {
        let taken = self.tempo.pushed();
        let events = self.stage.events().map(|event| (taken, event));
        self.untold.extend(events);
    }

    /// Tells what is heard by now, in order. With nothing held that is everything, however
    /// the tempo changed meanwhile.
    fn tell(&mut self) {
        let heard = self.tempo.heard();
        while let Some((_, event)) = self.untold.pop_front_if(|(taken, _)| *taken <= heard) {
            self.emit(event);
        }
    }

    fn tell_all(&mut self) {
        while let Some((_, event)) = self.untold.pop_front() {
            self.emit(event);
        }
    }

    /// Drops what the stretcher holds; what it had to tell is told now.
    fn drop_held(&mut self) {
        self.tempo.clear();
        self.tell_all();
    }

    /// The voices, their levels and how loud they sound into `slot`; allocates only when
    /// the voices change.
    fn voices(&self, slot: &mut Vec<(String, f32, f32)>) {
        let levels = || self.stage.levels();
        let same = slot.len() == levels().count()
            && slot
                .iter()
                .zip(levels())
                .all(|((id, ..), (now, ..))| id == now);
        if !same {
            *slot = levels()
                .map(|(id, level, heard)| (id.to_string(), level, heard))
                .collect();
            return;
        }
        for ((_, level, heard), (_, now, loud)) in slot.iter_mut().zip(levels()) {
            *level = now;
            *heard = loud;
        }
    }
}

/// `now`, one `step` nearer to `target`.
fn toward(now: f32, target: f32, step: f32) -> f32 {
    match now < target {
        true => (now + step).min(target),
        false => (now - step).max(target),
    }
}

/// Sets `slot` to `id`, allocating only when it differs.
fn renew(slot: &mut Option<String>, id: Option<&str>) {
    if slot.as_deref() == id {
        return;
    }
    *slot = id.map(str::to_string);
}
