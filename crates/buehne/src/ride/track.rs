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
//!
//! Whatever is chosen, the track within `EDGE` stays as it lies; new track begins beyond:
//!
//! ```text
//!   ──────│─────── train ───────│──────┊───│──────│──[platform]──
//!         └──── EDGE ───┴──── EDGE ────┘   laid now, HOP apart
//! ```

use glam::Vec4;

use super::world::{Dawn, Dawns, Kind, Weights};
use crate::light::smoothstep;

/// Metres over which one world becomes the next.
pub const SPAN: f32 = 70.0;
/// What a coast not at a place still counts for its morning there, and the metres over
/// which that fades.
const AFAR: f32 = 1e-3;
const FADING: f32 = 60.0;
/// From the middle of a border to the platform behind it.
const BEFORE: f64 = 105.0;
/// From a platform to the middle of any other border at least: the hall lies in one world.
const CLEAR: f64 = 60.0;
/// Nothing is seen farther along the track than this.
const SIGHT: f64 = 200.0;
/// A border whose middle lies this far off does not reach into sight.
const EDGE: f64 = SIGHT + SPAN as f64 / 2.0;
/// From one stop to the next while the train hurries to one farther off, and at least from
/// any border to the next: so no more are in sight than the shader's list holds.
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
    /// Shown where the world is a coast.
    pub dawn: Dawn,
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
    /// Where it begins: the middle of its border. The first one has always been there.
    from: f64,
    kind: Kind,
    /// How much of each world it shows: runs to `kind`.
    mix: Weights,
    dawn: Dawn,
    /// As `mix`, for the mornings: runs to `dawn`.
    skies: Dawns,
}

impl Stretch {
    fn new(stop: &Stop, from: f64) -> Self {
        Self {
            key: stop.key,
            from,
            kind: stop.kind,
            mix: stop.kind.only(),
            dawn: stop.dawn,
            skies: stop.dawn.only(),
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
    /// The platforms on the track, left to right.
    platforms: Vec<Platform>,
    current: Option<i32>,
    order: Vec<i32>,
}

/// From 0 to 1 without a jolt at either end.
fn eased(u: f32) -> f32 {
    u * u * u * (u * (6.0 * u - 15.0) + 10.0)
}

impl Default for Track {
    fn default() -> Self {
        Self {
            at: 0.0,
            speed: 0.0,
            going: Going::Along,
            stretches: Vec::new(),
            platforms: Vec::new(),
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
        let melting = |s: &Stretch| {
            let apart = s
                .mix
                .iter()
                .zip(s.kind.only())
                .map(|(a, b)| (a - b) * (a - b));
            apart.sum::<f32>().sqrt() > 0.004
        };
        let dawning = |s: &Stretch| {
            let apart = s
                .skies
                .iter()
                .zip(s.dawn.only())
                .map(|(a, b)| (a - b).abs());
            apart.sum::<f32>() > 0.004
        };
        self.speed.abs() > 0.01
            || matches!(self.going, Going::Hurrying { .. })
            || self.stretches.iter().any(|s| melting(s) || dawning(s))
    }

    fn stop_of(line: &Line, key: i32) -> Option<Stop> {
        line.stops.iter().find(|s| s.key == key).copied()
    }

    /// Worlds whose song was given another one melt into it.
    fn repaint(&mut self, line: &Line, seconds: f32) {
        let share = 1.0 - (-seconds / 0.5).exp();
        for stretch in &mut self.stretches {
            if let Some(stop) = Self::stop_of(line, stretch.key) {
                (stretch.kind, stretch.dawn) = (stop.kind, stop.dawn);
            }
            for (much, to) in stretch.mix.iter_mut().zip(stretch.kind.only()) {
                *much += (to - *much) * share;
            }
            for (much, to) in stretch.skies.iter_mut().zip(stretch.dawn.only()) {
                *much += (to - *much) * share;
            }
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
        let Some(stop) = Self::stop_of(line, key) else {
            // Told of the song before the queue: come back when the queue has it.
            self.current = old;
            return;
        };

        if motion == Motion::Reduced {
            self.stand(stop);
            return;
        }
        if self.stretches.is_empty() {
            self.arrive(stop);
            return;
        }
        if let Some(platform) = self.platform_of(key) {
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
        self.lay(line, stop, if steps == 0 { 1 } else { steps });
    }

    /// The picture without a ride: the song's world all around.
    fn stand(&mut self, stop: Stop) {
        let here = self.stretch_here().map(|s| (s.mix, s.skies));
        let mut stretch = Stretch::new(&stop, f64::NEG_INFINITY);
        (stretch.mix, stretch.skies) = here.unwrap_or((stretch.mix, stretch.skies));
        self.stretches = vec![stretch];
        self.platforms.clear();
    }

    /// The ride begins at the song's platform, its name on the sign, and leaves after a halt.
    fn arrive(&mut self, stop: Stop) {
        self.stand(stop);
        self.platforms.push(Platform {
            key: stop.key,
            at: self.at,
        });
        self.going = Going::Halting { left: HALT };
    }

    fn stretch_here(&self) -> Option<&Stretch> {
        let mut under = self.stretches.iter().rev();
        under.find(|s| s.from <= self.at).or(self.stretches.first())
    }

    /// Lays the track to a stop `steps` ahead (or behind, below 0) and sets off.
    fn lay(&mut self, line: &Line, target: Stop, steps: i64) {
        self.drop_ahead();
        self.drop_behind();
        let hops = (steps.unsigned_abs() as usize).min(HOPS);
        let to = if steps > 0 {
            self.lay_ahead(line, target, hops)
        } else {
            self.lay_behind(line, target, hops)
        };
        self.hurry_to(to);
    }

    /// Where the next border may lie ahead: out of sight and clear of what is there.
    fn free_ahead(&self) -> f64 {
        let border = self.stretches.last().map(|s| s.from + HOP);
        let platform = self.platforms.last().map(|p| p.at + CLEAR);
        [border, platform]
            .into_iter()
            .flatten()
            .fold(self.at + EDGE, f64::max)
    }

    /// The same for the border at the left end of what is there.
    fn free_behind(&self) -> f64 {
        let border = self.stretches.get(1).map(|s| s.from - HOP);
        let platform = self.platforms.first().map(|p| p.at - CLEAR);
        [border, platform]
            .into_iter()
            .flatten()
            .fold(self.at - EDGE, f64::min)
    }

    /// The stretches passed on the way and that of `target`. Returns where its platform is.
    fn lay_ahead(&mut self, line: &Line, target: Stop, hops: usize) -> f64 {
        let index = Self::index_of(line, target.key);
        let first = self.free_ahead();
        for hop in 1..hops {
            if let Some(passed) = Self::stop_at(line, index - (hops - hop) as i64) {
                let from = first + (hop - 1) as f64 * HOP;
                self.stretches.push(Stretch::new(passed, from));
            }
        }
        self.end_with(target, first + (hops - 1) as f64 * HOP + BEFORE)
    }

    /// The last stretch and its platform, which is `at`.
    fn end_with(&mut self, stop: Stop, at: f64) -> f64 {
        self.stretches.push(Stretch::new(&stop, at - BEFORE));
        self.platforms.push(Platform { key: stop.key, at });
        at
    }

    /// The same to the left, before all that is there.
    fn lay_behind(&mut self, line: &Line, target: Stop, hops: usize) -> f64 {
        let index = Self::index_of(line, target.key);
        let first = self.free_behind();
        let from = first - HOP - hops as f64 * HOP;
        let mut laid = Vec::new();
        if let Some(before) = Self::stop_at(line, index - 1) {
            laid.push(Stretch::new(before, f64::NEG_INFINITY));
        }
        laid.push(Stretch::new(&target, from));
        for hop in 1..hops {
            if let Some(passed) = Self::stop_at(line, index + hop as i64) {
                laid.push(Stretch::new(passed, from + HOP + hop as f64 * HOP));
            }
        }

        if let Some(leftmost) = self.stretches.first_mut() {
            leftmost.from = first;
        }
        self.stretches.splice(0..0, laid);
        let at = from + BEFORE;
        let key = target.key;
        self.platforms.insert(0, Platform { key, at });
        at
    }

    fn index_of(line: &Line, key: i32) -> i64 {
        line.stops.iter().position(|s| s.key == key).unwrap_or(0) as i64
    }

    fn stop_at(line: &Line, index: i64) -> Option<&Stop> {
        usize::try_from(index).ok().and_then(|i| line.stops.get(i))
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
        let least = self.free_ahead() + BEFORE - self.at;
        if !line.running || left < BRAKES || far > least + 30.0 {
            return;
        }
        self.end_with(next, self.at + far.max(least));
        self.going = Going::Arriving;
    }

    /// The platform of `key` that is there already: the awaited one, else the nearest.
    fn platform_of(&self, key: i32) -> Option<Platform> {
        let far = |p: &Platform| (p.at - self.at).abs();
        let all = self.platforms.iter().copied().filter(|p| p.key == key);
        let near = all.min_by(|a, b| far(a).total_cmp(&far(b)));
        self.awaited().filter(|p| p.key == key).or(near)
    }

    /// The platform the train is to reach as the song ends.
    fn awaited(&self) -> Option<Platform> {
        let last = self.platforms.last().copied();
        last.filter(|_| self.going == Going::Arriving)
    }

    /// The platform ahead is laid: does it still hold?
    fn await_platform(&mut self, line: &Line, next: Option<Stop>) {
        let Some(platform) = self.awaited() else {
            return;
        };
        let (Some(next), Some(left)) = (next, line.left) else {
            self.give_up(platform);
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
            self.give_up(platform);
        }
    }

    /// Drops what lies ahead beyond sight.
    fn drop_ahead(&mut self) {
        let edge = self.at + EDGE;
        let seen = self.stretches.iter().skip(1).filter(|s| s.from < edge);
        let count = 1 + seen.count();
        self.stretches.truncate(count);
        self.platforms.retain(|p| p.at < edge);
    }

    /// Drops what lies behind beyond sight.
    fn drop_behind(&mut self) {
        let edge = self.at - EDGE;
        let past = self.stretches.iter().skip(1).filter(|s| s.from < edge);
        let count = past.count();
        self.stretches.drain(..count);
        if let Some(first) = self.stretches.first_mut() {
            first.from = f64::NEG_INFINITY;
        }
        self.platforms.retain(|p| p.at > edge);
    }

    fn rename(&mut self, next: Stop) {
        if let Some(last) = self.stretches.last_mut() {
            (last.key, last.kind, last.dawn) = (next.key, next.kind, next.dawn);
        }
        if let Some(platform) = self.platforms.last_mut() {
            platform.key = next.key;
        }
    }

    /// The `platform` ahead is not due (the person went back in the song, or nothing
    /// follows). In sight it stays where it is until the train has gone back before it.
    fn give_up(&mut self, platform: Platform) {
        self.going = Going::Along;
        let unseen = platform.at - BEFORE - EDGE - 1.0;
        if self.at > unseen {
            self.hurry_to(unseen);
        }
    }

    fn roll(&mut self, line: &Line, swell: f32, seconds: f32) {
        let mut wanted = Self::speed_wanted(line, swell);
        let mut pull = 1.6;
        let mut fastest = f32::INFINITY;
        if let (Some(platform), Some(left)) = (self.awaited(), line.left) {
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
            // However long the step: not past the platform.
            fastest = far / seconds.max(1e-3);
        }
        self.speed += (wanted - self.speed) * (seconds * pull).min(1.0);
        self.speed = self.speed.min(fastest);
        if !line.running && self.speed.abs() < 0.05 {
            self.speed = 0.0;
        }
        self.at += f64::from(self.speed * seconds);
    }

    /// What is out of sight is gone for good, but for the side the train is going to.
    fn forget(&mut self) {
        let goal = match self.going {
            Going::Hurrying { to, .. } => to,
            Going::Arriving => f64::INFINITY,
            Going::Along | Going::Halting { .. } => self.at,
        };
        if goal <= self.at {
            self.drop_ahead();
        }
        if goal >= self.at {
            self.drop_behind();
        }
    }

    /// The two platforms nearest to the train, nearest first: farther ones are out of sight.
    pub fn platforms(&self) -> [Option<Platform>; 2] {
        let far = |p: &Platform| (p.at - self.at).abs();
        let mut near = self.platforms.clone();
        near.sort_by(|a, b| far(a).total_cmp(&far(b)));
        [0, 1].map(|i| near.get(i).copied())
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
    pub fn mixes(&self) -> [Weights; STRETCHES] {
        let mut out = [Weights::default(); STRETCHES];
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
            .filter(|s| s.from < self.at - EDGE)
            .count();
        let end = self.stretches.len().min(first + STRETCHES);
        &self.stretches[first.min(end)..end]
    }

    /// The mornings of the coasts `x` metres ahead of the train: over a border between two
    /// of them one becomes the other. Away from all coasts the nearest one's, so that its
    /// sky does not switch while it is seen from afar.
    pub fn dawns(&self, x: f32) -> Dawns {
        let borders = self.borders().to_array();
        let half = SPAN / 2.0;
        let passed = |i: usize| smoothstep(borders[i] - half, borders[i] + half, x);
        let mut sum = Dawns::default();
        for (i, stretch) in self.window().iter().enumerate() {
            let begun = if i == 0 { 1.0 } else { passed(i - 1) };
            let over = if i + 1 == STRETCHES { 0.0 } else { passed(i) };
            let from = if i == 0 { f32::MIN } else { borders[i - 1] };
            let to = borders.get(i).copied().unwrap_or(f32::MAX);
            let off = (from - x).max(x - to).max(0.0);
            let afar = AFAR * (-off / FADING).exp();
            let coast = stretch.mix[Kind::Coast as usize] * (begun - over + afar);
            for (sum, much) in sum.iter_mut().zip(stretch.skies) {
                *sum += much * coast;
            }
        }
        let all: f32 = sum.iter().sum();
        if all <= f32::MIN_POSITIVE {
            return Dawn::Gold.only();
        }
        sum.map(|much| much / all)
    }

    /// How much each world is there `x` metres ahead of the train. Same as in the shader.
    pub fn weights(&self, x: f32) -> Weights {
        let borders = self.borders().to_array();
        let half = SPAN / 2.0;
        let passed = |i: usize| smoothstep(borders[i] - half, borders[i] + half, x);
        let mut sum = Weights::default();
        for (i, mix) in self.mixes().iter().enumerate() {
            let begun = if i == 0 { 1.0 } else { passed(i - 1) };
            let over = if i + 1 == STRETCHES { 0.0 } else { passed(i) };
            for (sum, much) in sum.iter_mut().zip(mix) {
                *sum += much * (begun - over);
            }
        }
        sum
    }
}

#[cfg(test)]
#[path = "track_test.rs"]
mod tests;
