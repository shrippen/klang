//! Where a source sounds: flat (its own stereo, as recorded) or at a point around the
//! listener. The listener stands at the origin and faces +y.
//!
//! ```text
//!            +y (front)
//!               │   · source at (x, y, z)
//!   -x (left) ──●── +x (right)        +z is up
//! ```
//! The speaker panner turns a point into a stereo gain pair: its direction into a
//! constant-power pan, its distance into a fall-off beyond one metre.

use std::f32::consts::FRAC_PI_4;

use crate::util::{Glide, glide_frames};

/// A point in metres, relative to the listener.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Position {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum Place {
    /// The source's own stereo, untouched.
    #[default]
    Flat,
    /// A point in space; the source is heard from there, as one (mono) sound.
    At(Position),
}

/// Nearer than this a source is as loud as it is; beyond, it falls off with distance.
pub const NEAR_M: f32 = 1.0;

impl Position {
    pub fn distance(self) -> f32 {
        (self.x * self.x + self.y * self.y + self.z * self.z).sqrt()
    }

    /// -1 hard left, 0 ahead or behind, 1 hard right.
    pub fn pan(self) -> f32 {
        let across = (self.x * self.x + self.y * self.y).sqrt();
        if across <= f32::EPSILON {
            return 0.0;
        }
        self.x / across
    }

    /// The gain distance gives: 1 within `NEAR_M`, then inversely with distance.
    pub fn falloff(self) -> f32 {
        NEAR_M / self.distance().max(NEAR_M)
    }

    /// Left and right gains on two speakers: constant power across the pan, times the
    /// fall-off. `(0, 1, 0)` gives about 0.707 each.
    pub fn speaker_gains(self) -> [f32; 2] {
        let angle = (self.pan() + 1.0) * FRAC_PI_4;
        let falloff = self.falloff();
        [angle.cos() * falloff, angle.sin() * falloff]
    }
}

/// How a source's stereo reaches two speakers: a 2×2 gain matrix by its place, which
/// glides frame by frame to a new place, so neither a move nor a change between flat and a
/// point clicks, however the frames come in.
///
/// ```text
///  flat:        L' = L                at a point:  L' = l · (L + R) / 2
///               R' = R                             R' = r · (L + R) / 2
/// ```
pub struct Panner {
    /// Left from left, left from right, right from left, right from right.
    gains: [Glide; 4],
    frames: usize,
}

impl Panner {
    /// Starts at `place`, without a glide.
    pub fn new(rate: u32, place: Place) -> Panner {
        Panner {
            gains: matrix(place).map(Glide::new),
            frames: glide_frames(rate),
        }
    }

    /// Glides to `place`.
    pub fn set(&mut self, place: Place) {
        for (gain, target) in self.gains.iter_mut().zip(matrix(place)) {
            gain.set(target, self.frames);
        }
    }

    /// Adds `stereo`, heard from its place, to the stereo `out`.
    pub fn add(&mut self, stereo: &[f32], out: &mut [f32]) {
        let frames = out.as_chunks_mut::<2>().0.iter_mut();
        for (frame, sample) in frames.zip(stereo.as_chunks::<2>().0) {
            let [ll, lr, rl, rr] = self.gains.each_mut().map(Glide::next);
            frame[0] += sample[0] * ll + sample[1] * lr;
            frame[1] += sample[0] * rl + sample[1] * rr;
        }
    }
}

fn matrix(place: Place) -> [f32; 4] {
    match place {
        Place::Flat => [1.0, 0.0, 0.0, 1.0],
        Place::At(position) => {
            let [left, right] = position.speaker_gains().map(|gain| gain * 0.5);
            [left, left, right, right]
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(x: f32, y: f32, z: f32) -> Position {
        Position { x, y, z }
    }

    #[test]
    fn ahead_is_even_and_keeps_its_power() {
        let [l, r] = at(0.0, 1.0, 0.0).speaker_gains();
        assert!((l - r).abs() < 1e-6);
        assert!((l * l + r * r - 1.0).abs() < 1e-5);
    }

    #[test]
    fn right_is_heard_right_and_left_left() {
        let [l, r] = at(1.0, 0.0, 0.0).speaker_gains();
        assert!(r > 0.99 && l < 0.01, "{l} {r}");
        let [l, r] = at(-1.0, 0.0, 0.0).speaker_gains();
        assert!(l > 0.99 && r < 0.01, "{l} {r}");
    }

    #[test]
    fn four_metres_away_is_a_quarter() {
        assert!((at(0.0, 4.0, 0.0).falloff() - 0.25).abs() < 1e-6);
        assert_eq!(at(0.0, 0.5, 0.0).falloff(), 1.0);
    }

    #[test]
    fn a_move_takes_as_long_however_it_is_cut() {
        let rate = 48_000;
        let stereo = vec![0.5f32; 2 * 2048];
        let run = |cut: usize| {
            let mut panner = Panner::new(rate, Place::Flat);
            panner.set(Place::At(at(1.0, 0.0, 0.0)));
            let mut out = vec![0.0f32; stereo.len()];
            for (part, input) in out.chunks_mut(cut * 2).zip(stereo.chunks(cut * 2)) {
                panner.add(input, part);
            }
            out
        };
        assert_eq!(run(3), run(512));
    }

    #[test]
    fn the_listeners_own_spot_is_ahead() {
        assert_eq!(at(0.0, 0.0, 0.0).pan(), 0.0);
        assert_eq!(at(0.0, 0.0, 3.0).pan(), 0.0);
    }
}
