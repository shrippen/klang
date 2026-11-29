//! The render thread: commands in, blocks of finished audio out.
//!
//! ```text
//!  block ─▶ segments ─┬─ plain:  current deck at speed 1
//!                     └─ mixing: outgoing + incoming at the plan's speeds, volumes, deck EQ
//!        ─▶ Analyzer (levels, held until heard) ─▶ Chain ─▶ volume, pause ramp ─▶ output ring
//! ```
//! A segment ends where something changes (a mix starts, a track ends), so a mix starts on
//! the exact frame its plan names.

use std::collections::VecDeque;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use crossbeam_channel::{Receiver, RecvTimeoutError, Sender};
use klang_dsp::{Analyzer, Chain, DeckFilter, Levels, Plan, db};

use crate::blend::Blend;
use crate::deck::Deck;
use crate::output::{self, Output};
use crate::pace::Pace;
use crate::{Command, Config, Error, Event, Status, Track, Transition};

/// Frames rendered at once: about 11 ms at 48 kHz.
const BLOCK: usize = 512;
/// Frames between two readings of the plan's curves while mixing.
const MIX_STEP: usize = 64;
/// Rendered audio kept ahead of the speaker. More is safer, less reacts faster.
const AHEAD_S: f64 = 0.12;
/// Seconds a pause or resume fades.
const PAUSE_FADE_S: f32 = 0.02;
/// How long the thread sleeps when there is nothing to render.
const IDLE: Duration = Duration::from_millis(4);

pub(crate) struct Wires {
    pub(crate) commands: Receiver<Command>,
    pub(crate) events: Sender<Event>,
    pub(crate) levels: Sender<Levels>,
    pub(crate) status: Arc<Mutex<Status>>,
}

/// Opens the output on the render thread (a cpal stream stays on the thread that made it)
/// and returns once it is open or has failed.
pub(crate) fn spawn(config: Config, wires: Wires) -> Result<JoinHandle<()>, Error> {
    let (ready_tx, ready) = crossbeam_channel::bounded(1);

    let thread = std::thread::Builder::new()
        .name("klang-render".into())
        .spawn(move || {
            let out = match output::open(
                config.device.as_deref(),
                config.layout,
                wires.events.clone(),
            ) {
                Ok(out) => out,
                Err(error) => {
                    let _ = ready_tx.send(Err(error));
                    return;
                }
            };
            let _ = ready_tx.send(Ok(()));
            Render::new(out, &config, wires).run();
        })
        .map_err(|e| Error::Device(e.to_string()))?;

    match ready.recv() {
        Ok(Ok(())) => Ok(thread),
        Ok(Err(error)) => Err(error),
        Err(_) => Err(Error::Device("the render thread ended".into())),
    }
}

struct Mixing {
    outgoing: Deck,
    plan: Plan,
    /// Seconds into the plan.
    t: f64,
    out_filter: DeckFilter,
    in_filter: DeckFilter,
}

#[derive(PartialEq)]
enum Flow {
    Go,
    Quit,
}

struct Render {
    out: Output,
    wires: Wires,
    chain: Chain,
    analyzer: Analyzer,
    volume: f32,
    /// Pause ramp: the gain now and where it heads.
    pause_gain: f32,
    pause_target: f32,
    current: Option<Deck>,
    queued: Option<(Deck, Transition)>,
    mixing: Option<Mixing>,
    blend: Option<Blend>,
    pace: Pace,
    heard: VecDeque<(Instant, Levels)>,
    mix: Vec<f32>,
    deck_a: Vec<f32>,
    deck_b: Vec<f32>,
    rendered: Vec<f32>,
}

impl Render {
    fn new(out: Output, config: &Config, wires: Wires) -> Render {
        let rate = out.rate;
        let chain = Chain::new(out.rate, out.layout, &config.dsp);
        let analyzer = Analyzer::new(out.rate);
        let channels = out.layout.channels();

        Render {
            out,
            wires,
            chain,
            analyzer,
            volume: config.volume,
            pause_gain: 1.0,
            pause_target: 1.0,
            current: None,
            queued: None,
            mixing: None,
            blend: None,
            pace: Pace::new(rate, AHEAD_S, Instant::now()),
            heard: VecDeque::new(),
            mix: vec![0.0; BLOCK * 2],
            deck_a: vec![0.0; MIX_STEP * 2],
            deck_b: vec![0.0; MIX_STEP * 2],
            rendered: vec![0.0; BLOCK * channels],
        }
    }

    fn run(mut self) {
        loop {
            while let Ok(command) = self.wires.commands.try_recv() {
                if self.handle(command) == Flow::Quit {
                    return;
                }
            }

            if self.wants_block() {
                self.render_block();
            } else {
                let flow = match self.wires.commands.recv_timeout(IDLE) {
                    Ok(command) => self.handle(command),
                    Err(RecvTimeoutError::Disconnected) => Flow::Quit,
                    Err(RecvTimeoutError::Timeout) => Flow::Go,
                };
                if flow == Flow::Quit {
                    return;
                }
            }

            self.release_levels();
            self.publish();
        }
    }

    fn handle(&mut self, command: Command) -> Flow {
        match command {
            Command::Play(track) => self.play(track),
            Command::Queue(track, transition) => self.queue(track, transition),
            Command::Unqueue => self.queued = None,
            Command::Pause => self.pause_target = 0.0,
            Command::Resume => self.pause_target = 1.0,
            Command::Seek(seconds) => self.seek(seconds),
            Command::Stop => self.stop(),
            Command::Volume(volume) => self.volume = volume,
            Command::Dsp(settings) => self.chain.update(&settings),
            Command::Blend(a, b, ratio) => self.blend_to(a, b, ratio),
            Command::Quit => return Flow::Quit,
        }
        Flow::Go
    }

    fn play(&mut self, track: Track) {
        self.mixing = None;
        self.blend = None;
        self.analyzer.reset();
        self.emit(Event::Started {
            id: track.id.clone(),
        });
        self.current = Some(Deck::open(track, self.out.rate, 0.0));
    }

    /// A queued track that is already decoding from the same point keeps its deck;
    /// only the transition changes (a smart plan often arrives after the track was queued).
    fn queue(&mut self, track: Track, transition: Transition) {
        self.leave_blend();
        let entry = match &transition {
            Transition::Plan(plan) => plan.entry,
            _ => 0.0,
        };
        if let Some((deck, old)) = self.queued.as_mut()
            && deck.track == track
            && deck.start_s() == entry
        {
            *old = transition;
            return;
        }
        self.queued = Some((Deck::open(track, self.out.rate, entry), transition));
    }

    fn seek(&mut self, seconds: f64) {
        let Some(deck) = self.current.take() else {
            return;
        };
        self.mixing = None;
        self.analyzer.reset();
        self.current = Some(Deck::open(
            deck.track.clone(),
            self.out.rate,
            seconds.max(0.0),
        ));
    }

    fn stop(&mut self) {
        self.blend = None;
        self.current = None;
        self.queued = None;
        self.mixing = None;
        self.emit(Event::Idle);
    }

    /// Plays `a` and `b` together at `ratio`. Decks already playing either track keep
    /// playing, so moving between two neighbours never restarts them.
    fn blend_to(&mut self, a: Track, b: Track, ratio: f32) {
        let heard = match self.blend.as_ref() {
            Some(old) if old.a.track.id == a.id && old.b.track.id == b.id => old.heard(),
            Some(old) if old.a.track.id == b.id && old.b.track.id == a.id => 1.0 - old.heard(),
            _ => ratio,
        };

        let mut pool: Vec<Deck> = Vec::new();
        if let Some(old) = self.blend.take() {
            pool.extend([old.a, old.b]);
        }
        pool.extend(self.current.take());
        pool.extend(self.mixing.take().map(|mixing| mixing.outgoing));
        self.queued = None;

        let rate = self.out.rate;
        let mut take = |track: Track| match pool.iter().position(|deck| deck.track.id == track.id) {
            Some(index) => pool.swap_remove(index),
            None => Deck::open(track, rate, 0.0),
        };
        let (deck_a, deck_b) = (take(a), take(b));
        self.blend = Some(Blend::new(deck_a, deck_b, ratio, heard, rate));
    }

    /// A queued track after a blend follows the louder of the two.
    fn leave_blend(&mut self) {
        let Some(blend) = self.blend.take() else {
            return;
        };
        let louder = blend.louder().track.id.clone();
        let (a, b) = (blend.a, blend.b);
        self.current = Some(if a.track.id == louder { a } else { b });
    }

    /// Room in the ring, not too far ahead, and not paused to silence.
    fn wants_block(&mut self) -> bool {
        let channels = self.out.layout.channels();
        let ahead = self.ahead_frames() as f64 / f64::from(self.out.rate);
        let silent = self.pause_target == 0.0 && self.pause_gain == 0.0;
        !silent
            && self.out.ring.slots() >= BLOCK * channels
            && ahead < AHEAD_S
            && self.pace.allows(Instant::now())
    }

    fn ahead_frames(&self) -> usize {
        let capacity = self.out.ring.buffer().capacity();
        (capacity - self.out.ring.slots()) / self.out.layout.channels()
    }

    fn render_block(&mut self) {
        self.mix.fill(0.0);
        let mut done = 0;
        while done < BLOCK {
            let frames = self.segment(BLOCK - done);
            self.fill(done, frames);
            done += frames;
            self.advance(frames);
        }

        self.analyze();
        self.chain.process(&mut self.mix, &mut self.rendered);
        self.apply_gain();

        for sample in &self.rendered {
            // wants_block checked the room.
            let _ = self.out.ring.push(*sample);
        }
        self.pace.rendered(BLOCK);
    }

    /// Frames until something changes, at most `rest`.
    fn segment(&mut self, rest: usize) -> usize {
        if self.mixing.is_some() || self.blend.is_some() {
            return rest.min(MIX_STEP);
        }
        let (Some(start), Some(current)) = (self.mix_start(), self.current.as_ref()) else {
            return rest;
        };

        let until = ((start - current.position()) * f64::from(self.out.rate)).ceil();
        if until >= 1.0 {
            return rest.min(until as usize);
        }
        self.begin_mix();
        rest.min(MIX_STEP)
    }

    /// Seconds into the current track where the queued transition starts; none for gapless.
    fn mix_start(&self) -> Option<f64> {
        let (_, transition) = self.queued.as_ref()?;
        match transition {
            Transition::Gapless => None,
            Transition::Crossfade(seconds) => Some(self.current.as_ref()?.length()? - seconds),
            Transition::Now(_) => Some(self.current.as_ref()?.position()),
            Transition::Plan(plan) => Some(plan.start),
        }
    }

    fn begin_mix(&mut self) {
        let (Some(outgoing), Some((incoming, transition))) =
            (self.current.take(), self.queued.take())
        else {
            return;
        };
        let plan = match transition {
            Transition::Plan(plan) => plan,
            Transition::Crossfade(seconds) => {
                Plan::crossfade(outgoing.length().unwrap_or(0.0), seconds)
            }
            Transition::Now(seconds) => Plan::crossfade(outgoing.position() + seconds, seconds),
            Transition::Gapless => {
                self.current = Some(incoming);
                return;
            }
        };

        self.emit(Event::Mixing {
            from: outgoing.track.id.clone(),
            to: incoming.track.id.clone(),
        });
        self.emit(Event::Started {
            id: incoming.track.id.clone(),
        });

        let rate = self.out.rate;
        let (out_filter, in_filter) = (
            DeckFilter::new(rate, plan.bands),
            DeckFilter::new(rate, plan.bands),
        );
        self.mixing = Some(Mixing {
            outgoing,
            plan,
            t: 0.0,
            out_filter,
            in_filter,
        });
        self.current = Some(incoming);
    }

    /// Writes `frames` frames into the mix from `at`.
    fn fill(&mut self, at: usize, frames: usize) {
        let out = &mut self.mix[at * 2..(at + frames) * 2];
        if let Some(blend) = self.blend.as_mut() {
            blend.fill(
                out,
                &mut self.deck_a[..frames * 2],
                &mut self.deck_b[..frames * 2],
            );
            return;
        }
        let Some(current) = self.current.as_mut() else {
            return;
        };
        let Some(mixing) = self.mixing.as_mut() else {
            let got = current.read(1.0, out);
            scale(&mut out[..got * 2], db(current.track.gain_db));
            return;
        };

        let a = mixing.plan.outgoing_at(mixing.t);
        let b = mixing.plan.incoming_at(mixing.t);
        let (buf_a, buf_b) = (
            &mut self.deck_a[..frames * 2],
            &mut self.deck_b[..frames * 2],
        );
        buf_a.fill(0.0);
        buf_b.fill(0.0);

        mixing.outgoing.read(f64::from(a.speed), buf_a);
        mixing.out_filter.set(&a);
        mixing.out_filter.process(buf_a);
        current.read(f64::from(b.speed), buf_b);
        mixing.in_filter.set(&b);
        mixing.in_filter.process(buf_b);

        let gain_a = a.volume * db(mixing.outgoing.track.gain_db);
        let gain_b = b.volume * db(current.track.gain_db);
        for ((sample, x), y) in out.iter_mut().zip(buf_a.iter()).zip(buf_b.iter()) {
            *sample = x * gain_a + y * gain_b;
        }
    }

    /// After a segment: the mix moves on, ended or failed tracks make way.
    fn advance(&mut self, frames: usize) {
        if self.blend.is_some() {
            return;
        }
        // Something queued while nothing plays starts at once.
        if self.current.is_none() && self.queued.is_some() {
            self.next_track();
            return;
        }
        if let Some(mixing) = self.mixing.as_mut() {
            mixing.t += frames as f64 / f64::from(self.out.rate);
            if mixing.t >= mixing.plan.length || mixing.outgoing.finished() {
                let id = mixing.outgoing.track.id.clone();
                self.mixing = None;
                self.emit(Event::Ended { id });
            }
        }

        let Some(current) = self.current.as_ref() else {
            return;
        };
        if let Some(why) = current.failure() {
            let id = current.track.id.clone();
            self.emit(Event::Failed { id, why });
            self.next_track();
            return;
        }
        if current.finished() {
            let id = current.track.id.clone();
            self.emit(Event::Ended { id });
            self.next_track();
        }
    }

    /// The queued track takes over at once (gapless, or a mix that never got its start).
    fn next_track(&mut self) {
        self.current = None;
        let Some((deck, _)) = self.queued.take() else {
            self.emit(Event::Idle);
            return;
        };
        self.emit(Event::Started {
            id: deck.track.id.clone(),
        });
        self.current = Some(deck);
    }

    /// Measures the mix and keeps each window until the speaker plays it.
    fn analyze(&mut self) {
        let ahead = self.ahead_frames() + self.chain.latency();
        let device = Duration::from_micros(self.out.latency_us.load(Ordering::Relaxed));
        let due = Instant::now()
            + Duration::from_secs_f64(ahead as f64 / f64::from(self.out.rate))
            + device;

        let heard = &mut self.heard;
        self.analyzer
            .feed(&self.mix, |levels| heard.push_back((due, levels)));
    }

    fn release_levels(&mut self) {
        let now = Instant::now();
        while self.heard.front().is_some_and(|(due, _)| *due <= now) {
            if let Some((_, levels)) = self.heard.pop_front() {
                // A full channel means nobody reads fast enough; old levels are worthless.
                let _ = self.wires.levels.try_send(levels);
            }
        }
    }

    /// Volume and the pause ramp, per frame so a pause does not click.
    fn apply_gain(&mut self) {
        let channels = self.out.layout.channels();
        let step = 1.0 / (PAUSE_FADE_S * self.out.rate as f32);

        for frame in self.rendered.chunks_exact_mut(channels) {
            self.pause_gain = match self.pause_gain < self.pause_target {
                true => (self.pause_gain + step).min(self.pause_target),
                false => (self.pause_gain - step).max(self.pause_target),
            };
            let gain = self.volume * self.pause_gain;
            frame.iter_mut().for_each(|sample| *sample *= gain);
        }
    }

    /// Shows the player where playback stands. Never waits: a reader holding the status
    /// skips one update; ids are copied only when they change (no allocation per block).
    fn publish(&self) {
        let Ok(mut status) = self.wires.status.try_lock() else {
            return;
        };
        let heard = self
            .blend
            .as_ref()
            .map(Blend::louder)
            .or(self.current.as_ref());
        renew(
            &mut status.playing,
            heard.map(|deck| deck.track.id.as_str()),
        );
        renew(
            &mut status.queued,
            self.queued.as_ref().map(|(deck, _)| deck.track.id.as_str()),
        );
        status.position_s = heard.map_or(0.0, Deck::position);
        status.length_s = heard.and_then(Deck::length);
        status.paused = self.pause_target == 0.0;
        status.mixing = self
            .mixing
            .as_ref()
            .map(|m| (m.t / m.plan.length.max(f64::EPSILON)) as f32);
        status.rate = self.out.rate;
        status.layout = self.out.layout;
    }

    fn emit(&self, event: Event) {
        let _ = self.wires.events.send(event);
    }
}

fn scale(samples: &mut [f32], gain: f32) {
    samples.iter_mut().for_each(|sample| *sample *= gain);
}

/// Sets `slot` to `id`, allocating only when it differs.
fn renew(slot: &mut Option<String>, id: Option<&str>) {
    if slot.as_deref() == id {
        return;
    }
    *slot = id.map(str::to_string);
}
