//! Bauer-style crossfeed for headphones.
//!
//! ```text
//!  L ─────────────────── × direct ─▶ + ─▶ L'
//!  R ─▶ delay ─▶ low-pass ─ × cross ─┘
//!  (and the same mirrored for R')
//! ```
//!
//! Presets follow the common bs2b ones. `direct + cross = 1` for a mono bass signal, so
//! centred music keeps its level; hard-panned bass reaches the far ear `feed` dB down.

use crate::settings::Crossfeed as Level;
use crate::util::{Delay, Glide, glide_frames};

/// Delay of the far ear: head width over the speed of sound.
const DELAY_SECONDS: f32 = 0.0003;

/// Corner of the cross path in Hz and its level below the direct path in dB.
fn preset(level: Level) -> Option<(f32, f32)> {
    match level {
        Level::Off => None,
        Level::Light => Some((700.0, 4.5)),
        Level::Medium => Some((700.0, 6.0)),
        Level::Strong => Some((650.0, 9.5)),
    }
}

pub struct Crossfeed {
    rate: u32,
    direct: Glide,
    cross: Glide,
    delay: [Delay; 2],
    lp: [f32; 2],
    lp_coef: f32,
}

impl Crossfeed {
    pub fn new(rate: u32, level: Level) -> Crossfeed {
        let mut cf = Crossfeed {
            rate,
            direct: Glide::new(1.0),
            cross: Glide::new(0.0),
            delay: [Delay::new(64), Delay::new(64)],
            lp: [0.0; 2],
            lp_coef: 0.0,
        };
        cf.apply(level, 0);
        cf
    }

    pub fn set(&mut self, level: Level) {
        self.apply(level, glide_frames(self.rate));
    }

    fn apply(&mut self, level: Level, frames: usize) {
        let (hz, feed_db) = match preset(level) {
            Some(p) => p,
            None => {
                self.direct.set(1.0, frames);
                self.cross.set(0.0, frames);
                return;
            }
        };
        let k = crate::db(-feed_db);
        self.direct.set(1.0 / (1.0 + k), frames);
        self.cross.set(k / (1.0 + k), frames);
        self.lp_coef = 1.0 - (-2.0 * std::f32::consts::PI * hz / self.rate as f32).exp();
        let len = (DELAY_SECONDS * self.rate as f32).round() as usize;
        for d in &mut self.delay {
            d.set_len(len);
        }
    }

    /// Mixes interleaved stereo frames in place.
    pub fn process(&mut self, stereo: &mut [f32]) {
        let off = self.direct.settled() && self.direct.value() == 1.0 && self.cross.value() == 0.0;
        if off {
            return;
        }
        for frame in stereo.as_chunks_mut::<2>().0 {
            let (d, c) = (self.direct.next(), self.cross.next());
            let from_r = self.delay[0].push(frame[1]);
            let from_l = self.delay[1].push(frame[0]);
            self.lp[0] += self.lp_coef * (from_r - self.lp[0]);
            self.lp[1] += self.lp_coef * (from_l - self.lp[1]);
            frame[0] = d * frame[0] + c * self.lp[0];
            frame[1] = d * frame[1] + c * self.lp[1];
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::PI;

    const RATE: u32 = 48_000;

    fn rms_of(buf: &[f32], ch: usize) -> f32 {
        let v: Vec<f32> = buf.as_chunks::<2>().0.iter().map(|f| f[ch]).collect();
        (v.iter().map(|x| x * x).sum::<f32>() / v.len() as f32).sqrt()
    }

    fn left_only(hz: f32) -> Vec<f32> {
        (0..RATE as usize)
            .flat_map(|n| [(2.0 * PI * hz * n as f32 / RATE as f32).sin(), 0.0])
            .collect()
    }

    #[test]
    fn off_is_untouched() {
        let mut cf = Crossfeed::new(RATE, Level::Off);
        let input = left_only(200.0);
        let mut out = input.clone();
        cf.process(&mut out);
        assert_eq!(input, out);
    }

    #[test]
    fn far_ear_gets_feed_level() {
        for (level, db) in [
            (Level::Light, 4.5),
            (Level::Medium, 6.0),
            (Level::Strong, 9.5),
        ] {
            let mut cf = Crossfeed::new(RATE, level);
            let mut buf = left_only(60.0);
            cf.process(&mut buf);
            let tail = &buf[buf.len() / 2..];
            let diff = crate::to_db(rms_of(tail, 0) / rms_of(tail, 1));
            assert!((diff - db).abs() < 0.5, "{level:?} {diff}");
        }
    }

    #[test]
    fn centred_bass_keeps_level() {
        let mut cf = Crossfeed::new(RATE, Level::Medium);
        let mut buf: Vec<f32> = left_only(60.0)
            .as_chunks::<2>()
            .0
            .iter()
            .flat_map(|f| [f[0], f[0]])
            .collect();
        let before = rms_of(&buf, 0);
        cf.process(&mut buf);
        let tail = &buf[buf.len() / 2..];
        assert!((rms_of(tail, 0) / before - 1.0).abs() < 0.05);
    }
}
