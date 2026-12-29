//! The mixer: commands in, blocks of finished audio out. No device, no clock, no thread:
//! the render thread drives it in real time, an offline engine as fast as it likes.
//!
//! ```text
//!  commands ─▶ scene ─▶ Stage
//!  block ─▶ segments (until the next trigger or curve step) ─▶ Stage::fill
//!        ─▶ Tempo (only off normal: as many song blocks as the output block takes)
//!        ─▶ Analyzer (levels) ─▶ Chain ─▶ volume, pause ramp ─▶ the block
//! ```
//! A segment ends where something changes (a source begins, a track ends), so a mix
//! starts on the exact frame its plan names.

use std::collections::VecDeque;

use crossbeam_channel::Sender;
use klang_dsp::{Analyzer, Chain, DspSettings, Layout, Levels};

use crate::deck::Opener;
use crate::rates::Offered;
use crate::stage::Stage;
use crate::tempo::{Tempo, Turn};
use crate::{Command, Config, Event, Status};

/// Events that wait to be heard, at most: allocated once.
const EVENTS: usize = 64;
/// Frames rendered at once: about 11 ms at 48 kHz.
pub(crate) const BLOCK: usize = 512;
/// Seconds a pause or resume fades.
const PAUSE_FADE_S: f32 = 0.02;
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

pub(crate) struct Mixer {
    opener: Opener,
    layout: Layout,
    events: Sender<Event>,
    /// What `chain` is set to.
    dsp: DspSettings,
    chain: Chain,
    analyzer: Analyzer,
    /// Volume ramp: the gain now and where it heads.
    volume: f32,
    volume_target: f32,
    /// Pause ramp: the gain now and where it heads.
    pause_gain: f32,
    pause_target: f32,
    /// Frames still kept silent while the filters find in.
    muted: usize,
    /// Frames of silence rendered since the stage wished for another rate.
    quiet: usize,
    stage: Stage,
    tempo: Tempo,
    /// The stage's events with the output frames until what they tell of is heard.
    untold: VecDeque<(usize, Event)>,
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
            analyzer: Analyzer::new(opener.rate),
            volume: config.volume,
            volume_target: config.volume,
            pause_gain: 1.0,
            pause_target: 1.0,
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
        self.pause_target == 0.0 && self.pause_gain == 0.0
    }

    pub(crate) fn handle(&mut self, command: Command) -> Flow {
        let flow = self.command(command);
        self.queue_events();
        self.tell(0);
        flow
    }

    fn command(&mut self, command: Command) -> Flow {
        match command {
            Command::Set(scene) => {
                // What is held is of what was cut: never heard.
                if self.stage.set(scene) {
                    self.drop_held();
                }
            }
            Command::Tempo(tempo) => self.tempo.set(tempo),
            Command::Pause => self.pause_target = 0.0,
            Command::Resume => self.pause_target = 1.0,
            Command::Seek(seconds) => {
                self.analyzer.reset();
                self.drop_held();
                self.stage.seek(seconds);
            }
            Command::Stop => {
                self.drop_held();
                self.stage.cut();
                self.emit(Event::Idle);
            }
            Command::Volume(volume) => self.volume_target = volume,
            Command::Dsp(settings) => {
                self.stage.hear(settings.hearing);
                self.chain.update(&settings);
                self.dsp = *settings;
            }
            // The render thread opens the device and moves the mixer there itself.
            Command::Output(wanted) => self.move_to(self.opener.rate, wanted.layout),
            Command::Quit => return Flow::Quit,
        }
        Flow::Go
    }

    /// Goes on at another output's rate and layout, every source from where it stands. It
    /// comes in over the pause fade.
    pub(crate) fn move_to(&mut self, rate: u32, layout: Layout) {
        self.pause_gain = 0.0;
        if rate == self.opener.rate && layout == self.layout {
            return;
        }
        if rate != self.opener.rate {
            self.opener.rate = rate;
            self.stage.move_to(rate);
            self.analyzer = Analyzer::new(rate);
            // What it held is of the old rate: lost like what the old output had not played.
            self.tempo = self.tempo.anew(rate);
            self.tell(usize::MAX);
        }
        self.layout = layout;
        self.chain = Chain::new(rate, layout, &self.dsp);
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
    /// is rendered. None while paused.
    pub(crate) fn wish(&self) -> Option<u32> {
        // The block the wish came in may still hold the last frames.
        let held = self.tempo.output_frames(self.tempo.held());
        let flushed = self.quiet >= self.chain.latency() + held + BLOCK;
        self.stage
            .wish()
            .filter(|_| flushed && self.pause_target > 0.0)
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

    /// Renders one block of `BLOCK` frames in the output layout. `levels` gets what the
    /// analyzer measured, in order.
    pub(crate) fn render(&mut self, levels: impl FnMut(Levels)) -> &[f32] {
        match self.tempo.idle() {
            true => self.mix_song(0),
            false => self.mix_stretched(),
        }
        self.queue_events();
        self.tell(0);
        self.quiet = match self.stage.wish() {
            Some(_) => self.quiet.saturating_add(BLOCK),
            None => 0,
        };

        // The levels are of all that is heard: the flat mix and the ears.
        for ((heard, mix), ear) in self.heard.iter_mut().zip(&self.mix).zip(&self.ears) {
            *heard = mix + ear;
        }
        self.analyzer.feed(&self.heard, levels);
        self.chain
            .process(&mut self.mix, &mut self.ears, &mut self.rendered);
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
            self.tell(BLOCK);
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
        self.tell(BLOCK);
    }

    /// Volume and the pause ramp, per frame so neither clicks.
    fn apply_gain(&mut self) {
        let channels = self.layout.channels();
        let rate = self.opener.rate as f32;
        let step = 1.0 / (PAUSE_FADE_S * rate);
        let volume_step = 1.0 / (VOLUME_GLIDE_S * rate);

        let muted = self.muted.min(BLOCK);
        self.muted -= muted;
        let (silent, heard) = self.rendered.split_at_mut(muted * channels);
        silent.fill(0.0);
        for frame in heard.chunks_exact_mut(channels) {
            self.pause_gain = match self.pause_gain < self.pause_target {
                true => (self.pause_gain + step).min(self.pause_target),
                false => (self.pause_gain - step).max(self.pause_target),
            };
            self.volume = match self.volume < self.volume_target {
                true => (self.volume + volume_step).min(self.volume_target),
                false => (self.volume - volume_step).max(self.volume_target),
            };
            let gain = self.volume * self.pause_gain;
            frame.iter_mut().for_each(|sample| *sample *= gain);
        }
    }

    /// Where playback stands, into `status`. Ids are copied only when they change: no
    /// allocation per block.
    pub(crate) fn publish(&self, status: &mut Status) {
        let lead = self.stage.lead();
        self.voices(&mut status.voices);
        renew(&mut status.playing, self.stage.lead_id());
        renew(&mut status.queued, self.stage.waiting_id());
        // The stage is ahead of the speaker by what the stretcher holds.
        let held = self.tempo.held() as f64 / f64::from(self.opener.rate);
        status.position_s = lead.map_or(0.0, |(position, _)| (position - held).max(0.0));
        status.length_s = lead.and_then(|(_, length)| length);
        status.paused = self.pause_target == 0.0;
        status.mixing = self.stage.mixing();
        status.waiting = self.stage.waiting();
        status.rate = self.opener.rate;
        status.layout = self.layout;
        status.binaural = self.stage.binaural();
    }

    fn emit(&self, event: Event) {
        let _ = self.events.send(event);
    }

    /// The stage's events, to be told once what they tell of is heard.
    fn queue_events(&mut self) {
        let wait = match self.tempo.idle() {
            true => 0,
            false => self.tempo.output_frames(self.tempo.held()),
        };
        let events = self.stage.events().map(|event| (wait, event));
        self.untold.extend(events);
    }

    /// `frames` more are heard: tells what is due, in order.
    fn tell(&mut self, frames: usize) {
        for (wait, _) in &mut self.untold {
            *wait = wait.saturating_sub(frames);
        }
        while let Some((_, event)) = self.untold.pop_front_if(|(wait, _)| *wait == 0) {
            self.emit(event);
        }
    }

    /// Drops what the stretcher holds; what it had to tell is told now.
    fn drop_held(&mut self) {
        self.tempo.clear();
        self.tell(usize::MAX);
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

/// Sets `slot` to `id`, allocating only when it differs.
fn renew(slot: &mut Option<String>, id: Option<&str>) {
    if slot.as_deref() == id {
        return;
    }
    *slot = id.map(str::to_string);
}
