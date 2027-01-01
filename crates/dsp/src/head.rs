//! How the listener's head is turned in the room, and where a sound of the room is then
//! heard from. Axes as in [`crate::place`]: +x right, +y ahead, +z up.
//!
//! ```text
//!        room                      head turned right (yaw 90°)
//!      ♪ ahead                      ♪ now at the left ear
//!        │                          │
//!       (•)▲ nose                  (•)▶ nose
//! ```

use crate::place::Position;

/// Angles in radians, as an airplane's: first the yaw, then the pitch, then the roll. All
/// zero: the head looks ahead.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Head {
    /// Turned to the right.
    pub yaw: f32,
    /// Raised.
    pub pitch: f32,
    /// Tilted onto the right shoulder.
    pub roll: f32,
}

impl Head {
    /// Ahead when an angle is no number: it would fill the mix with NaN.
    pub fn finite(self) -> Head {
        match self.yaw.is_finite() && self.pitch.is_finite() && self.roll.is_finite() {
            true => self,
            false => Head::default(),
        }
    }

    /// The head's own right, ahead and up, as directions in the room.
    pub fn axes(self) -> [Position; 3] {
        let (sy, cy) = self.yaw.sin_cos();
        let (sp, cp) = self.pitch.sin_cos();
        let (sr, cr) = self.roll.sin_cos();
        let right = at(cy, -sy, 0.0);
        let ahead = at(sy * cp, cy * cp, sp);
        let up = at(-sy * sp, -cy * sp, cp);
        [mix(right, cr, up, -sr), ahead, mix(up, cr, right, sr)]
    }

    /// Where the head hears `point` of the room from.
    pub fn hears(self, point: Position) -> Position {
        let [right, ahead, up] = self.axes();
        at(dot(right, point), dot(ahead, point), dot(up, point))
    }
}

fn at(x: f32, y: f32, z: f32) -> Position {
    Position { x, y, z }
}

fn dot(a: Position, b: Position) -> f32 {
    a.x * b.x + a.y * b.y + a.z * b.z
}

fn mix(a: Position, by_a: f32, b: Position, by_b: f32) -> Position {
    at(
        a.x * by_a + b.x * by_b,
        a.y * by_a + b.y * by_b,
        a.z * by_a + b.z * by_b,
    )
}

#[cfg(test)]
mod tests {
    use std::f32::consts::FRAC_PI_2;

    use super::*;

    const AHEAD: Position = Position {
        x: 0.0,
        y: 1.0,
        z: 0.0,
    };

    fn near(a: Position, b: Position) -> bool {
        (a.x - b.x).abs() < 1e-5 && (a.y - b.y).abs() < 1e-5 && (a.z - b.z).abs() < 1e-5
    }

    #[test]
    fn a_head_turned_right_hears_the_front_at_its_left() {
        let head = Head {
            yaw: FRAC_PI_2,
            ..Head::default()
        };
        assert!(near(head.hears(AHEAD), at(-1.0, 0.0, 0.0)));
    }

    #[test]
    fn a_raised_head_hears_the_front_below() {
        let head = Head {
            pitch: FRAC_PI_2,
            ..Head::default()
        };
        assert!(near(head.hears(AHEAD), at(0.0, 0.0, -1.0)));
    }

    #[test]
    fn a_head_on_its_right_shoulder_hears_the_right_above() {
        let head = Head {
            roll: FRAC_PI_2,
            ..Head::default()
        };
        assert!(near(head.axes()[0], at(0.0, 0.0, -1.0)));
        assert!(near(head.hears(at(1.0, 0.0, 0.0)), at(0.0, 0.0, 1.0)));
    }

    #[test]
    fn a_turn_keeps_distances_and_angles() {
        let head = Head {
            yaw: 0.7,
            pitch: -0.4,
            roll: 0.2,
        };
        let [right, ahead, up] = head.axes();
        for (a, b) in [(right, ahead), (ahead, up), (up, right)] {
            assert!(dot(a, b).abs() < 1e-6);
        }
        assert!((head.hears(at(1.0, 2.0, 3.0)).distance() - 14f32.sqrt()).abs() < 1e-5);
        // Right × ahead is up: no mirror.
        let cross = at(
            right.y * ahead.z - right.z * ahead.y,
            right.z * ahead.x - right.x * ahead.z,
            right.x * ahead.y - right.y * ahead.x,
        );
        assert!(near(cross, up));
    }

    #[test]
    fn a_head_that_is_no_number_looks_ahead() {
        let odd = Head {
            yaw: f32::NAN,
            ..Head::default()
        };
        assert_eq!(odd.finite(), Head::default());
    }
}
