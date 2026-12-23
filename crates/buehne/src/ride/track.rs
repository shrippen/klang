//! Where the train is and what lies along the track. The train stands still in the scene and
//! the track is pulled through under it; here `at` is how far, in metres.
//!
//! ```text
//!   stretch of song 1      │   stretch of song 2
//!  ──[platform 1]───train──│── BEFORE ──[platform 2]──────
//!                        border: the worlds melt over SPAN metres
//! ```
//!
//! The next platform is only put on the track once it would still be out of sight: until
//! then the queue may change as it likes. A change after that melts one world into another
//! where it lies.

use glam::Vec4;

use super::world::Kind;

/// Metres over which one world becomes the next.
pub const SPAN: f32 = 70.0;
/// From the middle of a border to the platform behind it.
const BEFORE: f64 = 105.0;
/// Nothing is seen farther along the track than this.
const SIGHT: f64 = 200.0;
/// From one stop to the next while the train hurries to one farther off.
const HOP: f64 = 210.0;
/// Stops it passes at most on such a ride: 40 songs away is not 40 worlds long.
const HOPS: usize = 4;
/// Metres a second at a middling tempo.
const CRUISE: f32 = 13.0;
const MIDDLING_BPM: f32 = 110.0;
/// Seconds it takes to come to a halt from full speed.
const BRAKES: f32 = 7.0;
/// Seconds it stands at a platform.
const HALT: f32 = 1.6;
/// Worlds along the track known at once, as in the shader.
pub const STRETCHES: usize = 5;
/// Metres before a platform from which the train is as good as there.
const NEAR_STOP: f64 = 60.0;
/// No border there.
const NEVER: f64 = 1e6;

/// One song of the queue, as the ride sees it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stop {
    pub key: i32,
    pub kind: Kind,
}

/// What the ride is told.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Line {
    pub stops: Vec<Stop>,
    /// Key of the song heard now.
    pub current: Option<i32>,
    /// Seconds until the next song begins, where that is known.
    pub left: Option<f32>,
    pub running: bool,
    /// The song plays again when it is over.
    pub again: bool,
    pub bpm: Option<f32>,
}

/// Whether anything may move.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Motion {
    Full,
    /// The picture stands; another song melts into it.
    Reduced,
}

#[derive(Clone, Copy, Debug)]
struct Stretch {
    key: i32,
    /// Where it begins: the middle of its border.
    from: f64,
    kind: Kind,
    /// How much of each world it shows: runs to `kind`.
    mix: Vec4,
}

impl Stretch {
    fn new(stop: &Stop, from: f64) -> Self {
        Self {
            key: stop.key,
            from,
            kind: stop.kind,
            mix: stop.kind.only(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Platform {
    pub key: i32,
    pub at: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Going {
    /// On the way through a song.
    Along,
    /// The next platform lies ahead and is reached as the song ends.
    Arriving,
    /// Hurries to a platform.
    Hurrying {
        from: f64,
        to: f64,
        speed: f32,
        done: f32,
        takes: f32,
    },
    Halting {
        left: f32,
    },
}

pub struct Track {
    pub at: f64,
    /// Metres a second, below 0 backwards.
    pub speed: f32,
    going: Going,
    /// Along the track, left to right.
    stretches: Vec<Stretch>,
    /// The platforms last put down, newest first.
    pub platforms: [Option<Platform>; 2],
    current: Option<i32>,
    order: Vec<i32>,
}

/// From 0 to 1 without a jolt at either end.
fn eased(u: f32) -> f32 {
    u * u * u * (u * (6.0 * u - 15.0) + 10.0)
}

fn smooth(from: f32, to: f32, x: f32) -> f32 {
    let t = ((x - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

impl Default for Track {
    fn default() -> Self {
        Self {
            at: 0.0,
            speed: 0.0,
            going: Going::Along,
            stretches: Vec::new(),
            platforms: [None; 2],
            current: None,
            order: Vec::new(),
        }
    }
}

impl Track {
    /// Goes on by `seconds`; `swell` (0..1) is how full the music is.
    pub fn go(&mut self, line: &Line, swell: f32, motion: Motion, seconds: f32) {
        self.repaint(line, seconds);
        if line.current != self.current {
            self.begin(line, motion);
        }
        if motion == Motion::Reduced {
            (self.speed, self.going) = (0.0, Going::Along);
            return;
        }

        self.look_ahead(line);
        let before = self.at;
        match self.going {
            Going::Hurrying { .. } => self.hurry(seconds),
            Going::Halting { left } => {
                self.speed = 0.0;
                if line.running {
                    self.going = if left > seconds {
                        Going::Halting {
                            left: left - seconds,
                        }
                    } else {
                        Going::Along
                    };
                }
            }
            Going::Along | Going::Arriving => self.roll(line, swell, seconds),
        }
        if seconds > 0.0 && matches!(self.going, Going::Hurrying { .. }) {
            self.speed = ((self.at - before) / f64::from(seconds)) as f32;
        }
        self.forget();
    }

    /// True while a picture taken now would differ from the last although no music runs.
    pub fn restless(&self) -> bool {
        let melting = |s: &Stretch| s.mix.distance(s.kind.only()) > 0.004;
        self.speed.abs() > 0.01
            || matches!(self.going, Going::Hurrying { .. })
            || self.stretches.iter().any(melting)
    }

    fn kind_of(line: &Line, key: i32) -> Option<Kind> {
        line.stops.iter().find(|s| s.key == key).map(|s| s.kind)
    }

    /// Worlds whose song was given another one melt into it.
    fn repaint(&mut self, line: &Line, seconds: f32) {
        let share = 1.0 - (-seconds / 0.5).exp();
        for stretch in &mut self.stretches {
            if let Some(kind) = Self::kind_of(line, stretch.key) {
                stretch.kind = kind;
            }
            stretch.mix += (stretch.kind.only() - stretch.mix) * share;
        }
    }

    fn speed_wanted(line: &Line, swell: f32) -> f32 {
        if !line.running {
            return 0.0;
        }
        let tempo = line.bpm.filter(|b| *b > 0.0).unwrap_or(MIDDLING_BPM * 0.8);
        CRUISE * (tempo / MIDDLING_BPM).clamp(0.65, 1.45) * (0.85 + 0.3 * swell)
    }

    /// The stop after the one heard now.
    fn next(line: &Line) -> Option<Stop> {
        let at = line
            .stops
            .iter()
            .position(|s| Some(s.key) == line.current)?;
        line.stops
            .get(if line.again { at } else { at + 1 })
            .copied()
    }

    /// Another song is heard: the train goes to its platform.
    fn begin(&mut self, line: &Line, motion: Motion) {
        let old = std::mem::replace(&mut self.current, line.current);
        let order: Vec<i32> = line.stops.iter().map(|s| s.key).collect();
        let places = std::mem::replace(&mut self.order, order);
        let Some(key) = line.current else { return };
        let Some(kind) = Self::kind_of(line, key) else {
            // Told of the song before the queue: come back when the queue has it.
            self.current = old;
            return;
        };

        if motion == Motion::Reduced {
            self.stand(key, kind);
            return;
        }
        if self.stretches.is_empty() {
            self.arrive(key, kind);
            return;
        }
        let waiting = self.platforms[0].filter(|p| self.going == Going::Arriving && p.key == key);
        if let Some(platform) = waiting {
            self.hurry_to(platform.at);
            return;
        }

        // How far along the queue it lies, in the order that held when the ride begins.
        let place = |list: &[i32], key: Option<i32>| list.iter().position(|k| Some(*k) == key);
        let to = place(&self.order, Some(key)).unwrap_or(0) as i64;
        let from = place(&self.order, old).map(|i| i as i64);
        let was = |k| place(&places, k).map(|i| i as i64);
        let steps = match (from, was(Some(key)), was(old)) {
            (Some(from), ..) => to - from,
            (None, Some(to), Some(from)) => to - from,
            _ => 1,
        };
        self.lay(line, key, kind, if steps == 0 { 1 } else { steps });
    }

    /// The picture without a ride: the song's world all around.
    fn stand(&mut self, key: i32, kind: Kind) {
        let mix = self.stretch_here().map_or(kind.only(), |s| s.mix);
        self.stretches = vec![Stretch {
            key,
            from: self.at - NEVER,
            kind,
            mix,
        }];
        self.platforms = [None; 2];
    }

    /// The ride begins at the song's platform, its name on the sign, and leaves after a halt.
    fn arrive(&mut self, key: i32, kind: Kind) {
        self.stand(key, kind);
        self.put_down(key, self.at);
        self.going = Going::Halting { left: HALT };
    }

    fn stretch_here(&self) -> Option<&Stretch> {
        let mut under = self.stretches.iter().rev();
        under.find(|s| s.from <= self.at).or(self.stretches.first())
    }

    /// Lays the track to a stop `steps` ahead (or behind, below 0) and sets off.
    fn lay(&mut self, line: &Line, key: i32, kind: Kind, steps: i64) {
        let hops = (steps.unsigned_abs() as usize).min(HOPS);
        let target = Stop { key, kind };
        let (laid, platform) = if steps > 0 {
            self.lay_ahead(line, target, hops)
        } else {
            self.lay_behind(line, target, hops)
        };
        self.stretches = laid;
        self.put_down(key, platform);
        self.hurry_to(platform);
    }

    /// The stretches to `target` left to right, and where its platform is.
    fn lay_ahead(&self, line: &Line, target: Stop, hops: usize) -> (Vec<Stretch>, f64) {
        let index = Self::index_of(line, target.key);
        let first = self.at + SIGHT + f64::from(SPAN) / 2.0;
        let mut laid: Vec<Stretch> = self.stretch_here().copied().into_iter().collect();
        for hop in 1..hops {
            if let Some(passed) = Self::stop_at(line, index - (hops - hop) as i64) {
                laid.push(Stretch::new(passed, first + (hop - 1) as f64 * HOP));
            }
        }
        let from = first + (hops - 1) as f64 * HOP;
        laid.push(Stretch::new(&target, from));
        (laid, from + BEFORE)
    }

    /// Right to left: the stretch under the train keeps its place, the others go before.
    fn lay_behind(&self, line: &Line, target: Stop, hops: usize) -> (Vec<Stretch>, f64) {
        let index = Self::index_of(line, target.key);
        let first = self.at - SIGHT - f64::from(SPAN) / 2.0;
        let from = first - HOP - hops as f64 * HOP;
        let mut laid = Vec::new();
        if let Some(before) = Self::stop_at(line, index - 1) {
            laid.push(Stretch::new(before, from - NEVER));
        }
        laid.push(Stretch::new(&target, from));
        for hop in 1..hops {
            if let Some(passed) = Self::stop_at(line, index + hop as i64) {
                laid.push(Stretch::new(passed, from + HOP + hop as f64 * HOP));
            }
        }
        let here = self.stretch_here().copied();
        laid.extend(here.map(|s| Stretch { from: first, ..s }));
        (laid, from + BEFORE)
    }

    fn index_of(line: &Line, key: i32) -> i64 {
        line.stops.iter().position(|s| s.key == key).unwrap_or(0) as i64
    }

    fn stop_at(line: &Line, index: i64) -> Option<&Stop> {
        usize::try_from(index).ok().and_then(|i| line.stops.get(i))
    }

    fn put_down(&mut self, key: i32, at: f64) {
        self.platforms = [Some(Platform { key, at }), self.platforms[0]];
    }

    fn hurry_to(&mut self, to: f64) {
        let far = (to - self.at).abs() as f32;
        // Near the platform already: roll out; from far: 3 to 7 seconds.
        let takes = if f64::from(far) < NEAR_STOP {
            0.8 + far / 25.0
        } else {
            3.2 + (far / 300.0).min(3.4)
        };
        self.going = Going::Hurrying {
            from: self.at,
            to,
            speed: self.speed,
            done: 0.0,
            takes,
        };
    }

    fn hurry(&mut self, seconds: f32) {
        let Going::Hurrying {
            from,
            to,
            speed,
            done,
            takes,
        } = self.going
        else {
            return;
        };
        let done = done + seconds;
        if done >= takes {
            self.at = to;
            self.speed = 0.0;
            self.going = Going::Halting { left: HALT };
            return;
        }
        let u = done / takes;
        // The speed it had fades out while the ride fades in.
        let carried = speed * takes * u * (1.0 - u).powi(3);
        self.at = from + (to - from) * f64::from(eased(u)) + f64::from(carried);
        self.going = Going::Hurrying {
            from,
            to,
            speed,
            done,
            takes,
        };
    }

    /// Puts the next platform on the track in time, takes it back when it is not next any more.
    fn look_ahead(&mut self, line: &Line) {
        let (next, left) = (Self::next(line), line.left);
        if self.going == Going::Arriving {
            self.await_platform(line, next);
            return;
        }

        let (Going::Along, Some(next), Some(left)) = (self.going, next, left) else {
            return;
        };
        let speed = self.speed.max(CRUISE * 0.65);
        let far = f64::from(speed * (left - BRAKES / 2.0));
        let least = SIGHT + f64::from(SPAN) / 2.0 + BEFORE;
        if !line.running || left < BRAKES || far > least + 30.0 {
            return;
        }
        let at = self.at + far.max(least);
        self.keep_here();
        self.stretches.push(Stretch {
            key: next.key,
            from: at - BEFORE,
            kind: next.kind,
            mix: next.kind.only(),
        });
        self.put_down(next.key, at);
        self.going = Going::Arriving;
    }

    /// The platform ahead is laid: does it still hold?
    fn await_platform(&mut self, line: &Line, next: Option<Stop>) {
        let Some(platform) = self.platforms[0] else {
            return;
        };
        let (Some(next), Some(left)) = (next, line.left) else {
            self.give_up();
            return;
        };
        if platform.key != next.key || line.again {
            self.rename(next);
        }

        // Far more time than the way needs: it went back in the song, or, close to the
        // platform, the same song has begun again.
        let far = platform.at - self.at;
        let early = left > far as f32 / CRUISE + 20.0;
        let again = early && line.again && far < NEAR_STOP;
        if again || (left > 10.0 && far < 1.0) {
            self.hurry_to(platform.at);
        } else if early {
            self.give_up();
        }
    }

    /// Drops what lies ahead beyond sight.
    fn keep_here(&mut self) {
        let ahead = self.at + SIGHT;
        let here = self.stretch_here().map(|s| s.key);
        self.stretches
            .retain(|s| s.from < ahead || Some(s.key) == here);
    }

    fn rename(&mut self, next: Stop) {
        if let Some(last) = self.stretches.last_mut() {
            (last.key, last.kind) = (next.key, next.kind);
        }
        if let Some(platform) = &mut self.platforms[0] {
            platform.key = next.key;
        }
    }

    /// The platform ahead is not due (the person went back in the song, or nothing follows).
    /// In sight it stays where it is and the train goes back before it.
    fn give_up(&mut self) {
        let Some(platform) = self.platforms[0] else {
            return;
        };
        self.going = Going::Along;
        let border = platform.at - BEFORE - f64::from(SPAN) / 2.0;
        if border > self.at + SIGHT {
            self.stretches.pop();
            self.platforms = [self.platforms[1], None];
            return;
        }
        self.hurry_to(border - SIGHT - 1.0);
    }

    fn roll(&mut self, line: &Line, swell: f32, seconds: f32) {
        let mut wanted = Self::speed_wanted(line, swell);
        let mut pull = 1.6;
        if let (Going::Arriving, Some(platform), Some(left)) =
            (self.going, self.platforms[0], line.left)
        {
            let far = (platform.at - self.at).max(0.0) as f32;
            let due = if left > BRAKES {
                far / (left - BRAKES / 2.0)
            } else {
                2.0 * far / left.max(0.3)
            };
            wanted = if line.running {
                due.min(CRUISE * 3.0)
            } else {
                0.0
            };
            pull = 5.0;
            self.speed = self.speed.min(far / seconds.max(1e-3));
        }
        self.speed += (wanted - self.speed) * (seconds * pull).min(1.0);
        if !line.running && self.speed.abs() < 0.05 {
            self.speed = 0.0;
        }
        self.at += f64::from(self.speed * seconds);
    }

    /// What lies far behind is gone for good.
    fn forget(&mut self) {
        let behind = self.at - SIGHT - f64::from(SPAN);
        while self.stretches.len() > 1 && self.stretches[1].from < behind {
            self.stretches.remove(0);
        }
        // Once standing at a platform reached backwards, what lay ahead goes out of sight.
        if self.going == Going::Along {
            self.keep_here();
        }
    }

    /// Where the borders are, as seen from the train (four, left to right).
    pub fn borders(&self) -> Vec4 {
        let mut out = [NEVER as f32; STRETCHES - 1];
        for (to, stretch) in out.iter_mut().zip(self.window().iter().skip(1)) {
            *to = (stretch.from - self.at).clamp(-NEVER, NEVER) as f32;
        }
        Vec4::from(out)
    }

    /// The worlds between those borders.
    pub fn mixes(&self) -> [Vec4; STRETCHES] {
        let mut out = [Vec4::ZERO; STRETCHES];
        for (to, stretch) in out.iter_mut().zip(self.window()) {
            *to = stretch.mix;
        }
        out
    }

    /// The stretches around the train that fit into the shader's list.
    fn window(&self) -> &[Stretch] {
        let first = self
            .stretches
            .iter()
            .skip(1)
            .filter(|s| s.from < self.at - SIGHT - f64::from(SPAN))
            .count();
        let end = self.stretches.len().min(first + STRETCHES);
        &self.stretches[first.min(end)..end]
    }

    /// How much each world is there `x` metres ahead of the train. Same as in the shader.
    pub fn weights(&self, x: f32) -> Vec4 {
        let borders = self.borders().to_array();
        let half = SPAN / 2.0;
        let passed = |i: usize| smooth(borders[i] - half, borders[i] + half, x);
        let mut sum = Vec4::ZERO;
        for (i, mix) in self.mixes().iter().enumerate() {
            let begun = if i == 0 { 1.0 } else { passed(i - 1) };
            let over = if i + 1 == STRETCHES { 0.0 } else { passed(i) };
            sum += *mix * (begun - over);
        }
        sum
    }
}

#[cfg(test)]
#[path = "track_test.rs"]
mod tests;
