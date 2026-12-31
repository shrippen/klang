//! A song a plan plays faster or slower at its own pitch, or moves in pitch at its own
//! tempo, or both: its deck is read as it is and the stretcher takes from it as much as the
//! curve says. The beats stay where the plan
//! puts them: the stretcher is given the curve as far ahead as it is late, and reads the
//! deck ahead by what it holds.
//!
//! ```text
//!  deck ─ read(1) ─▶ Tempo(curve) ─▶ chunk ─▶ segments ─▶ strip, EQ, level
//!                                    │
//!        song as it is ─ join ─▶ stretched ─ join ─▶ as it is ─▶ deck alone
//! ```
//! All stretchers are made with the stage: nothing here allocates while rendering.

use crate::deck::{Deck, cubic};
use crate::mix::BLOCK;
use crate::scene::{Ramp, Side};
use crate::tempo::{NORMAL, Tempo};

/// Songs a plan bends at once: the one going out, the one coming in, and as many of a mix
/// before that is still on its way out.
const STRETCHERS: usize = 4;
/// Speeds this close to 1 (0.2 cent) are left to the deck.
const BENT: f32 = 1e-4;
/// The least a stretcher is off normal: at exactly 1 it would leave and join again.
const OFF_NORMAL: f64 = 1e-9;

/// What a plan asks of a song's stretcher for the block to come.
#[derive(Debug, Clone, Copy)]
pub(super) struct Want {
    /// Song seconds per second heard.
    pub(super) tempo: f64,
    /// The factor on its frequencies.
    pub(super) pitch: f64,
}

/// A source's hold on a stretcher.
#[derive(Debug, Clone, Copy)]
pub(super) struct Bent {
    /// Its place in the stage's pool.
    pub(super) slot: usize,
    /// The song's last frame has been heard.
    pub(super) over: bool,
}

/// Seconds into its plan `ramp` needs a stretcher: up to where its values stay plain.
pub(super) fn needed_s(ramp: &Ramp) -> f64 {
    let curves = match ramp.side {
        Side::Outgoing => &ramp.plan.outgoing,
        Side::Incoming => &ramp.plan.incoming,
    };
    let last = curves
        .speed
        .iter()
        .rposition(|speed| (speed - 1.0).abs() > BENT);
    last.map_or(0.0, |last| (last + 1) as f64 * ramp.plan.step)
}

/// What became of a call to [`Bend::play`].
pub(super) struct Played {
    /// Frames written.
    pub(super) frames: usize,
    /// Song frames they were.
    pub(super) moved: f64,
    pub(super) end: End,
}

pub(super) enum End {
    /// Fewer frames than asked: the deck is behind.
    Goes,
    /// The song has been heard to its last frame.
    Over,
    /// Everything it held is out: the deck goes on alone.
    Released,
}

/// Seconds a file that ends while stretched fades out.
const END_FADE_S: f64 = 0.003;

pub(super) struct Bend {
    tempo: Tempo,
    /// Deck frames on their way in.
    song: Vec<f32>,
    /// What came out and is not given on: from `given` to `held`, in frames.
    chunk: Vec<f32>,
    given: usize,
    held: usize,
    /// The next chunk is the song as it is, for the join to go back on.
    joining: bool,
    /// The stretcher is empty; the chunk is the last.
    released: bool,
    /// Silent frames pushed past the song's end.
    flushed: usize,
    /// Frames the fade at the file's end takes.
    end_fade: f64,
}

/// The stage's stretchers for `rate`.
pub(super) fn pool(rate: u32) -> Vec<Bend> {
    (0..STRETCHERS).map(|_| Bend::new(rate)).collect()
}

impl Bend {
    fn new(rate: u32) -> Bend {
        let tempo = Tempo::new(rate, BLOCK).on_the_beat();
        let chunk = BLOCK.max(tempo.history());
        Bend {
            tempo,
            song: vec![0.0; BLOCK * 2],
            chunk: vec![0.0; chunk * 2],
            given: 0,
            held: 0,
            joining: false,
            released: false,
            flushed: 0,
            end_fade: END_FADE_S * f64::from(rate),
        }
    }

    pub(super) fn ahead(&self) -> usize {
        self.tempo.ahead()
    }

    /// Deck frames it takes to begin with what is wanted.
    pub(super) fn takes(&self, want: Want) -> usize {
        self.tempo.history() + self.tempo.takes_to_start(want.tempo, BLOCK)
    }

    /// Begins with a song nothing was heard of: its first frame out is the deck's next.
    pub(super) fn start(&mut self, want: Want) {
        self.reset();
        self.tempo.set_pitch(want.pitch);
        self.tempo.set(off_normal(want.tempo));
        self.tempo.clear();
    }

    /// Goes into the stretcher out of a song that is heard.
    pub(super) fn join(&mut self) {
        self.reset();
        self.tempo.set(NORMAL);
        self.tempo.clear();
        self.joining = true;
    }

    /// Goes on where `old` stands after the output's rate changed from `was` to `rate`:
    /// what was not heard yet, converted, starts anew. The deck plays on behind it, full:
    /// no gap, and the pitch stays.
    pub(super) fn take_over(&mut self, old: &Bend, was: u32, rate: u32, want: Option<Want>) {
        let waiting = &old.chunk[old.given * 2..old.held * 2];
        // Drained, the chunk is all there is; else the queue still holds what it was
        // made of.
        let unheard = match old.released {
            true => waiting,
            false => old.tempo.unheard(waiting.len() / 2),
        };
        let carried = converted(unheard, was, rate);

        self.reset();
        self.flushed = (old.flushed as u64 * u64::from(rate) / u64::from(was)) as usize;
        self.tempo.set_pitch(want.map_or(NORMAL, |want| want.pitch));
        self.tempo
            .set(want.map_or(NORMAL, |want| off_normal(want.tempo)));
        self.tempo.clear();
        for block in carried.chunks(BLOCK * 2) {
            self.tempo.push(block);
        }
    }

    fn reset(&mut self) {
        self.tempo.set_pitch(NORMAL);
        self.given = 0;
        self.held = 0;
        self.joining = false;
        self.released = false;
        self.flushed = 0;
    }

    /// Fills `out` from `deck`. `plan` says for a frame of `out` the speed heard there and
    /// what the stretcher is wanted to do from there on.
    pub(super) fn play(
        &mut self,
        deck: &mut Deck,
        out: &mut [f32],
        plan: impl Fn(usize) -> (f64, Option<Want>),
    ) -> Played {
        let frames = out.len() / 2;
        let mut played = Played {
            frames: 0,
            moved: 0.0,
            end: End::Goes,
        };
        while played.frames < frames {
            let done = played.frames;
            if self.given == self.held {
                if self.released {
                    played.end = End::Released;
                    break;
                }
                if !self.fill(deck, plan(done).1) {
                    break;
                }
            }

            let mut count = (frames - done).min(self.held - self.given);
            let speed = plan(done + count / 2).0;
            // Frames of `out` still to come, once the file is through.
            let mut ending = None;
            if deck.finished() {
                let left = self.left(speed) / speed;
                count = count.min(left.ceil().max(0.0) as usize);
                ending = (!self.released).then_some(left);
                if count == 0 {
                    played.end = End::Over;
                    break;
                }
            }
            let from = self.given * 2;
            out[done * 2..(done + count) * 2].copy_from_slice(&self.chunk[from..from + count * 2]);
            if let Some(left) = ending {
                fade_out(&mut out[done * 2..(done + count) * 2], left, self.end_fade);
            }
            self.given += count;
            played.moved += count as f64 * speed;
            played.frames += count;
        }
        played
    }

    /// Song frames still to be heard of a deck that is through: what waits in the chunk,
    /// played at `speed`, and in the stretcher, wherever its joins put it.
    fn left(&self, speed: f64) -> f64 {
        let waiting = (self.held - self.given) as f64 * speed;
        (waiting + self.tempo.held() as f64 - self.flushed as f64).max(0.0)
    }

    /// The next chunk; false while the deck has nothing to give: the song stands.
    fn fill(&mut self, deck: &mut Deck, want: Option<Want>) -> bool {
        let chunk = match self.joining {
            true => self.tempo.history(),
            false => BLOCK,
        };
        if !self.joining {
            let tempo = want.map_or(NORMAL, |want| off_normal(want.tempo));
            self.tempo.set(tempo);
            self.tempo.set_pitch(want.map_or(NORMAL, |want| want.pitch));
            // Back at normal with less than a chunk left: that, and the deck's own.
            if let Some(left) = self.tempo.rest(chunk) {
                return self.drain(deck, left, chunk);
            }
        }

        while self.tempo.wants(chunk) {
            let read = deck.read(NORMAL, &mut self.song);
            if read == 0 && !deck.finished() {
                return false;
            }
            // Past its end silence pushes the last of it out of the stretcher.
            let pushed = match read {
                0 => {
                    self.flushed += BLOCK;
                    self.song.fill(0.0);
                    BLOCK
                }
                read => read,
            };
            self.tempo.push(&self.song[..pushed * 2]);
        }
        self.tempo.pull(&mut self.chunk[..chunk * 2]);
        self.joining = false;
        self.given = 0;
        self.held = chunk;
        true
    }

    fn drain(&mut self, deck: &mut Deck, left: usize, chunk: usize) -> bool {
        self.tempo.drain(&mut self.chunk);
        let read = deck.read(NORMAL, &mut self.chunk[left * 2..chunk * 2]);
        self.released = true;
        self.given = 0;
        self.held = left + read;
        true
    }
}

/// The stretcher does not end on the file's last sample: the last `over` frames of the
/// `left` ones fade to silence. `out` begins the `left`.
fn fade_out(out: &mut [f32], left: f64, over: f64) {
    for (index, frame) in out.as_chunks_mut::<2>().0.iter_mut().enumerate() {
        let gain = ((left - index as f64 - 1.0) / over).clamp(0.0, 1.0) as f32;
        frame[0] *= gain;
        frame[1] *= gain;
    }
}

/// Interleaved stereo at `was` Hz, at `rate`.
fn converted(song: &[f32], was: u32, rate: u32) -> Vec<f32> {
    let frames = song.as_chunks::<2>().0;
    let Some(last) = frames.len().checked_sub(1) else {
        return Vec::new();
    };
    let step = f64::from(was) / f64::from(rate);
    let count = (frames.len() as f64 / step) as usize;
    let tap = |at: usize| frames[at.min(last)];
    (0..count)
        .flat_map(|index| {
            let at = index as f64 * step;
            let from = at as usize;
            let taps = [
                tap(from.saturating_sub(1)),
                tap(from),
                tap(from + 1),
                tap(from + 2),
            ];
            cubic(&taps, at.fract() as f32)
        })
        .collect()
}

fn off_normal(tempo: f64) -> f64 {
    match tempo == NORMAL {
        true => NORMAL + OFF_NORMAL,
        false => tempo,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::counting::allocations;
    use crate::deck::{Decoding, Opener};
    use crate::testwav::{RATE, clicks, tone_at, tone_into};

    /// A deck of `path` with all of it decoded or a good second ahead.
    fn deck(path: std::path::PathBuf) -> Deck {
        let track = crate::Track {
            id: "a".into(),
            path,
            gain_db: 0.0,
            length_s: None,
            growing: None,
            stream: None,
        };
        let opener = Opener {
            rate: RATE,
            decoding: Decoding::Inline,
        };
        opener.open(track, 0.0)
    }

    /// Starting, joining, playing and leaving make no allocation: all is made with the
    /// stretcher.
    #[test]
    fn a_stretcher_allocates_nothing_while_it_plays() {
        let dir = tempfile::tempdir().unwrap();
        let track = crate::Track {
            id: "a".into(),
            path: tone_at(dir.path(), "a", 4, 440.0),
            gain_db: 0.0,
            length_s: None,
            growing: None,
            stream: None,
        };
        // Decoded by the pool: what that allocates is not this thread's.
        let mut deck = Deck::open(track, RATE, 0.0);
        let mut bend = Bend::new(RATE);
        let mut out = vec![0.0; BLOCK * 2];
        while !deck.stocked(RATE as usize / 2) {
            std::thread::sleep(std::time::Duration::from_millis(5));
        }

        let before = allocations();
        let want = Want {
            tempo: 1.05,
            pitch: NORMAL,
        };
        bend.start(want);
        for block in 0..40 {
            let want = (block < 20).then_some(want);
            bend.play(&mut deck, &mut out, |_| (1.0, want));
        }
        bend.join();
        bend.play(&mut deck, &mut out, |_| {
            (
                1.0,
                Some(Want {
                    tempo: 0.95,
                    pitch: NORMAL,
                }),
            )
        });
        bend.play(&mut deck, &mut out, |_| {
            (
                1.0,
                Some(Want {
                    tempo: 0.95,
                    pitch: NORMAL,
                }),
            )
        });
        let made = allocations() - before;

        assert_eq!(made, 0, "playing allocated {made} times");
        assert!(out.iter().any(|sample| *sample != 0.0), "nothing heard");
    }

    /// A deck opened before the output's rate rose a lot holds less in frames of the new
    /// rate than it must give, but enough of its own: it can still be stretched.
    #[test]
    fn a_full_deck_of_a_lower_rate_is_stocked_for_a_stretcher() {
        const OPENED: u32 = 44_100;
        const NOW: u32 = 192_000;
        let dir = tempfile::tempdir().unwrap();
        let track = crate::Track {
            id: "a".into(),
            path: tone_at(dir.path(), "a", 4, 440.0),
            gain_db: 0.0,
            length_s: None,
            growing: None,
            stream: None,
        };
        let mut deck = Deck::open(track, OPENED, 0.0);
        deck.play_at(NOW);
        // Time enough for the pool to fill its ring, a second of the file.
        std::thread::sleep(std::time::Duration::from_secs(1));

        let takes = Bend::new(NOW).takes(Want {
            tempo: 1.05,
            pitch: NORMAL,
        });
        assert!(deck.stocked(takes), "{takes} frames");
    }

    /// A song that ends while it is stretched is heard to its last frame: as far after a
    /// click near its end as the song says, wherever the join put it.
    #[test]
    fn a_stretched_song_ends_where_its_file_ends() {
        const TEMPO: f64 = 1.05;
        /// The click lies this many seconds before the end.
        const BEFORE_S: f64 = 1.0;
        const MOST_S: f64 = 0.0015;
        let dir = tempfile::tempdir().unwrap();
        for hz in [230.0, 330.0, 440.0, 550.0, 610.0] {
            let path = clicks(dir.path(), "a", 3, 1, &[3.0 - BEFORE_S]);
            tone_into(&path, 0, hz);
            let mut deck = deck(path);
            let mut bend = Bend::new(RATE);
            let want = Want {
                tempo: TEMPO,
                pitch: NORMAL,
            };
            bend.join();

            let (mut heard, mut out) = (Vec::new(), vec![0.0; BLOCK * 2]);
            loop {
                let played = bend.play(&mut deck, &mut out, |_| (TEMPO, Some(want)));
                heard.extend_from_slice(&out[..played.frames * 2]);
                if matches!(played.end, End::Over) {
                    break;
                }
                assert!(heard.len() < 10 * RATE as usize, "no end");
            }

            let frames = heard.len() / 2;
            let right = heard
                .iter()
                .skip(1)
                .step_by(2)
                .map(|s| f64::from(*s).powi(2));
            let (whole, weighed) = right
                .enumerate()
                .fold((0.0, 0.0), |(w, m), (at, e)| (w + e, m + at as f64 * e));
            let after = (frames as f64 - weighed / whole) / f64::from(RATE);
            let off = after - BEFORE_S / TEMPO;
            assert!(off.abs() < MOST_S, "{hz} Hz: ends {off} s off");
        }
    }
}
