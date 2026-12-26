//! A camera that glides from one view to another. Its aim may change on the way: neither
//! place nor speed jumps.
//!
//! ```text
//!  head_for(B) ──► A ~~~~~► B     head_for(C) on the way: bends off towards C with the
//!                      ╲~~► C     speed it has
//! ```
//!
//! Each number of a view hangs on a spring that just does not swing (critically damped),
//! solved exactly: the frame rate changes nothing. For a headset, glide the seat and put
//! the head on it (`View::carry`): the head's pose is never written.

use glam::{Quat, Vec4};

use crate::view::{Lens, View};

/// Stiffness times seconds at which a spring from rest has 1 % of its way left.
const SETTLED: f32 = 6.64;

/// Four numbers and how fast they change.
#[derive(Clone, Copy)]
struct Spring {
    now: Vec4,
    speed: Vec4,
}

impl Spring {
    fn at(now: Vec4) -> Self {
        Self {
            now,
            speed: Vec4::ZERO,
        }
    }

    fn step(&mut self, aim: Vec4, stiff: f32, seconds: f32) {
        let off = self.now - aim;
        let push = self.speed + off * stiff;
        let left = (-stiff * seconds).exp();
        self.now = aim + (off + push * seconds) * left;
        self.speed = (self.speed - push * (stiff * seconds)) * left;
    }
}

pub struct Glide {
    place: Spring,
    /// The quaternion's numbers, not kept at length 1: `view` does that.
    turn: Spring,
    lens: Spring,
    to: View,
    stiff: f32,
}

fn glass(lens: Lens) -> Vec4 {
    Vec4::new(lens.left, lens.right, lens.up, lens.down)
}

impl Glide {
    /// At rest at `view`.
    pub fn at(view: View) -> Self {
        Self {
            place: Spring::at(view.at.extend(0.0)),
            turn: Spring::at(Vec4::from(view.turned)),
            lens: Spring::at(glass(view.lens)),
            to: view,
            stiff: SETTLED,
        }
    }

    /// Goes to `view`, all but there after `seconds`.
    pub fn head_for(&mut self, view: View, seconds: f32) {
        self.to = view;
        self.stiff = SETTLED / seconds.max(1e-3);
    }

    /// `seconds` further on: where it is seen from now.
    pub fn step(&mut self, seconds: f32) -> View {
        let seconds = seconds.max(0.0);
        // A turn and its negative are the same: the nearer one is the short way.
        let mut turn = Vec4::from(self.to.turned);
        if turn.dot(self.turn.now) < 0.0 {
            turn = -turn;
        }
        let aims = [self.to.at.extend(0.0), turn, glass(self.to.lens)];
        for (spring, aim) in [&mut self.place, &mut self.turn, &mut self.lens]
            .into_iter()
            .zip(aims)
        {
            spring.step(aim, self.stiff, seconds);
        }
        self.view()
    }

    pub fn view(&self) -> View {
        let [left, right, up, down] = self.lens.now.to_array();
        View {
            at: self.place.now.truncate(),
            turned: Quat::from_vec4(self.turn.now).normalize(),
            lens: Lens {
                left,
                right,
                up,
                down,
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use glam::{Quat, Vec3, vec3};

    use super::*;
    use crate::view::Lens;

    const FRAME: f32 = 1.0 / 60.0;

    fn view(x: f32, turn: f32, height: f32) -> View {
        View {
            at: vec3(x, 1.0, 0.0),
            turned: Quat::from_rotation_y(turn),
            lens: Lens::even(height, 1.5),
        }
    }

    /// Where it is and looks, as numbers.
    fn numbers(v: &View) -> [f32; 6] {
        let ahead = v.turned * Vec3::NEG_Z;
        [v.at.x, v.at.y, ahead.x, ahead.y, ahead.z, v.lens.up]
    }

    /// The largest change of speed between two frames, over a ride retargeted twice.
    fn jolt(frames: usize) -> (f32, f32) {
        let mut glide = Glide::at(view(0.0, 0.0, 1.0));
        glide.head_for(view(4.0, 1.5, 0.6), 1.0);
        let mut seen = vec![numbers(&view(0.0, 0.0, 1.0)); 3];
        for frame in 0..frames {
            if frame == 20 {
                glide.head_for(view(-3.0, -2.0, 1.2), 1.0);
            }
            if frame == 45 {
                glide.head_for(view(2.0, 3.0, 0.8), 1.0);
            }
            seen.push(numbers(&glide.step(FRAME)));
        }
        let (mut step, mut jolt) = (0.0f32, 0.0f32);
        for three in seen.windows(3) {
            for i in 0..6 {
                step = step.max((three[2][i] - three[1][i]).abs());
                jolt = jolt.max((three[2][i] - 2.0 * three[1][i] + three[0][i]).abs());
            }
        }
        (step, jolt)
    }

    #[test]
    fn neither_place_nor_speed_jumps_when_the_aim_changes() {
        let (step, jolt) = jolt(180);
        // Seven metres in a second: 0.12 m a frame on average, never at once.
        assert!(step < 0.5, "a jump of {step}");
        assert!(jolt < 0.09, "speed jumps by {jolt}");
    }

    #[test]
    fn it_arrives_in_the_time_said() {
        let (from, to) = (view(0.0, 0.0, 1.0), view(4.0, 1.5, 0.6));
        let mut glide = Glide::at(from);
        glide.head_for(to, 1.0);
        let half = glide.step(0.5);
        assert!(half.at.x > 0.5 && half.at.x < 3.9, "{half:?}");
        let there = glide.step(0.5);
        for (a, b) in numbers(&there).into_iter().zip(numbers(&to)) {
            assert!((a - b).abs() < 0.06, "{there:?}");
        }
    }

    #[test]
    fn the_frame_rate_changes_nothing() {
        let (mut fine, mut coarse) = (
            Glide::at(view(0.0, 0.0, 1.0)),
            Glide::at(view(0.0, 0.0, 1.0)),
        );
        fine.head_for(view(4.0, 1.5, 0.6), 1.0);
        coarse.head_for(view(4.0, 1.5, 0.6), 1.0);
        let a = (0..60).map(|_| fine.step(FRAME)).last().expect("frames");
        let b = (0..30)
            .map(|_| coarse.step(2.0 * FRAME))
            .last()
            .expect("frames");
        for (a, b) in numbers(&a).into_iter().zip(numbers(&b)) {
            assert!((a - b).abs() < 1e-3, "{a} {b}");
        }
    }

    #[test]
    fn a_head_is_carried_not_overwritten() {
        let seat = view(4.0, 1.5, 0.6);
        let head = View {
            at: vec3(0.1, 0.2, 0.0),
            turned: Quat::from_rotation_x(0.3),
            lens: Lens::even(1.7, 1.0),
        };
        let eye = seat.carry(&head);
        assert_eq!(eye.lens, head.lens);
        assert!((eye.at - (seat.at + seat.turned * head.at)).length() < 1e-5);
        assert!(eye.turned.angle_between(seat.turned * head.turned) < 1e-3);
    }
}
