//! Mid/side stereo width: 0 mono, 1 unchanged, 2 twice the side signal.

use crate::util::{Glide, glide_frames};

pub struct Width {
    rate: u32,
    amount: Glide,
}

impl Width {
    pub fn new(rate: u32, width: f32) -> Width {
        Width {
            rate,
            amount: Glide::new(width),
        }
    }

    pub fn set(&mut self, width: f32) {
        self.amount.set(width, glide_frames(self.rate));
    }

    /// Scales the side signal of interleaved stereo frames in place.
    pub fn process(&mut self, stereo: &mut [f32]) {
        if self.amount.settled() && self.amount.value() == 1.0 {
            return;
        }
        for frame in stereo.as_chunks_mut::<2>().0 {
            let w = self.amount.next();
            let mid = (frame[0] + frame[1]) / 2.0;
            let side = (frame[0] - frame[1]) / 2.0 * w;
            frame[0] = mid + side;
            frame[1] = mid - side;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: u32 = 48_000;

    #[test]
    fn zero_is_mono() {
        let mut w = Width::new(RATE, 0.0);
        let mut buf = [1.0, 0.0, 0.5, -0.5];
        w.process(&mut buf);
        assert_eq!(buf, [0.5, 0.5, 0.0, 0.0]);
    }

    #[test]
    fn one_is_untouched() {
        let mut w = Width::new(RATE, 1.0);
        let mut buf = [0.3, -0.7, 0.1, 0.9];
        w.process(&mut buf);
        assert_eq!(buf, [0.3, -0.7, 0.1, 0.9]);
    }

    #[test]
    fn two_doubles_side() {
        let mut w = Width::new(RATE, 2.0);
        let mut buf = [1.0, 0.0];
        w.process(&mut buf);
        assert_eq!(buf, [1.5, -0.5]);
    }
}
