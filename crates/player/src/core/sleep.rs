//! The sleep timer: after a while, or at the end of the song playing, the music fades out
//! and pauses. Time comes in as `Input::Tick`; the fade is a run of `Effect::Hush` steps.
//!
//! ```text
//!  After(n):  At(deadline) ── tick ─▶ Fading ── tick (hush 1 → 0) ─▶ Pause, Off
//!  SongEnd:   next song stays out of the scene ── lead ends ─▶ queue waits at it, Pause, Off
//! ```

use std::time::{Duration, Instant};

use super::{Core, Effect, Onset, Pick, Want};

/// How long the music fades out before the pause.
const FADE_S: f64 = 10.0;

/// What the person sets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sleep {
    Off,
    /// Fade out and pause after this long.
    After(Duration),
    /// Pause when the song playing ends; the next one stays in the queue.
    SongEnd,
}

/// What the status shows of the timer.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum Rest {
    #[default]
    Off,
    /// Seconds until the fade begins (0 while it runs).
    Left(f64),
    SongEnd,
}

/// The timer as the core holds it.
#[derive(Debug, Clone, Copy)]
pub(super) enum Timer {
    Off,
    /// The fade begins at this time.
    At(Instant),
    /// The fade began at this time.
    Fading(Instant),
    SongEnd,
}

impl Core {
    pub(super) fn set_sleep(&mut self, wish: Sleep, now: Instant) {
        if self.refuses(wish) {
            return;
        }
        let was = std::mem::replace(
            &mut self.sleep,
            match wish {
                Sleep::Off => Timer::Off,
                Sleep::After(wait) => Timer::At(now + wait),
                Sleep::SongEnd => Timer::SongEnd,
            },
        );
        // A fade under way is called off: the volume comes back.
        if matches!(was, Timer::Fading(_)) {
            self.effects.push(Effect::Hush(1.0));
        }
        match (was, wish) {
            (Timer::SongEnd, Sleep::SongEnd) => {}
            (Timer::SongEnd, _) => self.mix_into_next(),
            (_, Sleep::SongEnd) => self.keep_next_out(),
            _ => {}
        }
    }

    /// What follows is asked for anew and stays out of the scene: no mix into it.
    fn keep_next_out(&mut self) {
        if matches!(self.pick, Pick::None) {
            return;
        }
        self.drop_next();
        if self.lead.is_some() {
            self.ask();
        }
    }

    /// The song's end is not the stop any more: what follows joins the scene again.
    fn mix_into_next(&mut self) {
        let sounding = self
            .lead
            .as_ref()
            .is_some_and(|lead| lead.onset == Onset::Begun);
        if sounding && matches!(self.pick, Pick::Ready(_)) {
            self.queue_next();
        }
    }

    /// Time passed: a station's long pause counts on, and the fade begins when it is due and
    /// ends in a pause.
    pub(super) fn tick(&mut self, now: Instant) {
        self.air_tick(now);
        let (Timer::At(at) | Timer::Fading(at)) = self.sleep else {
            return;
        };
        if now < at {
            return;
        }
        let share = now.duration_since(at).as_secs_f64() / FADE_S;
        if share >= 1.0 {
            self.sleep = Timer::Off;
            self.effects.push(Effect::Hush(0.0));
            self.effects.push(Effect::Pause);
            return;
        }
        self.sleep = Timer::Fading(at);
        // Squared: the ear hears a straight line as dropping late.
        let level = ((1.0 - share) * (1.0 - share)) as f32;
        self.effects.push(Effect::Hush(level));
    }

    /// The song playing ended while the timer waited for that: the queue waits silent at
    /// what follows, paused.
    pub(super) fn rest_here(&mut self) {
        self.sleep = Timer::Off;
        if let Some(old) = self.lead.take() {
            self.history.push(old.song);
        }
        match std::mem::replace(&mut self.pick, Pick::None) {
            Pick::Ready(next) => self.advance(&next),
            _ => {
                if let Some(key) = self.queue.next().map(|entry| entry.key) {
                    self.queue_mut().go(key);
                }
            }
        }
        self.queue_mut().wait(0.0);
        self.want = Want::Nothing;
        self.skip = false;
        self.effects.push(Effect::Pause);
    }

    /// What the status shows of the timer.
    pub(crate) fn rest(&self, now: Instant) -> Rest {
        match self.sleep {
            Timer::Off => Rest::Off,
            Timer::At(at) => Rest::Left(at.saturating_duration_since(now).as_secs_f64()),
            Timer::Fading(_) => Rest::Left(0.0),
            Timer::SongEnd => Rest::SongEnd,
        }
    }

    /// Whether the song playing is to be the last: nothing may mix into what follows.
    pub(super) fn ends_here(&self) -> bool {
        matches!(self.sleep, Timer::SongEnd)
    }
}
