//! How fine the picture is drawn, and the governor that keeps it fluent.

/// What costs time. A tier is a set of these; the governor moves between tiers and sizes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Quality {
    /// The drawn picture's share of the window, to each side.
    pub scale: f32,
    pub samples: u32,
    /// Pixels to each side of a shadow map.
    pub shade: u32,
    /// Lamps that throw shadows.
    pub spots: usize,
    pub lamps: usize,
    /// How finely the air's volume is cut; 0: a plain tier, without soft corners, soft
    /// particles and shafts under water.
    pub air: u32,
    pub sparks: f32,
    /// Steps along a ray through clouds (`Scene::clouds`); their light is kept in a grid as
    /// fine as fits them.
    pub haze: u32,
    /// Share of each swarm's particles that live (`Scene::swarms`).
    pub swarms: f32,
    /// Pictures kept fine at once (`Setting::close`).
    pub close: u32,
    /// The mirrored picture's share of the drawn one, to each side (`Scene::waters`); 0:
    /// water mirrors the sky alone.
    pub mirror: f32,
    /// Share of plants drawn, and how far they reach (`Scene::land`).
    pub leaves: f32,
    /// What a scene does while the stage leaves it for another (`Stage::change`).
    pub leaving: Leaving,
}

/// A scene that is being left.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Leaving {
    /// It goes on, drawn every frame: two scenes' cost while the change lasts.
    Lives,
    /// Its last picture stands: all but free.
    Rests,
}

impl Quality {
    pub const HIGH: Self = Self {
        scale: 1.0,
        samples: 4,
        shade: 2048,
        spots: 4,
        lamps: 24,
        air: 24,
        sparks: 1.0,
        haze: 40,
        swarms: 1.0,
        close: 8,
        mirror: 0.5,
        leaves: 1.0,
        leaving: Leaving::Lives,
    };
    pub const MIDDLE: Self = Self {
        scale: 0.8,
        samples: 4,
        shade: 1024,
        spots: 2,
        lamps: 20,
        air: 12,
        sparks: 0.6,
        haze: 28,
        swarms: 0.5,
        close: 8,
        mirror: 0.4,
        leaves: 0.6,
        leaving: Leaving::Lives,
    };
    /// A weak card.
    pub const LOW: Self = Self {
        scale: 0.6,
        samples: 1,
        shade: 1024,
        spots: 1,
        lamps: 16,
        air: 0,
        sparks: 0.3,
        haze: 16,
        swarms: 0.2,
        close: 4,
        mirror: 0.25,
        leaves: 0.35,
        leaving: Leaving::Rests,
    };
    /// No card at all: the picture is there, that is all.
    pub const PLAIN: Self = Self {
        scale: 0.4,
        samples: 1,
        shade: 512,
        spots: 0,
        lamps: 13,
        air: 0,
        sparks: 0.1,
        haze: 8,
        swarms: 0.05,
        close: 4,
        mirror: 0.0,
        leaves: 0.15,
        leaving: Leaving::Rests,
    };
}

const TIERS: [Quality; 4] = [Quality::PLAIN, Quality::LOW, Quality::MIDDLE, Quality::HIGH];

/// Watches what a frame costs the card and picks the finest tier that fits.
///
/// Down after half a second of too much; up only after ten seconds with room to spare, and
/// never back to a tier that failed twice: a picture that keeps changing is worse than a
/// plain one.
pub struct Governor {
    tier: usize,
    /// Milliseconds the card may take, e.g. 60 % of a frame at 120 Hz.
    budget: f32,
    mean: f32,
    seen: u32,
    calm: f32,
    hot: f32,
    failed: [u32; TIERS.len()],
}

impl Governor {
    pub fn new(software: bool, budget: f32) -> Self {
        Self {
            tier: if software { 0 } else { TIERS.len() - 1 },
            budget,
            mean: 0.0,
            seen: 0,
            calm: 0.0,
            hot: 0.0,
            failed: [0; TIERS.len()],
        }
    }

    /// Another screen or rate, another time for a frame. With more of it, what was too
    /// much gets another try; frames measured before say nothing. Called for every frame.
    pub fn aim(&mut self, budget: f32) {
        if budget != self.budget {
            (self.seen, self.hot, self.calm) = (0, 0.0, 0.0);
        }
        if budget > self.budget {
            self.failed = [0; TIERS.len()];
        }
        self.budget = budget;
    }

    pub fn quality(&self) -> Quality {
        TIERS[self.tier]
    }

    /// The card took `ms` for a frame `seconds` long. True when the tier changed.
    pub fn note(&mut self, ms: f32, seconds: f32) -> bool {
        // The first frames build what later ones only use.
        self.seen += 1;
        if self.seen < 20 {
            self.mean = ms;
            return false;
        }
        self.mean += (ms - self.mean) * 0.08;
        self.hot = if self.mean > self.budget {
            self.hot + seconds
        } else {
            0.0
        };
        self.calm = if self.mean < self.budget * 0.4 {
            self.calm + seconds
        } else {
            0.0
        };

        if self.hot > 0.5 && self.tier > 0 {
            self.failed[self.tier] += 1;
            return self.go(self.tier - 1);
        }
        if self.calm > 10.0 && self.tier + 1 < TIERS.len() && self.failed[self.tier + 1] < 2 {
            return self.go(self.tier + 1);
        }
        false
    }

    fn go(&mut self, tier: usize) -> bool {
        log::info!("stage: tier {} after {:.1} ms a frame", tier, self.mean);
        self.tier = tier;
        (self.seen, self.hot, self.calm) = (0, 0.0, 0.0);
        true
    }
}

/// Shares of the picture to each side a headset is drawn with, finest first: steps too
/// small to be seen.
const SIZES: [f32; 6] = [1.0, 0.93, 0.86, 0.8, 0.74, 0.68];
/// Times of frames drawn before a change that still arrive after it.
const STALE: u32 = 4;
/// Seconds with room to spare before a step up; doubled after one that did not hold.
const WAIT: f32 = 3.0;
const LONGEST_WAIT: f32 = 60.0;
/// Seconds after a step up within which a step down says it did not hold.
const HOLDS: f32 = 10.0;
/// Share of the budget a finer size is reckoned to stay within.
const ROOM: f32 = 0.92;
/// Share of the budget below which a richer tier is tried: what it costs is not known.
const RICHER: f32 = 0.6;
/// A frame this far over the budget costs two steps at once.
const FAR_OVER: f32 = 1.25;

/// Keeps a headset at its rate: the picture becomes a little smaller before a frame is
/// late, and only when the smallest size is not enough, a tier plainer. Unlike the
/// `Governor`, it judges by single frames, never changes the samples (new pipelines: a
/// hitch) and never leaves a picture standing before the eyes (`Leaving::Lives`).
pub struct Pacer {
    /// Milliseconds the card may take for a frame: below the frame's time, e.g. 9 of 11.1.
    budget: f32,
    tier: usize,
    size: usize,
    /// Frames over the budget in a row, and seconds with room to spare.
    over: u32,
    calm: f32,
    wait: f32,
    /// Seconds since the last step up.
    climbed: f32,
    stale: u32,
    failed: [u32; TIERS.len()],
}

impl Pacer {
    /// Begins with the finest.
    pub fn new(budget: f32) -> Self {
        Self {
            budget,
            tier: TIERS.len() - 1,
            size: 0,
            over: 0,
            calm: 0.0,
            wait: WAIT,
            climbed: HOLDS,
            stale: 0,
            failed: [0; TIERS.len()],
        }
    }

    pub fn quality(&self) -> Quality {
        Quality {
            scale: SIZES[self.size],
            samples: Quality::HIGH.samples,
            leaving: Leaving::Lives,
            ..TIERS[self.tier]
        }
    }

    /// The card took `ms` for a frame (`Stage::cost`), `seconds` after the last one told.
    /// True when the quality changed: then hand it to `Stage::refine`.
    pub fn note(&mut self, ms: f32, seconds: f32) -> bool {
        self.climbed += seconds;
        if self.stale > 0 {
            self.stale -= 1;
            return false;
        }

        // One late frame may be anything; two are the load.
        self.over = if ms > self.budget { self.over + 1 } else { 0 };
        if self.over >= 2 {
            return self.down(ms);
        }

        let room = match self.size.checked_sub(1) {
            Some(finer) => {
                let more = (SIZES[finer] / SIZES[self.size]).powi(2);
                ms * more < self.budget * ROOM
            }
            None => ms < self.budget * RICHER,
        };
        self.calm = if room { self.calm + seconds } else { 0.0 };
        self.calm >= self.wait && self.up()
    }

    fn down(&mut self, ms: f32) -> bool {
        if self.climbed < HOLDS {
            self.wait = (self.wait * 2.0).min(LONGEST_WAIT);
        }
        let steps = if ms > self.budget * FAR_OVER { 2 } else { 1 };
        let smallest = SIZES.len() - 1;
        if self.size < smallest {
            self.size = (self.size + steps).min(smallest);
        } else if self.tier > 0 {
            self.failed[self.tier] += 1;
            self.tier -= 1;
        } else {
            return false;
        }
        self.changed()
    }

    fn up(&mut self) -> bool {
        if self.size > 0 {
            self.size -= 1;
        } else if self.tier + 1 < TIERS.len() && self.failed[self.tier + 1] < 2 {
            self.tier += 1;
        } else {
            return false;
        }
        self.climbed = 0.0;
        self.changed()
    }

    fn changed(&mut self) -> bool {
        log::info!("stage: tier {} at {}", self.tier, SIZES[self.size]);
        (self.over, self.calm, self.stale) = (0, 0.0, STALE);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(governor: &mut Governor, ms: impl Fn(&Quality) -> f32, seconds: f32) -> u32 {
        (0..(seconds * 60.0) as i32)
            .filter(|_| governor.note(ms(&governor.quality()), 1.0 / 60.0))
            .count() as u32
    }

    #[test]
    fn it_settles_on_what_the_card_can_do() {
        let mut governor = Governor::new(false, 5.0);
        // HIGH takes 9 ms here, MIDDLE 1.5: tempting to go back up, wrong both times.
        let cost = |q: &Quality| if q.air > 12 { 9.0 } else { 1.5 };
        run(&mut governor, cost, 60.0);
        assert_eq!(governor.quality(), Quality::MIDDLE);
        assert_eq!(run(&mut governor, cost, 120.0), 0);
    }

    #[test]
    fn a_faster_screen_asks_for_less() {
        let mut governor = Governor::new(false, 10.0);
        assert_eq!(run(&mut governor, |_| 6.0, 5.0), 0);
        governor.aim(4.0);
        assert!(run(&mut governor, |_| 6.0, 5.0) > 0);
    }

    #[test]
    fn a_slower_screen_gives_the_finest_another_try() {
        let mut governor = Governor::new(false, 4.0);
        let cost = |q: &Quality| if q.air > 12 { 5.0 } else { 1.0 };
        run(&mut governor, cost, 60.0);
        assert_eq!(governor.quality(), Quality::MIDDLE);

        governor.aim(10.0);
        run(&mut governor, cost, 60.0);
        assert_eq!(governor.quality(), Quality::HIGH);
    }

    #[test]
    fn one_late_frame_changes_nothing() {
        let mut governor = Governor::new(false, 5.0);
        run(&mut governor, |_| 2.0, 1.0);
        assert!(!governor.note(60.0, 0.06));
        assert_eq!(run(&mut governor, |_| 2.0, 5.0), 0);
    }

    /// Another rate set: what was measured for the old budget says nothing about the new.
    #[test]
    fn a_new_budget_is_not_judged_by_old_frames() {
        let mut governor = Governor::new(false, 10.0);
        // nearly half a second too slow: a few more frames and it steps down
        assert_eq!(run(&mut governor, |_| 12.0, 0.8), 0);
        governor.aim(11.0);
        assert_eq!(run(&mut governor, |_| 12.0, 0.5), 0);
        // judged by the new one, it still steps down
        assert!(run(&mut governor, |_| 12.0, 1.0) > 0);
    }

    /// A frame at 90 Hz, and what the card may take of it.
    const PERIOD: f32 = 1000.0 / 90.0;
    const BUDGET: f32 = 9.0;
    /// Frames until the card's time of one is known.
    const LATE: usize = 3;

    /// Milliseconds a made-up card takes: a part no size changes, and the pixels'.
    fn card(q: &Quality, load: f32) -> f32 {
        let rich = if q.air > 12 { 1.0 } else { 0.8 };
        load * rich * (1.5 + 8.0 * q.scale * q.scale)
    }

    /// What a pacer did over `seconds`: for every frame the quality and what it took.
    fn paced(pacer: &mut Pacer, seconds: f32, load: impl Fn(f32) -> f32) -> Vec<(Quality, f32)> {
        let mut frames: Vec<(Quality, f32)> = Vec::new();
        for i in 0..(seconds * 90.0) as usize {
            let quality = pacer.quality();
            frames.push((quality, card(&quality, load(i as f32 / 90.0))));
            if let Some(&(_, ms)) = frames.get(i.wrapping_sub(LATE)) {
                pacer.note(ms, 1.0 / 90.0);
            }
        }
        frames
    }

    fn changes(frames: &[(Quality, f32)]) -> usize {
        frames.windows(2).filter(|two| two[0].0 != two[1].0).count()
    }

    fn missed(frames: &[(Quality, f32)]) -> usize {
        frames.iter().filter(|f| f.1 > PERIOD).count()
    }

    #[test]
    fn a_load_that_grows_is_met_before_a_frame_is_missed() {
        let mut pacer = Pacer::new(BUDGET);
        let frames = paced(&mut pacer, 40.0, |t| 0.7 + 0.8 * (t / 20.0).min(1.0));
        assert_eq!(missed(&frames), 0);
        assert!(pacer.quality().scale < 0.9);
    }

    #[test]
    fn under_a_steady_load_it_comes_to_rest() {
        for load in [0.5, 0.95, 1.0, 1.1, 1.3, 1.7] {
            let mut pacer = Pacer::new(BUDGET);
            let frames = paced(&mut pacer, 90.0, |_| load);
            assert_eq!(
                changes(&frames[30 * 90..]),
                0,
                "still changing under {load}"
            );
            assert_eq!(missed(&frames[90..]), 0, "frames missed under {load}");
        }
        // Noise of a tenth, right at what the card may take.
        let mut pacer = Pacer::new(BUDGET);
        let frames = paced(&mut pacer, 90.0, |t| 0.95 + 0.09 * (t * 37.0).sin());
        assert!(changes(&frames[30 * 90..]) <= 1, "it swings");
    }

    #[test]
    fn it_climbs_back_slowly_and_in_small_steps() {
        let mut pacer = Pacer::new(BUDGET);
        paced(&mut pacer, 10.0, |_| 1.5);
        let low = pacer.quality().scale;
        let frames = paced(&mut pacer, 60.0, |_| 0.6);
        assert_eq!(pacer.quality().scale, 1.0, "not back from {low}");
        let mut last = 0;
        for i in 1..frames.len() {
            let step = frames[i].0.scale - frames[i - 1].0.scale;
            if frames[i].0 == frames[i - 1].0 {
                continue;
            }
            assert!(step.abs() < 0.1, "a jump of {step}");
            assert!(i - last >= 90, "two steps within a second");
            last = i;
        }
    }

    #[test]
    fn one_slow_frame_changes_nothing_and_a_hopeless_load_goes_to_the_plainest() {
        let mut pacer = Pacer::new(BUDGET);
        paced(&mut pacer, 2.0, |_| 0.7);
        assert!(!pacer.note(40.0, 1.0 / 90.0));
        assert_eq!(changes(&paced(&mut pacer, 2.0, |_| 0.7)), 0);

        paced(&mut pacer, 20.0, |_| 5.0);
        let worst = pacer.quality();
        assert_eq!(worst.spots, Quality::PLAIN.spots);
        // Never other pipelines, never a picture that stands before the eyes.
        assert_eq!(worst.samples, Quality::HIGH.samples);
        assert_eq!(worst.leaving, Leaving::Lives);
    }
}
