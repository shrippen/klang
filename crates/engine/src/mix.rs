//! The mixer: commands in, blocks of finished audio out. No device, no clock, no thread:
//! the render thread drives it in real time, an offline engine as fast as it likes.
//!
//! ```text
//!  commands ─▶ scene (play, queue and voices become scenes too) ─▶ Stage
//!  block ─▶ segments (until the next trigger or curve step) ─▶ Stage::fill
//!        ─▶ Analyzer (levels) ─▶ Chain ─▶ volume, pause ramp ─▶ the block
//! ```
//! A segment ends where something changes (a source begins, a track ends), so a mix
//! starts on the exact frame its plan names.

use crossbeam_channel::Sender;
use klang_dsp::{Analyzer, Chain, Layout, Levels, Plan};

use crate::deck::Opener;
use crate::scene::{Begin, Ending, Ramp, Scene, Side, Source};
use crate::stage::Stage;
use crate::{Command, Config, Event, Status, Track, Transition, Voice};

/// Frames rendered at once: about 11 ms at 48 kHz.
pub(crate) const BLOCK: usize = 512;
/// Seconds a pause or resume fades.
const PAUSE_FADE_S: f32 = 0.02;
/// A gapless track after voices still needs a short fade: the voices do not end.
const GAPLESS_FADE_S: f64 = 0.05;
/// Added to the id of a track that follows itself, for the one leading out.
const OUTGOING: &str = "~out";

#[derive(PartialEq)]
pub(crate) enum Flow {
    Go,
    Quit,
}

pub(crate) struct Mixer {
    opener: Opener,
    layout: Layout,
    events: Sender<Event>,
    chain: Chain,
    analyzer: Analyzer,
    volume: f32,
    /// Pause ramp: the gain now and where it heads.
    pause_gain: f32,
    pause_target: f32,
    stage: Stage,
    /// Sources renamed so a track can follow itself, and the name the caller knows.
    aliases: Vec<(String, String)>,
    /// Renames so far: each renamed source gets a name of its own.
    renames: u64,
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
            aliases: Vec::new(),
            renames: 0,
            events,
            chain: Chain::new(opener.rate, layout, &config.dsp),
            analyzer: Analyzer::new(opener.rate),
            volume: config.volume,
            pause_gain: 1.0,
            pause_target: 1.0,
            mix: vec![0.0; BLOCK * 2],
            ears: vec![0.0; BLOCK * 2],
            heard: vec![0.0; BLOCK * 2],
            scratch: vec![0.0; BLOCK * 2],
            rendered: vec![0.0; BLOCK * layout.channels()],
        }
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
        self.send_events();
        flow
    }

    fn command(&mut self, command: Command) -> Flow {
        match command {
            Command::Set(scene) => self.stage.set(scene),
            Command::Play(track) => self.play(track),
            Command::Queue(track, transition) => self.queue(track, transition),
            Command::Unqueue => self.stage.unqueue(),
            Command::Pause => self.pause_target = 0.0,
            Command::Resume => self.pause_target = 1.0,
            Command::Seek(seconds) => {
                self.analyzer.reset();
                self.stage.seek(seconds);
            }
            Command::Stop => {
                self.stage.cut();
                self.emit(Event::Idle);
            }
            Command::Volume(volume) => self.volume = volume,
            Command::Dsp(settings) => {
                self.stage.hear(settings.hearing);
                self.chain.update(&settings);
            }
            Command::Voices(voices, fade_s) => self.sing(voices, fade_s),
            Command::Quit => return Flow::Quit,
        }
        Flow::Go
    }

    /// `track` alone, now, cut.
    fn play(&mut self, track: Track) {
        self.analyzer.reset();
        self.stage.cut();
        let id = track.id.clone();
        self.stage.set(Scene {
            sources: vec![Source::new(&id, track)],
            glide_s: 0.0,
        });
    }

    /// `track` after the lead, as `transition` says; it replaces what waited before.
    /// While voices sing it comes in as the one source left, over the transition's time.
    fn queue(&mut self, track: Track, transition: Transition) {
        if self.stage.has_loops() {
            return self.voices_to_one(track, &transition);
        }
        let lead = self.stage.lead_id().map(str::to_string);
        if lead.as_deref() == Some(track.id.as_str()) {
            self.renames += 1;
            let renamed = format!("{}{OUTGOING}{}", track.id, self.renames);
            self.stage.rename(&track.id, &renamed);
            self.aliases.push((renamed, track.id.clone()));
        }
        let lead = self.stage.lead_id().map(str::to_string);
        let id = track.id.clone();

        let (begin, plan, start_s) = follow(lead.as_deref(), &transition);
        let ramp = |side| {
            plan.clone().map(|plan| Ramp {
                plan,
                side,
                clock: id.clone(),
            })
        };

        // What sounds stays as it is; only the lead learns how it leads out, its own mix in
        // (if one still runs) going on.
        let mut sources: Vec<Source> = self
            .stage
            .sources()
            .filter(|(_, waiting)| !waiting)
            .map(|(source, _)| source.clone())
            .collect();
        if let Some(source) = sources
            .iter_mut()
            .find(|source| Some(&source.id) == lead.as_ref())
        {
            source.ramps.retain(|ramp| ramp.side == Side::Incoming);
            source.ramps.extend(ramp(Side::Outgoing));
        }
        sources.push(Source {
            start_s,
            begin,
            ramps: ramp(Side::Incoming).into_iter().collect(),
            ..Source::new(&id, track)
        });
        self.stage.set(Scene {
            sources,
            glide_s: 0.0,
        });
    }

    /// A single track after the voices: it joins at full level while they fade out.
    fn voices_to_one(&mut self, track: Track, transition: &Transition) {
        let (fade_s, start_s) = match transition {
            Transition::Crossfade(seconds) | Transition::Now(seconds) => (*seconds, 0.0),
            Transition::Plan(plan) => (plan.length, plan.entry),
            Transition::Gapless => (GAPLESS_FADE_S, 0.0),
        };
        let id = track.id.clone();
        // Already singing, it begins nothing: say it is the track now.
        let singing = self.stage.sounds(&id);
        self.stage.set(Scene {
            sources: vec![Source {
                start_s,
                ..Source::new(&id, track)
            }],
            glide_s: fade_s as f32,
        });
        if singing {
            self.emit(Event::Started { id });
        }
    }

    /// Several tracks at once, each looping at its level. A source already playing a
    /// voice's track keeps playing, so nothing restarts.
    fn sing(&mut self, voices: Vec<Voice>, fade_s: f32) {
        let sources = voices
            .into_iter()
            .map(|voice| {
                let id = voice.track.id.clone();
                Source {
                    gain: voice.gain,
                    start_s: voice.start_s,
                    ending: Ending::Loop,
                    ..Source::new(&id, voice.track)
                }
            })
            .collect();
        self.stage.set(Scene {
            sources,
            glide_s: fade_s,
        });
    }

    /// Renders one block of `BLOCK` frames in the output layout. `levels` gets what the
    /// analyzer measured, in order.
    pub(crate) fn render(&mut self, levels: impl FnMut(Levels)) -> &[f32] {
        self.mix.fill(0.0);
        let mut done = 0;
        while done < BLOCK {
            self.stage.begin_due();
            let segment = self.stage.segment(BLOCK - done);
            let out = &mut self.mix[done * 2..(done + segment) * 2];
            self.stage.fill(out, &mut self.scratch[..segment * 2]);
            done += segment;
            self.stage.advance(segment);
        }
        self.stage.finish(&mut self.ears);
        self.send_events();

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

    /// Volume and the pause ramp, per frame so a pause does not click.
    fn apply_gain(&mut self) {
        let channels = self.layout.channels();
        let step = 1.0 / (PAUSE_FADE_S * self.opener.rate as f32);

        for frame in self.rendered.chunks_exact_mut(channels) {
            self.pause_gain = match self.pause_gain < self.pause_target {
                true => (self.pause_gain + step).min(self.pause_target),
                false => (self.pause_gain - step).max(self.pause_target),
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
        renew(
            &mut status.playing,
            self.stage.lead_id().map(|id| self.name(id)),
        );
        renew(&mut status.queued, self.stage.waiting_id());
        status.position_s = lead.map_or(0.0, |(position, _)| position);
        status.length_s = lead.and_then(|(_, length)| length);
        status.paused = self.pause_target == 0.0;
        status.mixing = self.stage.mixing();
        status.rate = self.opener.rate;
        status.layout = self.layout;
        status.binaural = self.stage.binaural();
    }

    fn emit(&self, event: Event) {
        let _ = self.events.send(event);
    }

    /// The stage's events out, each source named as the caller knows it.
    fn send_events(&mut self) {
        let events: Vec<Event> = self.stage.events().collect();
        for event in events {
            let named = match event {
                Event::Started { id } => Event::Started { id: self.owned(id) },
                Event::Ended { id } => Event::Ended { id: self.owned(id) },
                Event::Failed { id, why } => Event::Failed {
                    id: self.owned(id),
                    why,
                },
                Event::Mixing { from, to } => Event::Mixing {
                    from: self.owned(from),
                    to: self.owned(to),
                },
                other => other,
            };
            self.emit(named);
        }
        // Aliases of sources that are gone are no longer needed.
        let stage = &self.stage;
        self.aliases.retain(|(renamed, _)| stage.holds(renamed));
    }

    /// The caller's name for source `id`.
    fn name<'a>(&'a self, id: &'a str) -> &'a str {
        self.aliases
            .iter()
            .find(|(renamed, _)| renamed == id)
            .map_or(id, |(_, name)| name.as_str())
    }

    fn owned(&self, id: String) -> String {
        self.name(&id).to_string()
    }

    /// The voices and their levels into `slot`, named as the caller knows them; allocates
    /// only when the voices change.
    fn voices(&self, slot: &mut Vec<(String, f32)>) {
        let levels = || {
            self.stage
                .levels()
                .map(|(id, level)| (self.name(id), level))
        };
        let same = slot.len() == levels().count()
            && slot
                .iter()
                .zip(levels())
                .all(|((id, _), (now, _))| id == now);
        if !same {
            *slot = levels()
                .map(|(id, level)| (id.to_string(), level))
                .collect();
            return;
        }
        for ((_, level), (_, now)) in slot.iter_mut().zip(levels()) {
            *level = now;
        }
    }
}

/// How a queued track follows `lead`: when it begins, the plan both follow, where it
/// starts. Nothing to follow: it begins at once.
fn follow(lead: Option<&str>, transition: &Transition) -> (Begin, Option<Plan>, f64) {
    let Some(lead) = lead.map(str::to_string) else {
        return (Begin::Now, None, 0.0);
    };
    match transition {
        Transition::Gapless => (Begin::AfterEnd(lead), None, 0.0),
        Transition::Crossfade(seconds) => (
            Begin::BeforeEnd {
                source: lead,
                seconds: *seconds,
            },
            Some(Plan::crossfade(*seconds, *seconds)),
            0.0,
        ),
        Transition::Now(seconds) => (Begin::Now, Some(Plan::crossfade(*seconds, *seconds)), 0.0),
        Transition::Plan(plan) => (
            Begin::At {
                source: lead,
                at_s: plan.start,
            },
            Some(plan.clone()),
            plan.entry,
        ),
    }
}

/// Sets `slot` to `id`, allocating only when it differs.
fn renew(slot: &mut Option<String>, id: Option<&str>) {
    if slot.as_deref() == id {
        return;
    }
    *slot = id.map(str::to_string);
}
