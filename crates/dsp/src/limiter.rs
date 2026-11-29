//! Look-ahead peak limiter over interleaved channels, linked: one gain for all.
//!
//! ```text
//!  frame peak ─▶ target gain ─▶ min over look+1 frames ─▶ slow release ─▶ box average (look)
//!                                                                              │
//!  audio ─▶ delay (look frames) ──────────────────────────────────────────── × ─▶ out
//! ```
//!
//! The minimum covers the peak for the whole box average, so the gain has fallen to
//! the target by the time the peak leaves the delay. The delay stays in the path even
//! when the limiter is off, so the latency never changes.

use crate::db;
use crate::settings::LimiterSettings;

/// Look-ahead, and so the latency, in seconds.
const LOOKAHEAD_SECONDS: f32 = 0.005;

/// Frames of delay the limiter adds at `rate`.
pub fn lookahead(rate: u32) -> usize {
    ((rate as f32 * LOOKAHEAD_SECONDS) as usize).max(1)
}

pub struct Limiter {
    channels: usize,
    look: usize,
    active: bool,
    ceiling: f32,
    release: f32,
    rate: f32,
    delay: Vec<f32>,
    delay_pos: usize,
    // Sliding minimum: monotone queue of (value, frame number) in a ring.
    q_val: Vec<f32>,
    q_idx: Vec<u64>,
    q_head: usize,
    q_len: usize,
    n: u64,
    follow: f32,
    boxed: Vec<f32>,
    box_pos: usize,
    box_sum: f64,
}

impl Limiter {
    pub fn new(rate: u32, channels: usize, settings: &LimiterSettings) -> Limiter {
        let look = lookahead(rate);
        let mut l = Limiter {
            channels,
            look,
            active: false,
            ceiling: 1.0,
            release: 0.0,
            rate: rate as f32,
            delay: vec![0.0; look * channels],
            delay_pos: 0,
            q_val: vec![1.0; look + 2],
            q_idx: vec![0; look + 2],
            q_head: 0,
            q_len: 0,
            n: 0,
            follow: 1.0,
            boxed: vec![1.0; look],
            box_pos: 0,
            box_sum: look as f64,
        };
        l.update(settings);
        l
    }

    pub fn update(&mut self, settings: &LimiterSettings) {
        self.ceiling = db(settings.ceiling_db);
        let seconds = (settings.release_ms / 1000.0).max(1e-4);
        self.release = 1.0 - (-1.0 / (seconds * self.rate)).exp();
        if settings.enabled && !self.active {
            self.reset_gain();
        }
        self.active = settings.enabled;
    }

    /// Forgets the gain history, as after a pause in limiting.
    fn reset_gain(&mut self) {
        self.q_len = 0;
        self.follow = 1.0;
        self.boxed.fill(1.0);
        self.box_sum = self.look as f64;
    }

    /// Frames of delay.
    pub fn latency(&self) -> usize {
        self.look
    }

    /// Pushes a target gain, returns the minimum of the last `look + 1`.
    fn window_min(&mut self, target: f32) -> f32 {
        let cap = self.q_val.len();
        while self.q_len > 0 {
            let back = (self.q_head + self.q_len - 1) % cap;
            if self.q_val[back] < target {
                break;
            }
            self.q_len -= 1;
        }
        let slot = (self.q_head + self.q_len) % cap;
        self.q_val[slot] = target;
        self.q_idx[slot] = self.n;
        self.q_len += 1;
        while self.q_idx[self.q_head] + (self.look as u64) < self.n {
            self.q_head = (self.q_head + 1) % cap;
            self.q_len -= 1;
        }
        self.q_val[self.q_head]
    }

    /// The gain for the frame leaving the delay.
    fn next_gain(&mut self, peak: f32) -> f32 {
        let target = match peak > self.ceiling {
            true => self.ceiling / peak,
            false => 1.0,
        };
        let min = self.window_min(target);
        self.n += 1;
        self.follow = min.min(self.follow + (1.0 - self.follow) * self.release);
        self.box_sum += (self.follow - self.boxed[self.box_pos]) as f64;
        self.boxed[self.box_pos] = self.follow;
        self.box_pos = (self.box_pos + 1) % self.look;
        (self.box_sum / self.look as f64) as f32
    }

    /// Limits interleaved frames in place, `latency()` frames late.
    pub fn process(&mut self, buf: &mut [f32]) {
        for frame in buf.chunks_exact_mut(self.channels) {
            let peak = frame.iter().fold(0.0_f32, |m, x| m.max(x.abs()));
            let gain = match self.active {
                true => self.next_gain(peak),
                false => 1.0,
            };
            let slot = &mut self.delay[self.delay_pos * self.channels..][..self.channels];
            for (x, old) in frame.iter_mut().zip(slot.iter_mut()) {
                let out = *old * gain;
                *old = *x;
                *x = match self.active {
                    true => out.clamp(-self.ceiling, self.ceiling),
                    false => out,
                };
            }
            self.delay_pos = (self.delay_pos + 1) % self.look;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::PI;

    const RATE: u32 = 48_000;

    fn settings() -> LimiterSettings {
        LimiterSettings::default()
    }

    fn hot_sine(frames: usize, amp: f32) -> Vec<f32> {
        (0..frames)
            .flat_map(|n| {
                let x = amp * (2.0 * PI * 200.0 * n as f32 / RATE as f32).sin();
                [x, 0.5 * x]
            })
            .collect()
    }

    #[test]
    fn never_exceeds_ceiling() {
        let s = settings();
        let ceiling = db(s.ceiling_db);
        let mut l = Limiter::new(RATE, 2, &s);
        let mut buf = hot_sine(RATE as usize, 4.0);
        l.process(&mut buf);
        let peak = buf.iter().fold(0.0_f32, |m, x| m.max(x.abs()));
        assert!(peak <= ceiling, "{peak} > {ceiling}");
        assert!(peak > ceiling * 0.95, "limited too hard: {peak}");
    }

    #[test]
    fn sudden_burst_stays_under() {
        let s = settings();
        let ceiling = db(s.ceiling_db);
        let mut l = Limiter::new(RATE, 2, &s);
        let mut buf = vec![0.01; 2 * 4000];
        buf[2 * 2000] = 10.0;
        buf[2 * 2000 + 1] = -10.0;
        l.process(&mut buf);
        assert!(buf.iter().all(|x| x.abs() <= ceiling));
    }

    #[test]
    fn quiet_signal_is_only_delayed() {
        let mut l = Limiter::new(RATE, 2, &settings());
        let input = hot_sine(4800, 0.1);
        let mut out = input.clone();
        l.process(&mut out);
        let d = l.latency() * 2;
        assert_eq!(out[d..], input[..input.len() - d]);
    }

    #[test]
    fn gain_recovers_after_release() {
        let mut l = Limiter::new(RATE, 2, &settings());
        let mut buf = hot_sine(RATE as usize / 2, 4.0);
        buf.extend(hot_sine(RATE as usize, 0.1));
        l.process(&mut buf);
        let tail = &buf[buf.len() - 2000..];
        let peak = tail.iter().fold(0.0_f32, |m, x| m.max(x.abs()));
        assert!((peak - 0.1).abs() < 0.005, "{peak}");
    }

    #[test]
    fn disabled_only_delays() {
        let off = LimiterSettings {
            enabled: false,
            ..settings()
        };
        let mut l = Limiter::new(RATE, 2, &off);
        let input = hot_sine(2400, 4.0);
        let mut out = input.clone();
        l.process(&mut out);
        let d = l.latency() * 2;
        assert_eq!(out[d..], input[..input.len() - d]);
    }
}
