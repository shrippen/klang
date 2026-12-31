//! The second of the lead that is heard: what the stage rendered, less what is still on
//! its way to the ear.
//!
//! ```text
//!  stage ─▶ stretcher ─▶ chain ─▶ output ring ─▶ device ─▶ ear
//!    ▲                                                      ▲
//!    stage_s                                              told_s
//! ```

use std::collections::VecDeque;

/// Changes of tempo remembered while their frames are on their way: one a block for 10 s
/// at 48 kHz. Beyond, the oldest kept stands for what is older.
const TEMPOS: usize = 1024;

/// The stage going back further than this began anew (a loop's next round), it did not
/// only settle.
const ROUND_S: f64 = 0.5;

/// Where the lead stands, in seconds of its song.
#[derive(Clone, Copy)]
pub(super) struct Place {
    /// As far as the stage is.
    pub(super) stage_s: f64,
    /// Where this run of it began: its start, or where it was sought to.
    pub(super) from_s: f64,
    /// Song seconds between the stage and the ear.
    pub(super) behind_s: f64,
}

/// The tempo each output frame on its way was rendered at.
///
/// ```text
///  marks     (0, 1.25)          (48000, 0.8)
///  frames    ├──────────────────┼────────────▶ out
/// ```
pub(super) struct Tempos {
    /// Output frames ever rendered.
    out: i64,
    /// From which frame on each tempo held, oldest first.
    marks: VecDeque<(i64, f64)>,
}

impl Tempos {
    pub(super) fn new() -> Tempos {
        Tempos {
            out: 0,
            marks: VecDeque::with_capacity(TEMPOS),
        }
    }

    /// `frames` more went out at `ratio`.
    pub(super) fn rendered(&mut self, frames: usize, ratio: f64) {
        if self.marks.back().is_none_or(|(_, last)| *last != ratio) {
            if self.marks.len() == TEMPOS {
                self.marks.pop_front();
            }
            self.marks.push_back((self.out, ratio));
        }
        self.out += frames as i64;
    }

    /// The song frames in the last `way` output frames, without the `stood` newest, which
    /// hold none; at `now` before anything was rendered.
    pub(super) fn song_frames(&self, way: usize, stood: usize, now: f64) -> f64 {
        let from = self.out - way as i64;
        let mut to = (self.out - stood as i64).max(from);
        let mut song = 0.0;
        for &(since, ratio) in self.marks.iter().rev() {
            let start = since.clamp(from, to);
            song += (to - start) as f64 * ratio;
            to = start;
        }
        let oldest = self.marks.front().map_or(now, |(_, ratio)| *ratio);
        song + (to - from) as f64 * oldest
    }

    /// At another rate, nothing of the old frames is on its way.
    pub(super) fn clear(&mut self) {
        self.marks.clear();
    }
}

#[derive(Default)]
pub(super) struct Heard {
    stage_s: f64,
    told_s: f64,
    /// Sought: the place may go back.
    jumped: bool,
}

impl Heard {
    pub(super) fn jumped(&mut self) {
        self.jumped = true;
    }

    /// Never before where the run began, and never going back but with a jump or another
    /// lead (`changed`): a device that says it got slower holds the place where it is.
    pub(super) fn told(&mut self, place: Place, changed: bool) -> f64 {
        let anew = changed || self.jumped || place.stage_s < self.stage_s - ROUND_S;
        let floor = place.from_s.min(place.stage_s).max(0.0);
        let heard = (place.stage_s - place.behind_s).max(floor);
        self.told_s = match anew {
            true => heard,
            false => heard.max(self.told_s),
        };
        self.stage_s = place.stage_s;
        self.jumped = false;
        self.told_s
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BLOCK: usize = 512;

    /// A tempo slider pulled for seconds on a slow device: every block its own tempo.
    #[test]
    fn every_change_within_the_longest_way_is_remembered() {
        const WAY: usize = 3 * 48_000 / BLOCK;
        let mut tempos = Tempos::new();
        let ratio = |block: usize| 0.5 + block as f64 / WAY as f64;
        (0..WAY).for_each(|block| tempos.rendered(BLOCK, ratio(block)));

        let want: f64 = (0..WAY).map(|block| ratio(block) * BLOCK as f64).sum();
        let got = tempos.song_frames(WAY * BLOCK, 0, 1.0);
        assert!((got - want).abs() < 1.0, "{got}, not {want}");
    }
}
