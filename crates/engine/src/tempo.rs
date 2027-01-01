//! Faster or slower at the same pitch (Signalsmith Stretch): over all that sounds (the tempo
//! control; the stage goes on in the sources' own time, so begins, plans and seams stay where
//! they are), and over one song while a plan bends its tempo (`stage::bend`).
//!
//! ```text
//!  stage ─ song blocks ─▶ queue ─▶ stretcher ─▶ output blocks
//!                         [ history │ unread ]
//!                                   ▲ read
//! ```
//! The stretcher takes `lag` song frames more than what is heard: the position is told that
//! much earlier. At [`NORMAL`] the queue is passed by (or, right after another tempo, played
//! out bit for bit). Nothing here allocates after `new`.
//!
//! Into the stretcher and out of it the two signals differ in phase. They join by a short
//! fade, shifted to where they agree best. Both take much of the song at once: until the
//! decks hold that much, a start waits in silence and a change waits with the old tempo.
//!
//! ```text
//!  old   ━━━━━━╲                 (what would have played on)
//!  new   ··d··· ╱━━━━━━━━━━━     (from its frame d, the best match)
//! ```

use signalsmith_stretch::Stretch;

pub const NORMAL: f64 = 1.0;
pub const SLOWEST: f64 = 0.5;
pub const FASTEST: f64 = 2.0;

/// Seconds of the fade into and out of the stretcher.
const FADE_S: f64 = 0.02;
/// Seconds the new signal may be shifted to meet the old one: a period of 100 Hz.
const SEARCH_S: f64 = 0.01;
/// Frames a second the first, rough search for that shift looks at.
const ROUGH_HZ: u32 = 12_000;
/// The longest a start or a change waits for the decks, in seconds: a song still loading
/// plays with what there is.
const PATIENCE_S: f64 = 0.3;
/// Above this a moved pitch moves by as many Hz as here, not by the whole factor: cymbals
/// and hisses sound closer to what they were (owner, after listening, 01.01.2027).
const TONAL_HZ: f64 = 8_000.0;

/// What the next block does.
#[derive(PartialEq)]
pub(crate) enum Turn {
    Plays,
    /// Silence, and the song stands: the decks do not hold what priming takes.
    Rests,
}

pub(crate) struct Tempo {
    stretch: Stretch,
    /// `TONAL_HZ` as a share of the rate.
    tonal: f32,
    /// Song seconds per second heard, as it plays and as it was asked for.
    ratio: f64,
    wanted: f64,
    /// Interleaved stereo song frames.
    queue: Vec<f32>,
    /// The first frame the stretcher has not taken.
    read: usize,
    /// The stretcher holds the music up to `read`.
    primed: bool,
    /// Song frames in the output the stretcher has made and not given out: after a change
    /// of tempo, some of both.
    spread: f64,
    /// Song frames ever pushed: the count `heard` goes by.
    pushed: u64,
    /// Every how many frames the rough search for a join looks.
    rough: usize,
    /// Frames the new side of a join starts before the frame heard: 0 lets it lag behind
    /// by up to the whole search, half of it centres the error.
    early: usize,
    /// The share of a song frame still owed.
    owed: f64,
    /// What priming renders and nobody hears.
    discard: Vec<f32>,
    /// The two sides of a join.
    old: Vec<f32>,
    new: Vec<f32>,
    /// The joined frames, heard before anything else; `tail_at`: the samples already out.
    tail: Vec<f32>,
    tail_at: usize,
    block: usize,
    /// The change asked for waits for the decks.
    held_back: bool,
    /// Output frames waited so far, and the most.
    waited: usize,
    patience: usize,
}

impl Tempo {
    /// For output blocks of `block` frames at `rate`.
    pub(crate) fn new(rate: u32, block: usize) -> Tempo {
        let stretch = Stretch::preset_default(2, rate);
        let discard = vec![0.0; stretch.output_latency() * 2];
        let lag = lag_at(&stretch, FASTEST);
        let fade = (FADE_S * f64::from(rate)) as usize;
        let joined = fade + (SEARCH_S * f64::from(rate)) as usize;
        // History to go back to, and what priming, a join and a fastest block take.
        let frames = 2 * lag + 2 * (2 * fade + joined) + 4 * block;
        Tempo {
            stretch,
            tonal: (TONAL_HZ / f64::from(rate)) as f32,
            ratio: NORMAL,
            wanted: NORMAL,
            queue: Vec::with_capacity(frames * 2),
            read: 0,
            primed: false,
            spread: 0.0,
            pushed: 0,
            rough: (rate / ROUGH_HZ).max(1) as usize,
            early: 0,
            owed: 0.0,
            discard,
            old: vec![0.0; fade * 2],
            new: vec![0.0; joined * 2],
            tail: Vec::with_capacity(joined * 2),
            tail_at: 0,
            block,
            held_back: false,
            waited: 0,
            patience: (PATIENCE_S * f64::from(rate)) as usize,
        }
    }

    /// Its joins keep the song within half the search of where it was: for a song that
    /// must stay on another's beat.
    pub(crate) fn on_the_beat(mut self) -> Tempo {
        self.early = self.history() / 2;
        self
    }

    /// Frames that must have gone out at [`NORMAL`] before a join can go back on them.
    pub(crate) fn history(&self) -> usize {
        (self.new.len() - self.old.len()) / 2
    }

    /// Frames from a tempo going in to it being heard.
    pub(crate) fn ahead(&self) -> usize {
        self.stretch.output_latency()
    }

    /// Song frames a start at `ratio` takes for a block of `frames`, or going into the
    /// stretcher from [`NORMAL`].
    pub(crate) fn takes_to_start(&self, ratio: f64, frames: usize) -> usize {
        let start = lag_at(&self.stretch, ratio) + (frames as f64 * FASTEST) as usize;
        start.max(self.join_takes(frames))
    }

    /// The same tempo at another rate, with nothing held.
    pub(crate) fn anew(&self, rate: u32) -> Tempo {
        let mut tempo = Tempo::new(rate, self.block);
        tempo.ratio = self.wanted;
        tempo.wanted = self.wanted;
        tempo
    }

    /// Heard from the next block on.
    pub(crate) fn set(&mut self, ratio: f64) {
        self.wanted = match ratio.is_finite() {
            true => ratio.clamp(SLOWEST, FASTEST),
            false => NORMAL,
        };
    }

    /// Its pitch from what is made next on, apart from the tempo: a factor on the
    /// frequencies. Only what the stretcher plays has it.
    pub(crate) fn set_pitch(&mut self, factor: f64) {
        self.stretch
            .set_transpose_factor(factor as f32, Some(self.tonal));
    }

    /// Drops what it holds: something else is heard next.
    pub(crate) fn clear(&mut self) {
        self.queue.clear();
        self.tail.clear();
        self.tail_at = 0;
        self.read = 0;
        self.primed = false;
        self.owed = 0.0;
        self.ratio = self.wanted;
        self.held_back = false;
        self.waited = 0;
    }

    /// The song frames not heard yet, `outputs` frames of what it gave out still among
    /// them: for another stretcher to go on with.
    pub(crate) fn unheard(&self, outputs: usize) -> &[f32] {
        let back = self.held() + (outputs as f64 * self.ratio).round() as usize;
        &self.queue[self.queue.len().saturating_sub(back * 2)..]
    }

    /// Normal and empty: the music goes past it.
    pub(crate) fn idle(&self) -> bool {
        let normal = self.ratio == NORMAL && self.wanted == NORMAL;
        normal && self.unread() == 0 && self.joined() == 0
    }

    /// Song seconds per second heard.
    pub(crate) fn ratio(&self) -> f64 {
        self.ratio
    }

    /// Song frames that went in and are not heard yet.
    pub(crate) fn held(&self) -> usize {
        let joined = (self.joined() as f64 * self.ratio).round() as usize;
        self.unread() + self.lag() + joined
    }

    /// Song frames that ever went in.
    pub(crate) fn pushed(&self) -> u64 {
        self.pushed
    }

    /// Song frames that ever went in and are heard by now: all of them once it is empty.
    pub(crate) fn heard(&self) -> u64 {
        self.pushed.saturating_sub(self.held() as u64)
    }

    /// `song` frames as heard at this tempo.
    pub(crate) fn output_frames(&self, song: usize) -> usize {
        (song as f64 / self.ratio).ceil() as usize
    }

    /// Whether the block of `frames` can be played, asked before `wants`. `stocked` says
    /// whether the decks hold that many song frames.
    pub(crate) fn turn(&mut self, frames: usize, stocked: impl Fn(usize) -> bool) -> Turn {
        self.held_back = false;
        let starts = self.ratio != NORMAL && !self.primed;
        let takes = match (starts, self.joins() && self.joined() == 0) {
            (true, _) => lag_at(&self.stretch, self.wanted) + (frames as f64 * FASTEST) as usize,
            (false, true) => self.join_takes(frames),
            (false, false) => return Turn::Plays,
        };
        if stocked(takes) || self.waited >= self.patience {
            self.waited = 0;
            return Turn::Plays;
        }
        self.waited += frames;
        if starts {
            return Turn::Rests;
        }
        self.held_back = true;
        Turn::Plays
    }

    /// The frames left of the stretched past, once they are less than a block of `frames`:
    /// they go out, the rest of the block comes straight from the song, and the music passes
    /// by again.
    pub(crate) fn rest(&self, frames: usize) -> Option<usize> {
        let normal = self.ratio == NORMAL && self.wanted == NORMAL;
        let last = normal && self.joined() == 0 && self.unread() < frames;
        last.then(|| self.unread())
    }

    /// Those frames, into the front of `out`.
    pub(crate) fn drain(&mut self, out: &mut [f32]) {
        let frames = self.unread();
        out[..frames * 2].copy_from_slice(&self.queue[self.read * 2..]);
        self.read += frames;
    }

    /// The tempo the next block goes to.
    fn aim(&self) -> f64 {
        match self.held_back {
            true => self.ratio,
            false => self.wanted,
        }
    }

    /// Both sides of a join and the rest of the block, all at the fastest.
    fn join_takes(&self, frames: usize) -> usize {
        let outputs = (self.old.len() + self.new.len()) / 2 + frames;
        lag_at(&self.stretch, FASTEST) + (outputs as f64 * FASTEST) as usize
    }

    /// Whether `pull` of `frames` needs more than the queue holds.
    pub(crate) fn wants(&self, frames: usize) -> bool {
        if self.joins() {
            return self.unread() < self.join_takes(frames);
        }
        let frames = frames.saturating_sub(self.joined());
        let aim = self.aim();
        if aim == NORMAL {
            return self.unread() < frames;
        }
        let prime = match self.primed {
            true => 0,
            false => lag_at(&self.stretch, aim),
        };
        let takes = (self.owed + frames as f64 * aim) as usize;
        self.unread() < prime + takes
    }

    pub(crate) fn push(&mut self, song: &[f32]) {
        // Room: the oldest history goes.
        if self.queue.len() + song.len() > self.queue.capacity() {
            let gone = self.read.saturating_sub(lag_at(&self.stretch, FASTEST));
            self.queue.copy_within(gone * 2.., 0);
            self.queue.truncate(self.queue.len() - gone * 2);
            self.read -= gone;
        }
        self.queue.extend_from_slice(song);
        self.pushed += (song.len() / 2) as u64;
    }

    /// The next output frames; `wants` said no before.
    pub(crate) fn pull(&mut self, out: &mut [f32]) {
        self.retune();
        let from_tail = out.len().min(self.tail.len() - self.tail_at);
        let (joined, rest) = out.split_at_mut(from_tail);
        joined.copy_from_slice(&self.tail[self.tail_at..self.tail_at + from_tail]);
        self.tail_at += from_tail;
        if !rest.is_empty() {
            self.play(rest);
        }
    }

    /// The next frames at the tempo that plays.
    fn play(&mut self, out: &mut [f32]) {
        let frames = out.len() / 2;
        if self.ratio == NORMAL {
            let from = self.read * 2;
            out.copy_from_slice(&self.queue[from..from + out.len()]);
            self.read += frames;
            return;
        }
        if !self.primed {
            self.prime();
        }
        let take = self.takes(frames);
        self.owed += frames as f64 * self.ratio - take as f64;
        let from = self.read * 2;
        self.stretch
            .process(&self.queue[from..from + take * 2], out);
        self.read += take;
        self.carry(frames);
    }

    /// Whether the tempo asked for goes into the stretcher or out of it.
    fn joins(&self) -> bool {
        let aim = self.aim();
        self.ratio != aim && (self.ratio == NORMAL || aim == NORMAL)
    }

    /// Takes the tempo asked for. Between two others the stretcher goes on by itself.
    fn retune(&mut self) {
        // Nothing of the stretcher was heard yet: there is nothing to join.
        let unheard = self.ratio != NORMAL && !self.primed;
        if !self.joins() || unheard {
            self.ratio = self.aim();
            return;
        }
        // One join after the other.
        if self.joined() > 0 {
            return;
        }
        let heard = self.read - self.lag().min(self.read);
        let mut old = std::mem::take(&mut self.old);
        self.play(&mut old);

        self.read = heard.saturating_sub(self.early);
        self.primed = false;
        self.ratio = self.aim();
        let mut new = std::mem::take(&mut self.new);
        self.play(&mut new);

        let shift = best_match(&old, &new, self.rough);
        self.tail.clear();
        self.tail.extend_from_slice(&new[shift * 2..]);
        self.tail_at = 0;
        let fade = old.len() / 2;
        for (index, (joined, was)) in self.tail.iter_mut().zip(&old).enumerate() {
            let share = (index / 2) as f32 / fade as f32;
            *joined = was + (*joined - was) * share;
        }
        self.old = old;
        self.new = new;
    }

    /// Output frames of the join still to be heard.
    fn joined(&self) -> usize {
        (self.tail.len() - self.tail_at) / 2
    }

    /// Fills the stretcher so that its next frame out is the queue's next frame: without
    /// this a start or a seek would be late by its latency.
    fn prime(&mut self) {
        self.stretch.reset();
        self.owed = 0.0;

        let before = self.stretch.input_latency();
        let from = self.read * 2;
        self.stretch
            .seek(&self.queue[from..from + before * 2], self.ratio);
        self.read += before;

        let ahead = lag_at(&self.stretch, self.ratio) - before;
        let from = self.read * 2;
        self.stretch
            .process(&self.queue[from..from + ahead * 2], &mut self.discard);
        self.read += ahead;
        self.spread = self.stretch.output_latency() as f64 * self.ratio;
        self.primed = true;
    }

    /// `frames` went out of the stretcher's output and as many came in at this tempo. So
    /// what it holds changes bit by bit, and the position never goes back.
    fn carry(&mut self, frames: usize) {
        let room = self.stretch.output_latency() as f64;
        let moved = (frames as f64).min(room);
        self.spread += moved * (self.ratio - self.spread / room);
    }

    fn takes(&self, frames: usize) -> usize {
        (self.owed + frames as f64 * self.ratio).max(0.0) as usize
    }

    fn unread(&self) -> usize {
        self.queue.len() / 2 - self.read
    }

    fn lag(&self) -> usize {
        match self.primed {
            true => self.stretch.input_latency() + self.spread.round() as usize,
            false => 0,
        }
    }
}

/// The frame of `new` from where it is most like `old` (both interleaved stereo). Searched
/// roughly first, at every `rough`th frame and shift, then to the frame around that: whole,
/// the search would take several blocks' time at high rates.
fn best_match(old: &[f32], new: &[f32], rough: usize) -> usize {
    let last = (new.len() - old.len()) / 2;
    let likeness = |shift: usize, every: usize| {
        let there = &new[shift * 2..shift * 2 + old.len()];
        let (mut both, mut energy) = (0.0, f32::EPSILON);
        let pairs = old.as_chunks::<2>().0.iter().zip(there.as_chunks::<2>().0);
        for (was, is) in pairs.step_by(every) {
            both += was[0] * is[0] + was[1] * is[1];
            energy += is[0] * is[0] + is[1] * is[1];
        }
        both / energy.sqrt()
    };
    let best = |shifts: std::iter::StepBy<std::ops::RangeInclusive<usize>>, every: usize| {
        shifts
            .map(|shift| (shift, likeness(shift, every)))
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .map_or(0, |(shift, _)| shift)
    };
    let near = best((0..=last).step_by(rough), rough);
    let around = near.saturating_sub(rough - 1)..=(near + rough - 1).min(last);
    best(around.step_by(1), 1)
}

/// Song frames the stretcher takes beyond the one heard.
fn lag_at(stretch: &Stretch, ratio: f64) -> usize {
    stretch.input_latency() + (stretch.output_latency() as f64 * ratio).round() as usize
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: u32 = 48_000;
    const BLOCK: usize = 512;

    /// The queue is made whole at once: the render thread must not allocate.
    #[test]
    fn the_queue_never_grows() {
        let mut tempo = Tempo::new(RATE, BLOCK);
        let room = tempo.queue.capacity();
        let song = vec![0.1; BLOCK * 2];
        let mut out = vec![0.0; BLOCK * 2];
        for ratio in [2.0, 0.5, 1.0, 2.0, 1.0, 1.05, 2.0] {
            tempo.set(ratio);
            for _ in 0..50 {
                while tempo.wants(BLOCK) {
                    tempo.push(&song);
                }
                tempo.pull(&mut out);
            }
        }
        assert_eq!(tempo.queue.capacity(), room);
    }
}
