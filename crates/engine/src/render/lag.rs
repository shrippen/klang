//! What is rendered and not heard yet: the ring's frames, then the device's way to the
//! speaker. The levels wait for it, and the position is told that much earlier.

use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use super::Render;

/// The most a device is believed to take. Bluetooth needs 0.1 to 0.5 s; beyond a second
/// its timestamps are wrong.
const MOST_LATENCY: Duration = Duration::from_secs(1);

impl Render {
    pub(super) fn latency(&self) -> Duration {
        let micros = self.out.latency_us.load(Ordering::Relaxed);
        Duration::from_micros(micros).min(MOST_LATENCY)
    }

    /// Frames rendered that are still to be heard. Paused with the ring played out, the
    /// device's share runs out with time.
    pub(super) fn unheard_frames(&mut self, now: Instant) -> usize {
        let ring = self.ahead_frames();
        let stopped = ring == 0 && self.mixer.silent();
        self.emptied = stopped.then(|| self.emptied.unwrap_or(now));
        let played = self.emptied.map_or(Duration::ZERO, |since| now - since);
        ring + frames(self.latency().saturating_sub(played), self.out.rate)
    }
}

fn frames(time: Duration, rate: u32) -> usize {
    (time.as_secs_f64() * f64::from(rate)).round() as usize
}

#[cfg(test)]
mod tests;
