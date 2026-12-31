//! From what a source sees to what is heard: the middle, a steady hand, a look ahead, and a
//! gentle way back to the front when the head is gone. No thread and no clock: time comes in.
//!
//! What is heard never jumps. A camera reads a head far aside unsurely, and a head lost there
//! is held long: one looks aside for longer than a hand stays before the face. One rule for
//! unsure values:
//!
//! ```text
//!  the two looks before ─▶ where this one should lie ─▶ how far off ─▶ doubt 0 … 1
//!                          (by their real times)                      │
//!                             more doubt: more sluggish, and a lower top speed
//! ```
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
/// Seconds looked ahead at full speed, against the camera's and the player's delay, on top of
/// the age of the look; an age counts no further than the second (0.1 s).
const AHEAD_S: f32 = 0.05;
const MOST_AGE_S: f64 = 0.1;
/// Radians per second from which on the look ahead counts in full; slower is mostly noise.
const FAST: f32 = 1.0;
/// Radians per second the music turns at most: 300°, gliding down to 60° in full doubt and
/// on the way back after a gap. One step counts for no more than 0.2 s (a lost picture of a
/// slow camera), on the way back for no more than 0.1 s.
const MOST: f32 = 5.24;
const GENTLE: f32 = 1.05;
const LONGEST_STEP_S: f32 = 0.2;
const BACK_STEP_S: f32 = 0.1;
/// A value may lie off its course by what a head can do, speeding up by 1800°/s², and by no
/// less than the camera's noise, 4°. Doubt begins there and is full 40 % further off.
const SPEEDING_UP: f32 = 31.4;
const NOISE: f32 = 0.07;
const DOUBT_SPAN: f32 = 0.4;
/// A wilder jump is remembered longer: up to this many full doubts, half of which are
/// forgotten after so many seconds.
const DOUBT_KEPT: f32 = 3.0;
const DOUBT_HALF_S: f32 = 0.5;
/// Hertz let through while in full doubt.
const DOUBT_HZ: f32 = 0.6;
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

    /// [`Follow::step_aged`] for a look that took no time.
    #[cfg(test)]
    pub(crate) fn step(&mut self, now: f64, turn: Option<Turn>) -> Head {
        self.step_aged(now, 0.0, turn)
    }

    /// The head at `now` (seconds), after a look at a picture taken `age` seconds before that
    /// found it turned so, or did not.
    pub(crate) fn step_aged(&mut self, now: f64, age: f64, turn: Option<Turn>) -> Head {
        let passed = self.at.map_or(0.0, |at| (now - at).max(0.0) as f32);
        self.at = Some(now);
        match turn {
            Some(turn) => self.look(now, age, turn),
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
        let doubt = self.angles.iter().map(Angle::doubt).fold(0.0, f32::max);
        let (gentle, longest) = match self.returning {
            true => (1.0, BACK_STEP_S),
            false => (doubt, LONGEST_STEP_S),
        };
        let most = passed.min(longest) * (MOST + (GENTLE - MOST) * gentle);
        let towards = |is: f32, to: f32| is + (to - is).clamp(-most, most);
        self.heard = Head {
            yaw: towards(self.heard.yaw, wanted.yaw),
            pitch: towards(self.heard.pitch, wanted.pitch),
            roll: towards(self.heard.roll, wanted.roll),
        };

        let off = [
            wanted.yaw - self.heard.yaw,
            wanted.pitch - self.heard.pitch,
            wanted.roll - self.heard.roll,
        ];
        // Not before doubt is possible again: it takes two looks before this one.
        let judged = self.angles.iter().all(|a| a.raw[1].is_some());
        if judged && self.trust >= 1.0 && off.iter().all(|off| off.abs() < ARRIVED) {
            self.returning = false;
        }
        self.heard
    }

    fn look(&mut self, now: f64, age: f64, turn: Turn) {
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
        // After a gap the filter begins anew, with no speed to overshoot by; what is heard
        // glides there. How unsure the measure was still counts.
        if fresh {
            self.returning = true;
            self.angles.iter_mut().for_each(Angle::restart);
        }

        let Some(middle) = self.middle else {
            return;
        };
        let head = middle.undone().after(turn).head();
        self.measured = Some(head);
        let [yaw, pitch, roll] = &mut self.angles;
        // The filter goes by when the pictures were taken: computing takes its own time.
        let age = age.clamp(0.0, MOST_AGE_S);
        let (taken, ahead) = (now - age, AHEAD_S + age as f32);
        self.last = Head {
            yaw: yaw.next(taken, ahead, head.yaw),
            pitch: pitch.next(taken, ahead, head.pitch),
            roll: roll.next(taken, ahead, head.roll),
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
    /// The last two looks as measured, the newer first.
    raw: [Option<(f64, f32)>; 2],
    /// How much the measure was lately off its course; see `doubt`.
    unsure: f32,
}

impl Angle {
    /// The angle `ahead` seconds after `now`, when it was measured as `value`.
    fn next(&mut self, now: f64, ahead: f32, value: f32) -> f32 {
        let Some((at, was)) = self.last else {
            self.last = Some((now, value));
            self.raw = [Some((now, value)), None];
            return value;
        };
        let passed = (now - at) as f32;
        if passed <= 0.0 {
            return was;
        }

        self.weigh(now, value, passed);
        let doubt = self.doubt();
        let way = (value - was + PI).rem_euclid(TAU) - PI;
        self.speed += (way / passed - self.speed) * share(SPEED_HZ, passed);
        let eager = CALM_HZ + EAGER * self.speed.abs();
        let is = was + way * share(eager + (DOUBT_HZ - eager) * doubt, passed);
        self.last = Some((now, is));

        let trust = (self.speed.abs() / FAST).min(1.0);
        is + self.speed * trust * ahead * (1.0 - doubt)
    }

    /// Doubts `value` as far as it lies off the course of the two looks before it, by their
    /// times: a slow camera or a lost picture is no shake.
    fn weigh(&mut self, now: f64, value: f32, passed: f32) {
        self.unsure *= 0.5f32.powf(passed / DOUBT_HALF_S);
        if let [Some((at, one)), Some((earlier, two))] = self.raw {
            let step = (now - at) as f32;
            let before = (at - earlier) as f32;
            // Two pictures handed on at once say little about a speed.
            let on = (step / before.max(step / 2.0)).min(2.0);
            let predicted = one + (one - two) * on;
            let allowed = NOISE.max(SPEEDING_UP * step * (step + before) / 2.0);
            let off = ((value - predicted).abs() / allowed - 1.0) / DOUBT_SPAN;
            self.unsure = self.unsure.max(off.min(DOUBT_KEPT));
        }
        self.raw = [Some((now, value)), self.raw[0]];
    }

    /// Forgets the looks before, not the doubt.
    fn restart(&mut self) {
        *self = Angle {
            unsure: self.unsure,
            ..Angle::default()
        };
    }

    /// 0 for a steady measure, 1 for one that cannot be trusted.
    fn doubt(&self) -> f32 {
        self.unsure.min(1.0)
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
        for fps in [10u32, 15, 20, 30, 60] {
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
                let head = follow.step_aged(2.0 + taken + computing, computing, Some(turn));
                lag = lag.max(swung(taken, 60.0, 0.5) - head.yaw.to_degrees());
            }
            assert!(lag < 3.0, "start {start}: {lag}° behind");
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
                let turn = front().after(turned(60.0 * taken as f32, 0.0, 0.0));
                let now = 2.0 + taken + age;
                head = follow.step_aged(now, age, Some(turn)).yaw.to_degrees();
            }
            head
        };
        let further = heard(0.04) - heard(0.0);
        // 2.4° by the true speed; the filter's own runs up to half above it at this rate.
        assert!((2.0..4.0).contains(&further), "{further}° further at 60°/s");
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
