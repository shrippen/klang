//! The ear: turns what the player reports about 30 times a second into what a scene can move
//! by on every frame. All values are 0..1 unless said otherwise.
//!
//! ```text
//!  bass ─┐ fast up, slow down      ┌ low mid high level   envelopes
//!  bands ┼─► made as loud as the  ─┼ bands[32]            the spectrum, smooth
//!  beats ┘   song's own loudest    ├ beat, phase          a pulse per beat; the way to the next
//!                                  ├ swell                how full the last seconds were
//!                                  └ trace                the last 128 spectra: sound that travels
//! ```

pub const BANDS: usize = 32;
/// Spectra remembered; one each `TRACE_STEP` seconds, about four seconds in all.
pub const TRACE: usize = 128;
pub const TRACE_STEP: f32 = 1.0 / 30.0;

/// What is heard now, as the player says it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Heard {
    pub level: f32,
    pub low: f32,
    pub mid: f32,
    pub high: f32,
    /// Counts up by one per beat.
    pub beats: i32,
    pub bands: [f32; BANDS],
    /// Music runs. Otherwise everything comes to rest.
    pub running: bool,
}

/// What a scene moves by.
#[derive(Clone, Debug)]
pub struct Sound {
    pub level: f32,
    pub low: f32,
    pub mid: f32,
    pub high: f32,
    /// 1 on a beat, falling to 0 before the next.
    pub beat: f32,
    /// How far on the way from beat to beat; goes on evenly when a beat is missed.
    pub phase: f32,
    /// Beats counted since the start, whole and fraction: for turns that keep time.
    pub count: f32,
    /// How full the music was over the last seconds: a quiet verse, a full chorus.
    pub swell: f32,
    pub bands: [f32; BANDS],
    /// Spectra, the newest at `head`, older ones before it (around the end).
    pub trace: Box<[[f32; BANDS]; TRACE]>,
    pub head: usize,
}

/// Rises and falls at its own pace towards `to`: `up` and `down` are time constants in s.
fn follow(value: &mut f32, to: f32, seconds: f32, up: f32, down: f32) {
    let pace = if to > *value { up } else { down };
    *value = to + (*value - to) * (-seconds / pace).exp();
}

/// Beats per second when nobody has heard one yet.
const PLAIN_RATE: f32 = 1.6;
/// The slowest and fastest beats taken as one (40 to 220 a minute).
const RATES: (f32, f32) = (0.66, 3.7);

pub struct Ear {
    pub sound: Sound,
    /// The loudest of late, per kind (low, mid, high, level, bands): a quiet song moves the
    /// scene as much as a loud one.
    peaks: [f32; 5],
    rate: f32,
    since: f32,
    beats: Option<i32>,
    step: f32,
}

impl Default for Ear {
    fn default() -> Self {
        Self {
            sound: Sound {
                level: 0.0,
                low: 0.0,
                mid: 0.0,
                high: 0.0,
                beat: 0.0,
                phase: 0.0,
                count: 0.0,
                swell: 0.0,
                bands: [0.0; BANDS],
                trace: Box::new([[0.0; BANDS]; TRACE]),
                head: 0,
            },
            peaks: [0.3; 5],
            rate: PLAIN_RATE,
            since: 0.0,
            beats: None,
            step: 0.0,
        }
    }
}

impl Ear {
    /// `seconds` have passed and this is heard now.
    pub fn hear(&mut self, heard: &Heard, seconds: f32) {
        let on = if heard.running { 1.0 } else { 0.0 };
        let loudest = heard.bands.iter().copied().fold(0.0, f32::max);
        let raw = [heard.low, heard.mid, heard.high, heard.level, loudest].map(|v| v * on);
        for (peak, now) in self.peaks.iter_mut().zip(raw) {
            // Up at once, down over half a minute, never so low that hiss fills the scene.
            *peak = now.max(*peak * (-seconds / 30.0).exp()).max(0.12);
        }

        let share = |i: usize| (raw[i] / self.peaks[i]).clamp(0.0, 1.0);
        let sound = &mut self.sound;
        follow(&mut sound.low, share(0).powf(1.4), seconds, 0.015, 0.16);
        follow(&mut sound.mid, share(1).powf(1.3), seconds, 0.03, 0.2);
        follow(&mut sound.high, share(2).powf(1.3), seconds, 0.01, 0.11);
        follow(&mut sound.level, share(3), seconds, 0.04, 0.3);
        follow(&mut sound.swell, share(3), seconds, 4.0, 5.0);
        for (band, now) in sound.bands.iter_mut().zip(heard.bands) {
            let to = (now * on / self.peaks[4]).clamp(0.0, 1.0);
            follow(band, to, seconds, 0.02, 0.18);
        }
        self.keep_time(heard, seconds);
        self.remember(seconds);
    }

    /// Between two beats the phase runs on at the pace of the last ones.
    fn keep_time(&mut self, heard: &Heard, seconds: f32) {
        let sound = &mut self.sound;
        let new = self.beats.is_some_and(|before| heard.beats > before);
        self.beats = Some(heard.beats);
        if !heard.running {
            self.since = 0.0;
            follow(&mut sound.beat, 0.0, seconds, 0.1, 0.12);
            return;
        }

        self.since += seconds;
        if new {
            let rate = 1.0 / self.since.max(1e-3);
            if (RATES.0..RATES.1).contains(&rate) {
                self.rate += (rate - self.rate) * 0.3;
            }
            self.since = 0.0;
            sound.beat = 1.0;
        } else {
            follow(&mut sound.beat, 0.0, seconds, 0.1, 0.32 / self.rate);
        }

        // The count never jumps: it runs a little faster or slower until it meets the beat.
        let ahead = sound.count + self.rate * seconds;
        let off = if new { ahead - ahead.round() } else { 0.0 };
        sound.count = ahead - off * 0.35;
        sound.phase = sound.count.rem_euclid(1.0);
    }

    fn remember(&mut self, seconds: f32) {
        self.step += seconds;
        while self.step >= TRACE_STEP {
            self.step -= TRACE_STEP;
            // A long pause between frames is not worth filling step by step.
            self.step = self.step.min(TRACE_STEP * TRACE as f32);
            self.sound.head = (self.sound.head + 1) % TRACE;
            self.sound.trace[self.sound.head] = self.sound.bands;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FRAME: f32 = 1.0 / 60.0;

    /// `seconds` of music as loud as `level`, `rate` beats a second.
    fn play(ear: &mut Ear, level: f32, rate: f32, seconds: f32) {
        for i in 0..(seconds / FRAME) as i32 {
            let heard = Heard {
                level,
                low: level,
                mid: level,
                high: level,
                beats: (i as f32 * FRAME * rate) as i32,
                bands: [level; BANDS],
                running: true,
            };
            ear.hear(&heard, FRAME);
        }
    }

    #[test]
    fn a_quiet_song_moves_as_much_as_a_loud_one() {
        let (mut quiet, mut loud) = (Ear::default(), Ear::default());
        play(&mut quiet, 0.2, 2.0, 40.0);
        play(&mut loud, 0.9, 2.0, 40.0);
        assert!((quiet.sound.low - loud.sound.low).abs() < 0.1);
        assert!(quiet.sound.low > 0.8, "{}", quiet.sound.low);
    }

    #[test]
    fn the_phase_meets_the_beat_and_never_jumps() {
        let mut ear = Ear::default();
        play(&mut ear, 0.5, 2.0, 20.0);
        let before = ear.sound.count;
        let heard = Heard {
            beats: 40,
            running: true,
            ..Default::default()
        };
        ear.hear(&heard, FRAME);
        assert!((ear.sound.count - before).abs() < 0.2);
        let off = ear.sound.phase.min(1.0 - ear.sound.phase);
        assert!(off < 0.15, "phase {} on a beat", ear.sound.phase);
    }

    #[test]
    fn at_rest_everything_sinks() {
        let mut ear = Ear::default();
        play(&mut ear, 0.8, 2.0, 5.0);
        for _ in 0..180 {
            ear.hear(&Heard::default(), FRAME);
        }
        let sound = &ear.sound;
        assert!(sound.low < 0.01 && sound.beat < 0.01 && sound.bands[5] < 0.01);
    }

    #[test]
    fn the_trace_holds_what_was_heard_a_second_ago() {
        let mut ear = Ear::default();
        play(&mut ear, 0.8, 2.0, 3.0);
        for _ in 0..60 {
            ear.hear(&Heard::default(), FRAME);
        }
        let sound = &ear.sound;
        let ago = |steps: usize| sound.trace[(sound.head + TRACE - steps) % TRACE][3];
        assert!(ago(0) < 0.05 && ago(35) > 0.8, "{} {}", ago(0), ago(35));
    }
}
