//! From what a source sees to what is heard: the middle, a steady hand, a look ahead, and a
//! gentle way back to the front when the head is gone. No thread and no clock: time comes in.
//!
//! What is heard never jumps. A camera reads a head far aside unsurely and loses it there, and
//! a hand before the face makes it see the head somewhere else for a few pictures. One rule for
//! both, and none for a smooth movement however quick:
//!
//! ```text
//!  a value no head can have reached (by the two looks before and their times) ─┐
//!    over after three looks on a smooth course, if the model is sure           ├─▶ doubt 0 … 1
//!  a model that is not sure of the face ───────────────────────────────────────┘      │
//!                                       sluggish, a low top speed, no look ahead ◀───┘
//! ```
//!
//! ```text
//!  Turn (source's frame) ─▶ against the middle ─▶ One Euro filter ─▶ a little ahead ─▶ trust ─▶ Head
//!                              ▲ the first calm look, or "front is here"          0 lost … 1 seen
//! ```
//!
//! The limits are set by a recording of a real head (`fixtures/aufnahme.yaml`).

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
/// Seconds looked ahead against the camera's and the player's delay, on top of the age of the
/// look (an age counts no further than 0.1 s), and by how many radians at most (3°): more
/// shoots past where a head turns back.
const AHEAD_S: f32 = 0.05;
const MOST_AGE_S: f64 = 0.1;
const MOST_LEAD: f32 = 0.052;
/// Radians per second from which on the look ahead counts in full; slower is mostly noise.
const FAST: f32 = 1.0;
/// Radians per second the music turns at most: 400°, gliding down to 60° in full doubt and on
/// the way back from far away. One step counts for no more than 0.2 s (a lost picture of a
/// slow camera), on the way back for no more than 0.1 s.
const MOST: f32 = 6.98;
const GENTLE: f32 = 1.05;
const LONGEST_STEP_S: f32 = 0.2;
const BACK_STEP_S: f32 = 0.1;
/// Seconds without a head after which the filter begins anew: longer than a quick turn is out
/// of the camera's sight.
const FRESH_S: f64 = 0.6;
/// Radians between what is heard and a head found again from which the way there goes gently
/// (14°); it is over when the two are 1° apart.
const FAR: f32 = 0.25;
const ARRIVED: f32 = 0.017;
/// A value may lie off the course of the two before by what speeding up by 6500°/s² makes of it,
/// and by no less than 6°. A head stays below that; a jumping measure does not.
const SPEEDING_UP: f32 = 113.0;
const NOISE: f32 = 0.105;
/// Seconds of doubt after such a jump, and over how many at their end it fades. With a model
/// that is sure it is over after so many looks without a jump: a head that only seemed to jump
/// must not drag.
const DOUBT_S: f32 = 1.8;
const FADE_S: f32 = 0.3;
const SMOOTH_LOOKS: u8 = 3;
/// How sure the model is of a face seen well, and from where down it is not trusted at all.
const SURE: f32 = 0.97;
const UNSURE: f32 = 0.8;
/// Hertz let through while in full doubt.
const DOUBT_HZ: f32 = 0.6;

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
    /// Where the head was last taken to look, and how much further the music may look ahead
    /// of that while it is seen.
    last: Head,
    lead: Head,
    /// How far that is followed: 0 the front, 1 all the way.
    trust: f32,
    /// What the music got last.
    heard: Head,
    /// It is on its way to a head found far from what is heard, and goes gently.
    returning: bool,
    /// What the last look read against the front, unfiltered; none where it saw no head.
    measured: Option<Head>,
    /// Seconds of doubt left after a jump, and because the model is not sure.
    jump_s: f32,
    unsure_s: f32,
    /// Looks without a jump by a model that was sure, in a row.
    smooth: u8,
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
        (self.last, self.lead, self.heard) = Default::default();
        self.returning = false;
    }

    /// [`Follow::step_aged`] for a look that took no time.
    #[cfg(test)]
    pub(crate) fn step(&mut self, now: f64, turn: Option<Turn>) -> Head {
        self.step_aged(now, 0.0, turn, 1.0)
    }

    /// The head at `now` (seconds), after a look at a picture taken `age` seconds before that
    /// found it turned so, or did not; `sure` (0 to 1) says how sure the model was of the face.
    pub(crate) fn step_aged(&mut self, now: f64, age: f64, turn: Option<Turn>, sure: f32) -> Head {
        let passed = self.at.map_or(0.0, |at| (now - at).max(0.0) as f32);
        self.at = Some(now);
        self.jump_s = (self.jump_s - passed).max(0.0);
        self.unsure_s = (self.unsure_s - passed).max(0.0);
        match turn {
            Some(turn) => self.look(now, age, turn, sure),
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

        // Eased: it neither starts nor stops with a jerk. A head out of sight is where it was
        // last seen, not where it was heading.
        let share = self.trust * self.trust * (3.0 - 2.0 * self.trust);
        let lead = self.measured.map_or(Head::default(), |_| self.lead);
        self.turn_to(
            Head {
                yaw: (self.last.yaw + lead.yaw) * share,
                pitch: (self.last.pitch + lead.pitch) * share,
                roll: (self.last.roll + lead.roll) * share,
            },
            passed,
        )
    }

    /// 0 for a measure to follow, 1 for one that cannot be trusted.
    fn doubt(&self) -> f32 {
        (self.jump_s.max(self.unsure_s) / FADE_S).min(1.0)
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
        let (gentle, longest) = match self.returning {
            true => (1.0, BACK_STEP_S),
            false => (self.doubt(), LONGEST_STEP_S),
        };
        let most = passed.min(longest) * (MOST + (GENTLE - MOST) * gentle);
        let towards = |is: f32, to: f32| is + (to - is).clamp(-most, most);
        self.heard = Head {
            yaw: towards(self.heard.yaw, wanted.yaw),
            pitch: towards(self.heard.pitch, wanted.pitch),
            roll: towards(self.heard.roll, wanted.roll),
        };

        if self.trust >= 1.0 && apart(wanted, self.heard) < ARRIVED {
            self.returning = false;
        }
        self.heard
    }

    fn look(&mut self, now: f64, age: f64, turn: Turn, sure: f32) {
        // Gone for a while: where it was says nothing about how fast it moves.
        let fresh = self.seen.is_none_or(|seen| now - seen > FRESH_S);
        let lost = self.measured.is_none();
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
        let Some(middle) = self.middle else {
            return;
        };
        let head = middle.undone().after(turn).head();
        self.measured = Some(head);
        if fresh {
            self.angles = Default::default();
        }
        // A head found far from what is heard is turned to gently.
        if fresh && apart(head, self.heard) > FAR {
            self.returning = true;
        }

        // The filter goes by when the pictures were taken: computing takes its own time.
        let age = age.clamp(0.0, MOST_AGE_S);
        let taken = now - age;
        let values = [head.yaw, head.pitch, head.roll];
        self.weigh(taken, values, sure);

        let doubt = self.doubt();
        self.angles
            .iter_mut()
            .zip(values)
            .for_each(|(angle, value)| angle.next(taken, value, doubt));
        // The speed across a lost look says nothing about the speed now.
        if lost {
            self.angles.iter_mut().for_each(|angle| angle.speed = 0.0);
        }

        let [yaw, pitch, roll] = &self.angles;
        let ahead = AHEAD_S + age as f32;
        let lead = |a: &Angle| {
            let trust = (a.speed.abs() / FAST).min(1.0);
            (a.speed * trust * ahead).clamp(-MOST_LEAD, MOST_LEAD) * (1.0 - doubt)
        };
        self.last = Head {
            yaw: yaw.is,
            pitch: pitch.is,
            roll: roll.is,
        };
        self.lead = Head {
            yaw: lead(yaw),
            pitch: lead(pitch),
            roll: lead(roll),
        };
    }

    /// Doubts a look that jumped, or one the model is not sure of.
    fn weigh(&mut self, taken: f64, values: [f32; 3], sure: f32) {
        let mut angles = self.angles.iter().zip(values);
        let jumped = angles.any(|(angle, value)| angle.jumps(taken, value));
        let unsure = ((SURE - sure) / (SURE - UNSURE)).clamp(0.0, 1.0);
        self.unsure_s = self.unsure_s.max(unsure * FADE_S);
        if jumped {
            self.jump_s = DOUBT_S;
        }

        if jumped || unsure > 0.0 {
            self.smooth = 0;
            return;
        }
        self.smooth = self.smooth.saturating_add(1);
        if self.smooth >= SMOOTH_LOOKS {
            self.jump_s = 0.0;
        }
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

/// The most any of the angles of two heads differ.
fn apart(one: Head, other: Head) -> f32 {
    let yaw = (one.yaw - other.yaw).abs();
    let pitch = (one.pitch - other.pitch).abs();
    yaw.max(pitch).max((one.roll - other.roll).abs())
}

/// One angle through the filter.
#[derive(Default)]
struct Angle {
    /// The last two looks as measured, the newer first: their times and values.
    raw: [Option<(f64, f32)>; 2],
    /// The value through the filter, and its speed.
    is: f32,
    speed: f32,
}

impl Angle {
    /// Whether `value`, measured at `now`, is further off the course of the two looks before,
    /// by their times, than a head can get: a slow camera or a lost picture is no jump.
    fn jumps(&self, now: f64, value: f32) -> bool {
        let [Some((at, one)), Some((earlier, two))] = self.raw else {
            return false;
        };
        let step = (now - at) as f32;
        let before = (at - earlier) as f32;
        if step <= 0.0 {
            return false;
        }
        // Two pictures handed on at once say little about a speed.
        let on = (step / before.max(step / 2.0)).min(2.0);
        let predicted = one + (one - two) * on;
        let allowed = NOISE.max(SPEEDING_UP * step * (step + before) / 2.0);
        (value - predicted).abs() > allowed
    }

    /// Takes the look at `now` that measured `value`.
    fn next(&mut self, now: f64, value: f32, doubt: f32) {
        let Some((at, _)) = self.raw[0] else {
            self.raw = [Some((now, value)), None];
            self.is = value;
            return;
        };
        let passed = (now - at) as f32;
        if passed <= 0.0 {
            return;
        }

        self.raw = [Some((now, value)), self.raw[0]];
        let way = (value - self.is + PI).rem_euclid(TAU) - PI;
        self.speed += (way / passed - self.speed) * share(SPEED_HZ, passed);
        let eager = CALM_HZ + EAGER * self.speed.abs();
        self.is += way * share(eager + (DOUBT_HZ - eager) * doubt, passed);
    }
}

/// What a low-pass at `hz` takes of a new value after `passed` seconds.
fn share(hz: f32, passed: f32) -> f32 {
    let turns = TAU * hz * passed;
    turns / (turns + 1.0)
}

#[cfg(test)]
mod motion;
#[cfg(test)]
mod recorded;
#[cfg(test)]
mod tests {
    use super::*;
    use crate::turn::tests::{degrees, near, turned};

    const FRAME_S: f64 = 1.0 / 30.0;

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

    /// [`watch`] with a model that is not sure of the face.
    fn watch_unsure(
        follow: &mut Follow,
        from: f64,
        seconds: f64,
        mut turn: impl FnMut(f64) -> Option<Turn>,
    ) -> Vec<[f32; 3]> {
        let frames = (seconds / FRAME_S).round() as usize;
        (0..frames)
            .map(|frame| {
                let passed = frame as f64 * FRAME_S;
                degrees(follow.step_aged(from + passed, 0.0, turn(passed), 0.7))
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
        aside.extend(watch_unsure(&mut follow, 5.0, 3.0, jumpy));
        aside.extend(watch(&mut follow, 8.0, 0.1, |_| at(38.0)));
        aside.extend(watch(&mut follow, 8.1, 2.0, |_| None));
        aside.extend(watch_unsure(&mut follow, 10.1, 1.0, jumpy));
        // Seen and lost by turns.
        aside.extend(watch_unsure(&mut follow, 11.1, 2.0, |passed| {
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

    /// Looks `fps` times a second for `seconds`, but not at the frames `dropped`: the time
    /// since the start and the head heard then.
    fn watch_at(
        follow: &mut Follow,
        from: f64,
        fps: u32,
        seconds: f64,
        dropped: Option<usize>,
        mut turn: impl FnMut(f64) -> Option<Turn>,
    ) -> Vec<(f64, [f32; 3])> {
        let frames = (seconds * f64::from(fps)).round() as usize;
        (0..frames)
            .filter(|frame| dropped != Some(*frame))
            .map(|frame| {
                let passed = frame as f64 / f64::from(fps);
                (passed, degrees(follow.step(from + passed, turn(passed))))
            })
            .collect()
    }

    /// The yaw of a smooth turn by `by` degrees in `over` seconds.
    fn swung(passed: f64, by: f32, over: f64) -> f32 {
        let part = (passed / over).clamp(0.0, 1.0);
        by * (10.0 * part.powi(3) - 15.0 * part.powi(4) + 6.0 * part.powi(5)) as f32
    }

    /// Slow cameras and a lost picture: a smooth quick turn is no shaking.
    #[test]
    fn a_quick_turn_is_no_shake_at_any_rate() {
        let turns = [(60.0, 0.5), (80.0, 0.5), (45.0, 0.6)];
        let mut behind = Vec::new();
        for fps in [10u32, 15, 20, 30, 60] {
            for (by, over) in turns {
                let frames = (over * f64::from(fps)) as usize;
                for dropped in std::iter::once(None).chain((1..frames).map(Some)) {
                    let mut follow = settled();
                    let at =
                        |passed| Some(front().after(turned(swung(passed, by, over), 0.0, 0.0)));
                    let heads = watch_at(&mut follow, 2.0, fps, over + 0.4, dropped, at);
                    let lag = heads
                        .iter()
                        .map(|(passed, head)| swung(*passed, by, over) - head[0])
                        .fold(0.0f32, f32::max);
                    if lag > 3.0 {
                        behind.push(format!(
                            "{by}° in {over} s, {fps} fps, without {dropped:?}: {lag:.0}°"
                        ));
                    }
                }
            }
        }
        assert!(
            behind.is_empty(),
            "{} lag: {:#?}",
            behind.len(),
            &behind[..behind.len().min(8)]
        );
    }

    #[test]
    fn a_shake_is_seen_at_every_rate() {
        // Not at 10: a head can get so far between two pictures; there only the model's own
        // doubt holds it.
        for fps in [15u32, 20, 30, 60] {
            let mut follow = settled();
            let mut frame = 0;
            let at = |_| {
                frame += 1;
                let jump = if frame % 2 == 0 { 8.0 } else { -8.0 };
                Some(front().after(turned(25.0 + jump, 0.0, 0.0)))
            };
            let heads = watch_at(&mut follow, 2.0, fps, 4.0, None, at);
            let late = &heads[heads.len() / 2..];
            let step = late
                .windows(2)
                .map(|pair| (pair[0].1[0] - pair[1].1[0]).abs())
                .fold(0.0, f32::max);
            assert!(step <= 61.0 / fps as f32, "{fps} fps: {step}° in one frame");
            assert!(
                late.iter().all(|(_, head)| (head[0] - 25.0).abs() < 7.0),
                "{fps} fps"
            );
        }
    }

    /// The camera stalls, or fails and comes back: no step to the other side.
    #[test]
    fn after_a_stall_the_music_neither_leaps_nor_overshoots() {
        for stall in [0.6, 1.0, 3.0] {
            let mut follow = settled();
            let aside = front().after(turned(38.0, 0.0, 0.0));
            let mut heads = watch(&mut follow, 2.0, 3.0, |_| Some(aside));
            heads.extend(watch(&mut follow, 5.0 + stall, 2.0, |_| Some(front())));
            assert!(
                least(&heads) > -0.5,
                "{stall} s: over to {}°",
                least(&heads)
            );
            let step = largest_step(&heads);
            let most = largest_step(&heads[..89]);
            assert!(step <= most.max(6.05), "{stall} s: {step}° in one step");
            assert!(heads.last().unwrap()[0].abs() < 1.0);
        }
    }

    #[test]
    fn every_axis_comes_back_gently() {
        let mut follow = settled();
        let aside = front().after(turned(35.0, 0.0, 0.0));
        watch(&mut follow, 2.0, 3.0, |_| Some(aside));
        watch(&mut follow, 5.0, 2.0, |_| None);
        let lower = front().after(turned(35.0, -25.0, 0.0));
        let heads = watch(&mut follow, 7.0, 1.5, |_| Some(lower));
        let step = heads
            .windows(2)
            .map(|pair| (pair[0][1] - pair[1][1]).abs())
            .fold(0.0, f32::max);
        assert!(step <= 2.01, "pitch moves {step}° in one frame");
    }

    /// The pace allowed glides with the doubt: it does not hang and then race.
    #[test]
    fn a_shake_that_ends_in_a_turn_does_not_race_to_catch_up() {
        let mut follow = settled();
        let shake = |passed: f64| {
            let jump = if ((passed * 30.0).round() as u32).is_multiple_of(2) {
                3.0
            } else {
                -3.0
            };
            Some(front().after(turned(35.0 + jump, 0.0, 0.0)))
        };
        let mut heads = watch(&mut follow, 2.0, 3.0, shake);
        let before = heads.len();
        heads.extend(watch(&mut follow, 5.0, 2.0, |passed| {
            Some(front().after(turned(35.0 - swung(passed, 70.0, 0.7), 0.0, 0.0)))
        }));
        let step = largest_step(&heads[before..]);
        assert!(step <= 7.0, "{step}° in one frame");
    }

    /// The review's case: pictures 1/30 s apart, but the computing takes 13 ms for one and
    /// up to 45 ms for another. A smooth quick turn is no shake then either.
    #[test]
    fn a_quick_turn_is_no_shake_however_long_computing_takes() {
        let slow = [0.013, 0.013, 0.045, 0.013, 0.025, 0.013, 0.033];
        for start in 0..slow.len() {
            let mut follow = settled();
            let mut lag = 0.0f32;
            for frame in 0..27 {
                let taken = f64::from(frame) / 30.0;
                let computing = slow[(frame as usize + start) % slow.len()];
                let turn = front().after(turned(swung(taken, 60.0, 0.5), 0.0, 0.0));
                let head = follow.step_aged(2.0 + taken + computing, computing, Some(turn), 1.0);
                lag = lag.max(swung(taken, 60.0, 0.5) - head.yaw.to_degrees());
            }
            assert!(lag < 6.0, "start {start}: {lag}° behind");
        }
    }

    /// The older a look is when it is done, the further ahead it is taken.
    #[test]
    fn a_look_is_taken_ahead_by_its_age() {
        let heard = |age: f64| {
            let mut follow = settled();
            let mut head = 0.0;
            for frame in 0..30 {
                let taken = f64::from(frame) / 30.0;
                let turn = front().after(turned(30.0 * taken as f32, 0.0, 0.0));
                let now = 2.0 + taken + age;
                head = follow.step_aged(now, age, Some(turn), 1.0).yaw.to_degrees();
            }
            head
        };
        let further = heard(0.04) - heard(0.0);
        // 1.2° by the true speed; the lead as a whole stops at 3°.
        assert!((0.5..2.0).contains(&further), "{further}° further at 30°/s");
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
