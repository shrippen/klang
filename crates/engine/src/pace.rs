//! Keeps rendering at the speed of time. A sound card pulls samples as it plays them, so
//! it paces the render thread; a device that takes everything at once (ALSA's `null`, a
//! broken driver) would let it race through the music at full CPU.

use std::time::Instant;

pub(crate) struct Pace {
    start: Instant,
    rate: f64,
    /// Frames rendered, counted from `start`.
    frames: f64,
    /// How far rendering may run ahead of the clock.
    ahead: f64,
}

impl Pace {
    pub(crate) fn new(rate: u32, ahead_s: f64, now: Instant) -> Pace {
        let rate = f64::from(rate);
        Pace {
            start: now,
            rate,
            frames: 0.0,
            ahead: ahead_s * rate,
        }
    }

    /// Whether another block may be rendered now.
    pub(crate) fn allows(&mut self, now: Instant) -> bool {
        let due = now.duration_since(self.start).as_secs_f64() * self.rate;
        // Time without rendering (paused, idle) is not owed afterwards.
        self.frames = self.frames.max(due - self.ahead);
        self.frames < due + self.ahead
    }

    pub(crate) fn rendered(&mut self, frames: usize) {
        self.frames += frames as f64;
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    const RATE: u32 = 48_000;
    const BLOCK: usize = 512;

    #[test]
    fn rendering_stops_ahead_of_the_clock() {
        let start = Instant::now();
        let mut pace = Pace::new(RATE, 0.1, start);
        let mut blocks = 0;
        while pace.allows(start) && blocks < 10_000 {
            pace.rendered(BLOCK);
            blocks += 1;
        }
        // 0.1 s ahead at 48 kHz is 4800 frames: ten blocks, not ten thousand.
        assert_eq!(blocks, 10);
    }

    #[test]
    fn the_clock_lets_it_go_on() {
        let start = Instant::now();
        let mut pace = Pace::new(RATE, 0.1, start);
        while pace.allows(start) {
            pace.rendered(BLOCK);
        }
        assert!(pace.allows(start + Duration::from_millis(50)));
    }

    #[test]
    fn a_pause_is_not_caught_up_in_one_burst() {
        let start = Instant::now();
        let mut pace = Pace::new(RATE, 0.1, start);
        let later = start + Duration::from_secs(10);
        let mut blocks = 0;
        while pace.allows(later) && blocks < 10_000 {
            pace.rendered(BLOCK);
            blocks += 1;
        }
        assert!(blocks <= 20, "{blocks} blocks after a pause");
    }
}
