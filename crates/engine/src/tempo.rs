//! Faster or slower at the same pitch (Signalsmith Stretch), over all that sounds. The stage
//! goes on in the sources' own time, so begins, plans and seams stay where they are.
//!
//! ```text
//!  stage ─ song blocks ─▶ queue ─▶ stretcher ─▶ output blocks
//!                         [ history │ unread ]
//!                                   ▲ read
//! ```
//! The stretcher takes `lag` song frames more than what is heard: the position is told that
//! much earlier. At [`NORMAL`] the queue is passed by (or, right after another tempo, played
//! out bit for bit). Nothing here allocates after `new`.

use signalsmith_stretch::Stretch;

pub const NORMAL: f64 = 1.0;
pub const SLOWEST: f64 = 0.5;
pub const FASTEST: f64 = 2.0;

pub(crate) struct Tempo {
    stretch: Stretch,
    /// Song seconds per second heard.
    ratio: f64,
    /// Interleaved stereo song frames.
    queue: Vec<f32>,
    /// The first frame the stretcher has not taken.
    read: usize,
    /// The stretcher holds the music up to `read`.
    primed: bool,
    /// The share of a song frame still owed.
    owed: f64,
    /// What priming renders and nobody hears.
    discard: Vec<f32>,
    block: usize,
}

impl Tempo {
    /// For output blocks of `block` frames at `rate`.
    pub(crate) fn new(rate: u32, block: usize) -> Tempo {
        let stretch = Stretch::preset_default(2, rate);
        let discard = vec![0.0; stretch.output_latency() * 2];
        let lag = lag_at(&stretch, FASTEST);
        // History to go back to, and what priming and a fastest block take.
        let frames = 2 * lag + 4 * block;
        Tempo {
            stretch,
            ratio: NORMAL,
            queue: Vec::with_capacity(frames * 2),
            read: 0,
            primed: false,
            owed: 0.0,
            discard,
            block,
        }
    }

    /// The same tempo at another rate, with nothing held.
    pub(crate) fn anew(&self, rate: u32) -> Tempo {
        let mut tempo = Tempo::new(rate, self.block);
        tempo.ratio = self.ratio;
        tempo
    }

    pub(crate) fn set(&mut self, ratio: f64) {
        let ratio = match ratio.is_finite() {
            true => ratio.clamp(SLOWEST, FASTEST),
            false => NORMAL,
        };
        // Back to normal: what the stretcher took and was not heard plays again, as it is.
        if ratio == NORMAL && self.primed {
            self.read -= self.lag().min(self.read);
            self.primed = false;
        }
        self.ratio = ratio;
    }

    /// Drops what it holds: something else is heard next.
    pub(crate) fn clear(&mut self) {
        self.queue.clear();
        self.read = 0;
        self.primed = false;
        self.owed = 0.0;
    }

    /// Normal and empty: the music goes past it.
    pub(crate) fn idle(&self) -> bool {
        self.ratio == NORMAL && self.unread() == 0
    }

    /// Song frames that went in and are not heard yet.
    pub(crate) fn held(&self) -> usize {
        self.unread() + self.lag()
    }

    /// `song` frames as heard at this tempo.
    pub(crate) fn output_frames(&self, song: usize) -> usize {
        (song as f64 / self.ratio).ceil() as usize
    }

    /// Whether `pull` of `frames` needs more than the queue holds.
    pub(crate) fn wants(&self, frames: usize) -> bool {
        if self.ratio == NORMAL {
            return self.unread() < frames;
        }
        let prime = match self.primed {
            true => 0,
            false => lag_at(&self.stretch, self.ratio),
        };
        self.unread() < prime + self.takes(frames)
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
    }

    /// The next output frames; `wants` said no before.
    pub(crate) fn pull(&mut self, out: &mut [f32]) {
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
        self.primed = true;
    }

    fn takes(&self, frames: usize) -> usize {
        (self.owed + frames as f64 * self.ratio).max(0.0) as usize
    }

    fn unread(&self) -> usize {
        self.queue.len() / 2 - self.read
    }

    fn lag(&self) -> usize {
        match self.primed {
            true => lag_at(&self.stretch, self.ratio),
            false => 0,
        }
    }
}

/// Song frames the stretcher takes beyond the one heard.
fn lag_at(stretch: &Stretch, ratio: f64) -> usize {
    stretch.input_latency() + (stretch.output_latency() as f64 * ratio).round() as usize
}
