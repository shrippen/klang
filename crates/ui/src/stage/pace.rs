//! When the next picture of a scene is due, so that no more are drawn a second than the
//! setting says. Pure: the time comes in.
//!
//! ```text
//!  due:     |       |       |       |          every 1/60 s, whatever the screen does
//!  screen:  | | | | | | | | | | | | |          144 Hz
//!  drawn:   x . x . x . . x . x . . x          the refresh nearest to each
//! ```

use std::time::{Duration, Instant};

/// A limit this close to the screen's rate takes every refresh: 60 on 60.02 Hz.
const AS_SCREEN: f32 = 0.97;
/// The grid then runs this much faster than the screen: no refresh is left out, and a
/// window that waits for none still does not run freely.
const AHEAD: f32 = 1.005;
/// Of the time from one picture to the next the card may take this share.
const BUDGET: f32 = 0.6;
/// Of a screen's refresh it may take this share at most: the window's picture waits behind
/// the scene's in the same queue, and the rest is its own.
const MOST: f32 = 0.8;
/// Where the screen does not tell its rate.
const REFRESH: f32 = 60.0;
/// What a timer of whole milliseconds may be early.
const GRAIN: Duration = Duration::from_millis(1);

/// What a Milkdrop preset is told as `fps`: the pictures it will get a second.
pub(crate) fn fps(limit: u32, refresh: f32) -> u32 {
    let refresh = if refresh > 0.0 { refresh } else { REFRESH };
    let screen = refresh.round() as u32;
    if limit == 0 {
        screen
    } else {
        limit.min(screen)
    }
}

/// The pictures of one scene.
///
/// The due times stay on a grid of their own, so that over time the rate is the one asked
/// for; a refresh takes a picture when the due time is nearer to it than to the next one.
#[derive(Default)]
pub(crate) struct Pacer {
    /// Pictures a second at most; 0: as the screen.
    limit: u32,
    /// When the next one is due; None: at once.
    next: Option<Instant>,
}

impl Pacer {
    pub(crate) fn limit(&mut self, limit: u32) {
        self.limit = limit;
    }

    /// Milliseconds the card may take for a picture of a scene.
    ///
    /// ```text
    ///  144 Hz, 60 a second:  60 % of 16.7 ms = 10, but 80 % of 6.9 ms = 5.6
    ///  144 Hz, as screen:    60 % of  6.9 ms = 4.2
    /// ```
    pub(crate) fn budget(&self, refresh: f32) -> f32 {
        let refresh = if refresh > 0.0 { refresh } else { REFRESH };
        let rate = match self.limit {
            0 => refresh,
            limit => refresh.min(limit as f32),
        };
        (BUDGET / rate).min(MOST / refresh) * 1000.0
    }

    /// How long until the next picture is due on a screen of `refresh` a second; None: now.
    pub(crate) fn wait(&self, now: Instant, refresh: f32) -> Option<Duration> {
        let (_, early) = self.grid(refresh)?;
        let wait = self.next?.checked_duration_since(now + early)?;
        (!wait.is_zero()).then_some(wait)
    }

    /// A picture was begun at `now`.
    pub(crate) fn drew(&mut self, now: Instant, refresh: f32) {
        let Some((step, early)) = self.grid(refresh) else {
            self.next = None;
            return;
        };
        // Off the grid, one was drawn late (after a rest, a slow card) or before its time
        // (a new size): the grid begins anew from it.
        let soon = now + early;
        let due = self.next.filter(|&due| due <= soon && due + step > soon);
        self.next = Some(due.unwrap_or(now) + step);
    }

    /// The time from one picture to the next, and how early one may be taken; None: no
    /// limit is set.
    fn grid(&self, refresh: f32) -> Option<(Duration, Duration)> {
        let refresh = if refresh > 0.0 { refresh } else { REFRESH };
        if self.limit == 0 {
            return None;
        }
        let limit = self.limit as f32;
        let rate = if limit >= refresh * AS_SCREEN {
            refresh * AHEAD
        } else {
            limit
        };
        let step = Duration::from_secs_f64(f64::from(rate).recip());
        let early = Duration::from_secs_f64(f64::from(refresh).recip() / 2.0) + GRAIN;
        Some((step, early))
    }
}

#[cfg(test)]
mod tests;
