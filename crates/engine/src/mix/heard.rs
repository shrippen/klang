//! The second of the lead that is heard: what the stage rendered, less what is still on
//! its way to the ear.
//!
//! ```text
//!  stage ─▶ stretcher ─▶ chain ─▶ output ring ─▶ device ─▶ ear
//!    ▲                                                      ▲
//!    stage_s                                              told_s
//! ```

/// The stage going back further than this began anew (a loop's next round), it did not
/// only settle.
const ROUND_S: f64 = 0.5;

/// Where the lead stands, in seconds of its song.
#[derive(Clone, Copy)]
pub(super) struct Place {
    /// As far as the stage is.
    pub(super) stage_s: f64,
    /// Where this run of it began: its start, or where it was sought to.
    pub(super) from_s: f64,
    /// Song seconds between the stage and the ear.
    pub(super) behind_s: f64,
}

#[derive(Default)]
pub(super) struct Heard {
    stage_s: f64,
    told_s: f64,
    /// Sought: the place may go back.
    jumped: bool,
}

impl Heard {
    pub(super) fn jumped(&mut self) {
        self.jumped = true;
    }

    /// Never before where the run began, and never going back but with a jump or another
    /// lead (`changed`): a device that says it got slower holds the place where it is.
    pub(super) fn told(&mut self, place: Place, changed: bool) -> f64 {
        let anew = changed || self.jumped || place.stage_s < self.stage_s - ROUND_S;
        let floor = place.from_s.min(place.stage_s).max(0.0);
        let heard = (place.stage_s - place.behind_s).max(floor);
        self.told_s = match anew {
            true => heard,
            false => heard.max(self.told_s),
        };
        self.stage_s = place.stage_s;
        self.jumped = false;
        self.told_s
    }
}
