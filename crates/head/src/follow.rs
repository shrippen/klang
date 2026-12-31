//! From what a source sees to what is heard: the middle, a steady hand, a look ahead, and a
//! gentle way back to the front when the head is gone. No thread and no clock: time comes in.
//!
//! What is heard never jumps. A camera reads a head far aside unsurely: where its values
//! shake, they are followed sluggishly; a head lost there is held long, since one looks
//! aside for longer than a hand stays before the face.
//!
//! ```text
//!  Turn (source's frame) ─▶ against the middle ─▶ One Euro filter ─▶ a little ahead ─▶ trust ─▶ Head
//!                              ▲ the first calm look, or "front is here"          0 lost … 1 seen
//! ```

use std::f32::consts::{PI, TAU};

use klang_dsp::Head;

use crate::turn::Turn;

/// Seconds the head must look one way before that is the front, and by how many radians it may
/// move meanwhile (4°).
const SETTLE_S: f64 = 0.7;
const CALM: f32 = 0.07;
/// Seconds a lost head is taken to look on where it looked: a hand before the face.
const HOLD_S: f64 = 0.5;
/// The same for a head lost far aside of the camera, and from which angle that is (30°):
/// there the points model loses a face that is still there.
const ASIDE_HOLD_S: f64 = 5.0;
const ASIDE: f32 = 0.52;
/// Seconds the way back to the front takes, and the way from there to a head found again.
const AWAY_S: f32 = 1.5;
const BACK_S: f32 = 0.4;
/// Seconds looked ahead at full speed, against the camera's and the player's delay.
const AHEAD_S: f32 = 0.05;
/// Radians per second from which on the look ahead counts in full; slower is mostly noise.
const FAST: f32 = 1.0;
/// Radians per second the music turns at most (300°), and while the measure is unsure or
/// comes back after a gap (60°).
const MOST: f32 = 5.24;
const GENTLE: f32 = 1.05;
/// Radians a value jumps against its own course from one look to the next: from the first
/// (4°) it is doubted, from the second (8°) in full. A turn of the head stays under 2°.
const SHAKY: [f32; 2] = [0.07, 0.14];
/// Seconds after which half of a shake is forgotten.
const SHAKE_HALF_S: f32 = 0.5;
/// Hertz let through while in full doubt.
const DOUBT_HZ: f32 = 0.6;
/// What one look takes, for the first one after a gap.
const FRAME_S: f64 = 1.0 / 30.0;
/// Radians from where it should be at which the music has come back (1°).
const ARRIVED: f32 = 0.017;

/// The One Euro filter (Casiez, Roussel, Vogel 2012): calm at rest, quick on the move.
/// Hertz it lets through at rest, how much more per radian per second, and of the speed.
const CALM_HZ: f32 = 1.2;
const EAGER: f32 = 6.0;
const SPEED_HZ: f32 = 5.0;

#[derive(Default)]
pub(crate) struct Follow {
    /// Where the front is, in the source's frame.
    middle: Option<Turn>,
    /// Since when the head looks this way, while there is no front yet.
    calm: Option<(f64, Turn)>,
    /// The person said that the front is where the head looks next.
    told: bool,
    /// When it was last seen.
    seen: Option<f64>,
    /// When this was last asked.
    at: Option<f64>,
    angles: [Angle; 3],
    /// Where the head was last taken to look.
    last: Head,
    /// How far that is followed: 0 the front, 1 all the way.
    trust: f32,
    /// What the music got last.
    heard: Head,
    /// It is on its way back after a gap or to a new front, and goes gently.
    returning: bool,
    /// What the last look read against the front, unfiltered.
    measured: Option<Head>,
}

impl Follow {
    /// With the front where it was before; none: where the head looks at first.
    pub(crate) fn from(front: Option<Turn>) -> Follow {
        Follow {
            middle: front,
            ..Follow::default()
        }
    }

    pub(crate) fn front(&self) -> Option<Turn> {
        self.middle
    }

    /// What the last look read against the front, before anything is made of it.
    pub(crate) fn measured(&self) -> Option<Head> {
        self.measured
    }

    /// Where the head looks next is the front.
    pub(crate) fn centre(&mut self) {
        self.middle = None;
        self.told = true;
        // Asked for by the person: at once, not at the pace of a turn.
        (self.last, self.heard) = Default::default();
        self.returning = false;
    }

    /// The head at `now` (seconds), after a look that found it turned so, or did not.
    pub(crate) fn step(&mut self, now: f64, turn: Option<Turn>) -> Head {
        let passed = self.at.map_or(0.0, |at| (now - at).max(0.0) as f32);
        self.at = Some(now);
        match turn {
            Some(turn) => self.look(now, turn),
            // A head that went and came back begins anew.
            None => (self.calm, self.measured) = (None, None),
        }

        let hold = self.hold();
        let held = self.seen.is_some_and(|seen| now - seen <= hold);
        let step = match held && self.middle.is_some() {
            true => passed / BACK_S,
            false => -passed / AWAY_S,
        };
        self.trust = (self.trust + step).clamp(0.0, 1.0);
        // Eased: it neither starts nor stops with a jerk.
        let share = self.trust * self.trust * (3.0 - 2.0 * self.trust);
        self.turn_to(
            Head {
                yaw: self.last.yaw * share,
                pitch: self.last.pitch * share,
                roll: self.last.roll * share,
            },
            passed,
        )
    }

    /// Seconds a lost head stays where it was.
    fn hold(&self) -> f64 {
        let front = self.middle.map_or(0.0, |middle| middle.head().yaw);
        match (front + self.last.yaw).abs() >= ASIDE {
            true => ASIDE_HOLD_S,
            false => HOLD_S,
        }
    }

    /// Moves what is heard towards `wanted`, never faster than the music may turn.
    fn turn_to(&mut self, wanted: Head, passed: f32) -> Head {
        let gentle = self.returning || self.angles.iter().any(|angle| angle.doubt() > 0.0);
        let most = passed * if gentle { GENTLE } else { MOST };
        let towards = |is: f32, to: f32| is + (to - is).clamp(-most, most);
        self.heard = Head {
            yaw: towards(self.heard.yaw, wanted.yaw),
            pitch: towards(self.heard.pitch, wanted.pitch),
            roll: towards(self.heard.roll, wanted.roll),
        };
        if self.trust >= 1.0 && (wanted.yaw - self.heard.yaw).abs() < ARRIVED {
            self.returning = false;
        }
        self.heard
    }

    fn look(&mut self, now: f64, turn: Turn) {
        // Gone for a while: where it was says nothing about how fast it moves.
        let fresh = self.seen.is_none_or(|seen| now - seen > HOLD_S);
        self.seen = Some(now);

        if self.middle.is_none() {
            if !self.told && !self.calm(now, turn) {
                return;
            }
            self.told = false;
            self.calm = None;
            self.middle = Some(turn);
            self.angles = Default::default();
        }
        if fresh {
            self.returning = true;
            // Still turned aside: on from there, not anew from what this one look says.
            match self.trust > 0.0 {
                true => self.angles.iter_mut().for_each(|angle| angle.resume(now)),
                false => self.angles = Default::default(),
            }
        }

        let Some(middle) = self.middle else {
            return;
        };
        let head = middle.undone().after(turn).head();
        self.measured = Some(head);
        let [yaw, pitch, roll] = &mut self.angles;
        self.last = Head {
            yaw: yaw.next(now, head.yaw),
            pitch: pitch.next(now, head.pitch),
            roll: roll.next(now, head.roll),
        };
    }

    /// Whether the head has looked this way for long enough.
    fn calm(&mut self, now: f64, turn: Turn) -> bool {
        let (since, way) = *self.calm.get_or_insert((now, turn));
        let moved = way.undone().after(turn).head();
        if moved.yaw.abs().max(moved.pitch.abs()) > CALM {
            self.calm = Some((now, turn));
            return false;
        }
        now - since >= SETTLE_S
    }
}

/// One angle through the filter.
#[derive(Default)]
struct Angle {
    /// The time and the value of the last look, and the speed then.
    last: Option<(f64, f32)>,
    speed: f32,
    /// The last two values as measured.
    raw: [Option<f32>; 2],
    /// How far they lately jumped against their course.
    shake: f32,
}

impl Angle {
    /// The angle a little after `now`, when it was measured as `value`.
    fn next(&mut self, now: f64, value: f32) -> f32 {
        let Some((at, was)) = self.last else {
            self.last = Some((now, value));
            self.raw = [Some(value), None];
            return value;
        };
        let passed = (now - at) as f32;
        if passed <= 0.0 {
            return was;
        }

        self.weigh(value, passed);
        let doubt = self.doubt();
        let way = (value - was + PI).rem_euclid(TAU) - PI;
        self.speed += (way / passed - self.speed) * share(SPEED_HZ, passed);
        let eager = CALM_HZ + EAGER * self.speed.abs();
        let is = was + way * share(eager + (DOUBT_HZ - eager) * doubt, passed);
        self.last = Some((now, is));

        let trust = (self.speed.abs() / FAST).min(1.0);
        is + self.speed * trust * AHEAD_S * (1.0 - doubt)
    }

    /// Notes how far `value` lies off the course of the two before it.
    fn weigh(&mut self, value: f32, passed: f32) {
        self.shake *= 0.5f32.powf(passed / SHAKE_HALF_S);
        if let [Some(one), Some(two)] = self.raw {
            self.shake = self.shake.max((value - 2.0 * one + two).abs());
        }
        self.raw = [Some(value), self.raw[0]];
    }

    /// 0 for a steady measure, 1 for one that cannot be trusted.
    fn doubt(&self) -> f32 {
        let [from, full] = SHAKY;
        ((self.shake - from) / (full - from)).clamp(0.0, 1.0)
    }

    /// Goes on from the last value after a gap, as if it were one look old.
    fn resume(&mut self, now: f64) {
        self.last = self.last.map(|(_, was)| (now - FRAME_S, was));
        self.speed = 0.0;
        self.raw = [None; 2];
    }
}

/// What a low-pass at `hz` takes of a new value after `passed` seconds.
fn share(hz: f32, passed: f32) -> f32 {
    let turns = TAU * hz * passed;
    turns / (turns + 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::turn::tests::{degrees, near, turned};

    /// Looks every frame for `seconds` from `from` on; the last head.
    fn watch(
        follow: &mut Follow,
        from: f64,
        seconds: f64,
        mut turn: impl FnMut(f64) -> Option<Turn>,
    ) -> Vec<[f32; 3]> {
        let frames = (seconds / FRAME_S).round() as usize;
        (0..frames)
            .map(|frame| {
                let passed = frame as f64 * FRAME_S;
                degrees(follow.step(from + passed, turn(passed)))
            })
            .collect()
    }

    /// A camera above the screen sees a head that looks at the screen from above.
    fn front() -> Turn {
        turned(12.0, -15.0, 3.0)
    }

    fn settled() -> Follow {
        let mut follow = Follow::default();
        watch(&mut follow, 0.0, 2.0, |_| Some(front()));
        follow
    }

    #[test]
    fn where_one_looks_first_is_the_front() {
        let heads = watch(&mut Follow::default(), 0.0, 2.0, |_| Some(front()));
        assert!(heads.iter().all(|head| near(*head, [0.0; 3], 0.1)));
    }

    #[test]
    fn the_front_is_no_look_in_passing() {
        // One sits down, still turning for a second and a half, and then looks ahead.
        let mut follow = Follow::default();
        let turn = |passed: f64| 60.0 * (1.0 - (passed / 1.5).min(1.0)) as f32;
        watch(&mut follow, 0.0, 4.0, |passed| {
            Some(front().after(turned(turn(passed), 0.0, 0.0)))
        });
        let head = degrees(follow.step(4.0, Some(front())));
        assert!(near(head, [0.0; 3], 1.0), "{head:?}");
    }

    #[test]
    fn a_turn_counts_from_the_front() {
        let turn = front().after(turned(40.0, 0.0, 0.0));
        let heads = watch(&mut settled(), 2.0, 2.0, |_| Some(turn));
        let last = *heads.last().unwrap();
        assert!(near(last, [40.0, 0.0, 0.0], 0.5), "{last:?}");
    }

    #[test]
    fn the_front_can_be_set_anew() {
        let mut follow = settled();
        let aside = front().after(turned(-30.0, 5.0, 0.0));
        watch(&mut follow, 2.0, 2.0, |_| Some(aside));
        follow.centre();
        let heads = watch(&mut follow, 4.0, 1.0, |_| Some(aside));
        assert!(heads.iter().all(|head| near(*head, [0.0; 3], 0.1)));
    }

    #[test]
    fn a_lost_head_is_held_and_then_goes_gently_to_the_front() {
        let mut follow = settled();
        let turn = front().after(turned(12.0, 0.0, 0.0));
        watch(&mut follow, 2.0, 2.0, |_| Some(turn));
        let heads = watch(&mut follow, 4.0, 3.0, |_| None);
        let yaw = |seconds: f64| heads[(seconds / FRAME_S) as usize][0];
        assert!((yaw(0.3) - 12.0).abs() < 1.0, "held: {}", yaw(0.3));
        assert!((1.5..10.5).contains(&yaw(1.2)), "going: {}", yaw(1.2));
        assert_eq!(yaw(2.5), 0.0);

        let most = heads
            .windows(2)
            .map(|pair| (pair[0][0] - pair[1][0]).abs())
            .fold(0.0, f32::max);
        assert!(most < 2.0, "{most}° in one frame");
    }

    /// The largest change of the yaw from one frame to the next, in degrees.
    fn largest_step(heads: &[[f32; 3]]) -> f32 {
        let steps = heads.windows(2).map(|pair| (pair[0][0] - pair[1][0]).abs());
        steps.fold(0.0, f32::max)
    }

    fn least(heads: &[[f32; 3]]) -> f32 {
        heads
            .iter()
            .map(|head| head[0])
            .fold(f32::INFINITY, f32::min)
    }

    /// As measured at a real camera: calm to 33°, above that jumps of up to 8° either way,
    /// lost at 38°, found again. The camera is level with the head, so these are its angles.
    #[test]
    fn an_unsure_measure_far_aside_neither_jumps_nor_swings_to_the_front() {
        let front = turned(0.0, -15.0, 0.0);
        let at = |yaw: f32| Some(front.after(turned(yaw, 0.0, 0.0)));
        let jumpy = |passed: f64| at(35.0 + 8.0 * ((passed * 997.0).sin() as f32));
        let mut follow = Follow::default();
        watch(&mut follow, 0.0, 2.0, |_| at(0.0));
        let calm = watch(&mut follow, 2.0, 3.0, |passed| {
            at(33.0 * (passed / 1.5).min(1.0) as f32)
        });
        assert!((calm.last().unwrap()[0] - 33.0).abs() < 1.0, "{calm:?}");

        let mut aside = vec![*calm.last().unwrap()];
        aside.extend(watch(&mut follow, 5.0, 3.0, jumpy));
        aside.extend(watch(&mut follow, 8.0, 0.1, |_| at(38.0)));
        aside.extend(watch(&mut follow, 8.1, 2.0, |_| None));
        aside.extend(watch(&mut follow, 10.1, 1.0, jumpy));
        // Seen and lost by turns.
        aside.extend(watch(&mut follow, 11.1, 2.0, |passed| {
            jumpy(passed).filter(|_| ((passed * 10.0) as u32).is_multiple_of(2))
        }));
        let step = largest_step(&aside);
        assert!(step <= 2.01, "{step}° in one frame");
        let back = least(&aside);
        assert!(back > 28.0, "swung to the front, to {back}°");
    }

    #[test]
    fn a_head_lost_far_aside_is_held_long_and_comes_back_gently() {
        let mut follow = settled();
        let turn = front().after(turned(38.0, 0.0, 0.0));
        let mut heads = watch(&mut follow, 2.0, 3.0, |_| Some(turn));
        heads.extend(watch(&mut follow, 5.0, 4.0, |_| None));
        let held = heads.last().unwrap()[0];
        assert!((held - 38.0).abs() < 1.0, "held at {held}°");

        // It looks ahead again.
        let found = watch(&mut follow, 9.0, 2.0, |_| Some(front()));
        heads.extend(found);
        let last = heads.last().unwrap()[0];
        assert!(last.abs() < 1.0, "back at {last}°");
        let step = largest_step(&heads[90..]);
        assert!(step <= 2.01, "{step}° in one frame");

        // Gone for good: to the front in the end.
        watch(&mut follow, 11.0, 3.0, |_| Some(turn));
        let gone = watch(&mut follow, 14.0, 10.0, |_| None);
        assert_eq!(gone.last().unwrap()[0], 0.0);
        assert!(largest_step(&gone) <= 2.01);
    }

    #[test]
    fn a_head_found_again_is_followed_from_the_old_front() {
        let mut follow = settled();
        watch(&mut follow, 2.0, 5.0, |_| None);
        let turn = front().after(turned(25.0, 0.0, 0.0));
        let heads = watch(&mut follow, 7.0, 1.5, |_| Some(turn));
        assert!(heads[0][0].abs() < 3.0, "a jump to {}", heads[0][0]);
        assert!((heads.last().unwrap()[0] - 25.0).abs() < 0.5);
    }

    #[test]
    fn a_still_head_does_not_tremble() {
        let mut follow = settled();
        // The camera's noise: up to 0.5° to either side.
        let noise = |passed: f64| ((passed * 997.0).sin() * 0.5) as f32;
        let heads = watch(&mut follow, 2.0, 5.0, |passed| {
            Some(front().after(turned(noise(passed), 0.0, 0.0)))
        });
        let most = heads
            .iter()
            .map(|head| head[0].abs())
            .fold(0.0f32, f32::max);
        assert!(most < 0.3, "{most}°");
    }

    /// 60° in half a second, as one turns to a voice: seen without delay, the head heard is
    /// ahead of it on the way, against the delay of the camera, and hardly overshoots.
    #[test]
    fn a_quick_turn_is_followed_without_lagging() {
        let turn = |passed: f64| {
            let part = (passed / 0.5).clamp(0.0, 1.0);
            60.0 * (10.0 * part.powi(3) - 15.0 * part.powi(4) + 6.0 * part.powi(5)) as f32
        };
        let heads = watch(&mut settled(), 2.0, 1.5, |passed| {
            Some(front().after(turned(turn(passed), 0.0, 0.0)))
        });
        let most = heads.iter().map(|head| head[0]).fold(0.0f32, f32::max);
        assert!(most < 66.0, "overshoots to {most}°");
        let half = heads.iter().position(|head| head[0] >= 30.0).unwrap();
        let late = half as f64 * FRAME_S - 0.25;
        assert!(late < 0.02, "half way {late} s late");
    }
}
