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
    /// Steps along a ray through the air; 0: no beams, no soft corners.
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
    fn one_late_frame_changes_nothing() {
        let mut governor = Governor::new(false, 5.0);
        run(&mut governor, |_| 2.0, 1.0);
        assert!(!governor.note(60.0, 0.06));
        assert_eq!(run(&mut governor, |_| 2.0, 5.0), 0);
    }
}
