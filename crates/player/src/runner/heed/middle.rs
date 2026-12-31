//! Finding the listener's middle: where the head looks when it looks at the screen one
//! listens before.
//!
//! ```text
//!  asked ─▶ first look ─▶ 3 s countdown ─▶ 1 s of looks ─▶ their mean, if the head
//!           of the camera                                  was there and still
//! ```

use std::time::{Duration, Instant};

use klang_dsp::Head;
use klang_head::{Glance, Turn};

use crate::HeadTrouble;
use crate::settings::Middle;

const COUNTDOWN: Duration = Duration::from_secs(3);
/// How long the head is looked at.
const HOLD: Duration = Duration::from_secs(1);
/// A camera that gives no look for so long after it was asked is given up.
const SILENT: Duration = Duration::from_secs(15);
/// "Front is here" waits this long for a face.
const AT_ONCE: Duration = Duration::from_secs(5);
/// Looks a mean needs, and the share of looks that must show a face.
const LOOKS: usize = 5;
const SEEN: (usize, usize) = (3, 4);
/// The most a look may lie off the mean of a still head: 5°, what a camera far aside trembles.
const STILL: f32 = 0.09;

/// How far calibrating is, or how it ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Calibrating {
    /// Whole seconds until the head is looked at.
    Countdown(u32),
    Hold,
    Done,
    /// The head moved: nothing is taken.
    Moved,
    /// The head was not to be seen: nothing is taken.
    Unseen,
    /// The camera does not work; why, unless it just stayed silent.
    Failed(Option<HeadTrouble>),
}

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Way {
    /// With the countdown.
    Guided,
    /// "Front is here": the next look with a face.
    AtOnce,
}

pub(super) enum Step {
    Going(Calibrating),
    Ended(Calibrating),
    /// The front, and what the settings keep of it.
    Found(Turn, Middle),
}

pub(super) struct Calibration {
    pub(super) way: Way,
    asked: Instant,
    /// When the camera gave its first look.
    first: Option<Instant>,
    looks: Vec<Glance>,
}

impl Calibration {
    pub(super) fn new(way: Way, now: Instant) -> Calibration {
        Calibration {
            way,
            asked: now,
            first: None,
            looks: Vec::new(),
        }
    }

    pub(super) fn step(&mut self, now: Instant, looks: Vec<Glance>) -> Step {
        if self.way == Way::AtOnce {
            return match looks.iter().find(|look| look.camera.is_some()) {
                Some(look) => found(&[*look]),
                None if now.saturating_duration_since(self.asked) < AT_ONCE => {
                    Step::Going(Calibrating::Hold)
                }
                None => Step::Ended(Calibrating::Unseen),
            };
        }

        if self.first.is_none() && !looks.is_empty() {
            self.first = Some(now);
        }
        let Some(first) = self.first else {
            return match now - self.asked < SILENT {
                true => Step::Going(Calibrating::Countdown(COUNTDOWN.as_secs() as u32)),
                false => Step::Ended(Calibrating::Failed(None)),
            };
        };

        let passed = now - first;
        if passed < COUNTDOWN {
            let left = (COUNTDOWN - passed).as_secs_f32().ceil() as u32;
            return Step::Going(Calibrating::Countdown(left));
        }
        self.looks.extend(looks);
        if passed < COUNTDOWN + HOLD {
            return Step::Going(Calibrating::Hold);
        }
        self.judged()
    }

    fn judged(&self) -> Step {
        let faces: Vec<Glance> = self
            .looks
            .iter()
            .filter(|look| look.camera.is_some())
            .copied()
            .collect();
        let (part, of) = SEEN;
        if faces.len() < LOOKS || faces.len() * of < self.looks.len() * part {
            return Step::Ended(Calibrating::Unseen);
        }
        let mean = mean(&faces);
        let off = |head: Head| {
            let off = [
                head.yaw - mean.yaw,
                head.pitch - mean.pitch,
                head.roll - mean.roll,
            ];
            off.iter().any(|off| off.abs() > STILL)
        };
        if faces.iter().filter_map(|look| look.camera).any(off) {
            return Step::Ended(Calibrating::Moved);
        }
        found(&faces)
    }
}

/// The mean of the angles; a face before a camera is far from where they wrap.
fn mean(faces: &[Glance]) -> Head {
    let count = faces.len().max(1) as f32;
    let mut mean = Head::default();
    for head in faces.iter().filter_map(|look| look.camera) {
        mean.yaw += head.yaw / count;
        mean.pitch += head.pitch / count;
        mean.roll += head.roll / count;
    }
    mean
}

fn found(faces: &[Glance]) -> Step {
    let front = Turn::of_head(mean(faces));
    let count = faces.len().max(1) as f32;
    let mut toward = [0.0; 3];
    for look in faces {
        (0..3).for_each(|axis| toward[axis] += look.toward[axis] / count);
    }
    let camera = front.camera_at(toward);
    Step::Found(
        front,
        Middle {
            front: front.parts(),
            yaw: camera.yaw.to_degrees(),
            pitch: camera.pitch.to_degrees(),
        },
    )
}
