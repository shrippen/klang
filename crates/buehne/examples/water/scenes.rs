//! The four pictures of water: what stands about it, its light, and how it all moves to the
//! music.

use std::borrow::Cow;
use std::f32::consts::{PI, TAU};

use klang_buehne::air::{Air, Haze};
use klang_buehne::glam::{Affine3A, Quat, Vec2, Vec3, Vec4, vec2, vec3};
use klang_buehne::light::{Lamp, Sun, kelvin};
use klang_buehne::mesh::{self, Mesh, hash};
use klang_buehne::props::{Layer, Props, Thing};
use klang_buehne::scene::{OWN, Scene, Setting, Water};
use klang_buehne::sound::Sound;
use klang_buehne::view::{Lens, View};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Coast,
    Deep,
    Bridge,
    Mirror,
}

/// Seconds a drop falls before its ring begins.
const FALL: f32 = 0.45;
/// Seconds bass and highs take to move water and light.
const GLIDE: f32 = 0.5;
/// Rings on the water at once.
const RINGS: usize = 4;
/// What the shaders know the moving things by (`Thing::kind`).
const DROP: f32 = 1.0;
const FISH: f32 = 1.0;
const WEED: f32 = 2.0;

impl Kind {
    pub const ALL: [Self; 4] = [Self::Coast, Self::Deep, Self::Bridge, Self::Mirror];

    #[allow(dead_code)]
    pub fn name(self) -> &'static str {
        match self {
            Self::Coast => "kueste",
            Self::Deep => "tiefe",
            Self::Bridge => "bruecke",
            Self::Mirror => "spiegel",
        }
    }

    /// Seconds before the first picture taken, and between the four.
    #[allow(dead_code)]
    pub fn times(self) -> (f32, f32) {
        match self {
            Self::Coast => (3.0, 1.15),
            Self::Deep => (3.0, 1.4),
            Self::Bridge => (3.0, 1.3),
            Self::Mirror => (3.2, 0.62),
        }
    }

    pub fn view(self, aspect: f32) -> View {
        let (at, tip, height) = match self {
            Self::Coast => (vec3(0.4, 1.9, 0.0), -0.15, 0.82),
            Self::Deep => (vec3(0.0, -2.6, 0.0), 0.06, 0.95),
            Self::Bridge => (vec3(0.5, 2.3, 3.0), -0.09, 0.78),
            Self::Mirror => (vec3(0.0, 1.35, 1.2), -0.21, 0.8),
        };
        View {
            at,
            turned: Quat::from_rotation_x(tip),
            lens: Lens::even(height, aspect),
        }
    }

    fn waters(self) -> Vec<Water> {
        let sheet = |at, half| Water { at, half };
        match self {
            Self::Coast => vec![sheet(vec3(70.0, 0.0, -200.0), vec2(200.0, 260.0))],
            Self::Deep => vec![sheet(vec3(0.0, 0.0, -20.0), vec2(80.0, 80.0))],
            Self::Bridge => vec![sheet(vec3(0.0, 0.0, -20.0), vec2(60.0, 40.0))],
            Self::Mirror => vec![sheet(vec3(0.0, 0.0, -4.0), vec2(5.5, 4.5))],
        }
    }

    fn shader(self) -> &'static str {
        match self {
            Self::Coast => include_str!("coast.wgsl"),
            Self::Deep => include_str!("deep.wgsl"),
            Self::Bridge => include_str!("bridge.wgsl"),
            Self::Mirror => include_str!("mirror.wgsl"),
        }
    }
}

/// A ring and, before it, the drop that makes it.
#[derive(Clone, Copy)]
struct Ring {
    at: Vec2,
    /// Seconds since it began; below 0 while the drop falls.
    age: f32,
    height: f32,
}

pub struct Small {
    kind: Kind,
    props: Props,
    waters: Vec<Water>,
    /// Seconds of music gone by: it stands in a pause.
    clock: f32,
    rings: [Ring; RINGS],
    /// Beats counted when the last ring was made.
    beats: f32,
    /// Bass and highs, swelling and ebbing: whole stretches of water and light may move by
    /// them without flashing.
    bass: f32,
    high: f32,
}

fn turned(size: Vec3, at: Vec3, turn: Quat, colour: Vec3) -> Thing {
    let by = Affine3A::from_scale_rotation_translation(size, turn, at);
    Thing::new(by, colour)
}

fn thing(size: Vec3, at: Vec3, colour: Vec3) -> Thing {
    turned(size, at, Quat::IDENTITY, colour)
}

/// A number -0.5..0.5 of `n`.
fn around(n: f32) -> f32 {
    hash(n) - 0.5
}

fn boulders(props: &mut Props, seed: f32, stones: Vec<Thing>) {
    props.add(0, Layer::Solid, mesh::boulder(seed, 10), stones);
}

/// Where the sand of the coast lies at `x`.
fn beach(x: f32) -> f32 {
    -0.11 * (x + 1.4)
}

fn coast(props: &mut Props) {
    let sand = vec3(0.42, 0.27, 0.13);
    let tilt = Quat::from_rotation_z(-(0.11f32).atan());
    let middle = vec3(4.0, beach(4.0) - 0.5, -30.0);
    let slab = turned(vec3(40.0, 1.0, 90.0), middle, tilt, sand).rough(0.9);
    props.add(0, Layer::Solid, mesh::block(0.01), vec![slab]);

    let rock = vec3(0.05, 0.035, 0.03);
    let near = [
        (vec3(1.5, 0.0, -7.5), vec3(1.3, 0.9, 1.1)),
        (vec3(2.4, -0.2, -8.3), vec3(0.8, 0.7, 0.9)),
        (vec3(-3.6, 0.3, -9.0), vec3(2.0, 1.2, 1.6)),
        (vec3(0.2, -0.05, -4.4), vec3(0.45, 0.28, 0.4)),
    ];
    let stones = near.map(|(at, size)| thing(size, at, rock).rough(0.55));
    boulders(props, 3.0, stones.to_vec());
    let pebbles = (0..60).map(|i| {
        let n = i as f32;
        let x = -1.6 - hash(n) * 3.4;
        let at = vec3(x, beach(x), -2.5 - hash(n + 0.3) * 12.0);
        thing(Vec3::splat(0.05 + 0.12 * hash(n + 0.6)), at, rock * 2.0).rough(0.6)
    });
    boulders(props, 9.0, pebbles.collect());

    let far = [
        (vec3(9.0, 0.6, -38.0), vec3(3.0, 6.5, 3.0)),
        (vec3(12.5, 0.2, -36.0), vec3(2.0, 2.4, 2.0)),
        (vec3(-19.0, 0.5, -46.0), vec3(18.0, 7.0, 12.0)),
        (vec3(-12.0, 0.0, -38.0), vec3(9.0, 3.4, 8.0)),
    ];
    let stacks = far.map(|(at, size)| thing(size, at, rock * 0.6).rough(0.95));
    boulders(props, 5.0, stacks.to_vec());

    let white = vec3(0.55, 0.5, 0.45);
    let tower = vec![thing(vec3(1.1, 5.0, 1.1), vec3(-13.0, 4.0, -40.0), white)];
    props.add(0, Layer::Solid, mesh::tube(0.35, 16), tower);
    let lantern = thing(Vec3::splat(0.6), LIGHTHOUSE, vec3(1.0, 0.75, 0.35)).glow(7.0);
    props.add(0, Layer::Bare, mesh::ball(10), vec![lantern]);
}

const LIGHTHOUSE: Vec3 = vec3(-13.0, 6.8, -40.0);

/// A fish: its body and the fin it drives with, a metre long, looking along x.
fn fish_mesh() -> Mesh {
    let mut fish = Mesh::default();
    let body = Affine3A::from_scale(vec3(0.8, 0.34, 0.16));
    fish.join(&mesh::ball(10), body, Vec3::ONE);
    let tail = Affine3A::from_scale_rotation_translation(
        vec3(0.34, 0.3, 0.035),
        Quat::from_rotation_z(-PI * 0.5),
        vec3(-0.5, 0.0, 0.0),
    );
    fish.join(&mesh::tube(0.0, 8), tail, Vec3::splat(0.7));
    let fin = Affine3A::from_scale_rotation_translation(
        vec3(0.24, 0.16, 0.03),
        Quat::from_rotation_z(0.6),
        vec3(-0.02, 0.19, 0.0),
    );
    fish.join(&mesh::tube(0.0, 6), fin, Vec3::splat(0.6));
    fish
}

fn deep(props: &mut Props) {
    let sand = thing(
        vec3(80.0, 0.4, 80.0),
        vec3(0.0, -5.4, -20.0),
        vec3(0.5, 0.42, 0.28),
    );
    props.add(0, Layer::Solid, mesh::block(0.01), vec![sand.rough(0.95)]);

    let rock = vec3(0.14, 0.12, 0.11);
    let rocks = (0..28).map(|i| {
        let n = i as f32 + 20.0;
        let side = if i % 2 == 0 { -1.0 } else { 1.0 };
        let at = vec3(
            side * (2.2 + hash(n) * 7.0),
            -5.1,
            -4.0 - hash(n + 0.3) * 16.0,
        );
        let size = vec3(0.8, 0.5, 0.8) * (0.5 + 2.4 * hash(n + 0.6).powi(2));
        thing(size, at, rock).rough(0.85)
    });
    boulders(props, 7.0, rocks.collect());

    let colours = [
        vec3(0.7, 0.12, 0.1),
        vec3(0.75, 0.38, 0.05),
        vec3(0.45, 0.1, 0.5),
    ];
    let corals = (0..36).map(|i| {
        let n = i as f32 + 60.0;
        let at = vec3(around(n) * 12.0, -5.0, -5.0 - hash(n + 0.3) * 9.0);
        let turn = Quat::from_rotation_z(around(n + 0.5) * 0.9);
        let size = vec3(0.14, 0.3 + 0.55 * hash(n + 0.7), 0.14);
        turned(size, at + Vec3::Y * size.y * 0.3, turn, colours[i % 3]).rough(0.7)
    });
    props.add(0, Layer::Solid, mesh::tube(0.2, 8), corals.collect());

    let weeds = (0..70).map(|i| {
        let n = i as f32 + 130.0;
        let bed = [-4.2, 4.6, -1.8][i % 3];
        let foot = vec3(bed + around(n) * 2.4, -5.2, -7.0 - hash(n + 0.3) * 5.0);
        let size = vec3(0.07, 0.8 + 1.7 * hash(n + 0.7), 0.025);
        let green = vec3(0.05, 0.28 + 0.2 * hash(n + 0.1), 0.07);
        let weed = thing(size, foot + Vec3::Y * size.y * 0.5, green).kind(WEED);
        weed.home(foot.extend(0.0))
    });
    props.add(0, Layer::Solid, segmented(), weeds.collect());

    let scales = [
        vec3(0.95, 0.55, 0.08),
        vec3(0.75, 0.82, 0.9),
        vec3(0.1, 0.45, 0.9),
    ];
    let swim = (0..24).map(|i| {
        let n = i as f32 + 200.0;
        let school = i % 3;
        let middle = [
            vec3(-0.5, -2.7, -5.2),
            vec3(1.2, -1.9, -7.0),
            vec3(0.2, -3.8, -6.0),
        ][school];
        let off = vec3(
            around(n) * 1.2,
            around(n + 0.2) * 0.9,
            around(n + 0.4) * 0.8,
        );
        let turn = school as f32 * 2.1 + around(n + 0.6) * 1.1;
        let size = Vec3::splat(0.4 + 0.2 * hash(n + 0.8));
        let fish = thing(size, Vec3::ZERO, scales[school]).rough(0.25);
        fish.metal(0.35)
            .kind(FISH)
            .home((middle + off).extend(turn))
    });
    props.add(0, Layer::Solid, fish_mesh(), swim.collect());
}

/// A blade a metre high of many pieces, so it can sway.
fn segmented() -> Mesh {
    let mut blade = Mesh::default();
    let piece = mesh::block(0.0);
    for i in 0..6 {
        let narrow = 1.0 - i as f32 * 0.13;
        let by = Affine3A::from_scale_rotation_translation(
            vec3(narrow, 1.0 / 6.0, narrow),
            Quat::IDENTITY,
            vec3(0.0, (i as f32 + 0.5) / 6.0 - 0.5, 0.0),
        );
        blade.join(&piece, by, Vec3::ONE);
    }
    blade
}

/// Where the lanterns on the bridge and the banks hang.
fn lanterns() -> [Vec3; 9] {
    [
        vec3(-10.0, 3.5, -14.0),
        vec3(-5.0, 3.7, -14.0),
        vec3(0.0, 3.8, -14.0),
        vec3(5.0, 3.7, -14.0),
        vec3(10.0, 3.5, -14.0),
        vec3(-8.0, 1.9, -6.0),
        vec3(8.5, 1.9, -8.0),
        vec3(-6.0, 1.9, -27.0),
        vec3(7.0, 1.9, -27.0),
    ]
}

fn arches(stone: Vec3) -> Vec<Thing> {
    let mut stones = Vec::new();
    for span in 0..5 {
        let middle = (span as f32 - 2.0) * 5.0;
        for i in 0..11 {
            let a = (i as f32 + 0.5) / 11.0 * PI;
            let at = vec3(middle - a.cos() * 2.25, a.sin() * 1.45 + 0.05, -14.0);
            let turn = Quat::from_rotation_z((-2.25 * a.sin()).atan2(1.45 * a.cos()) + PI * 0.5);
            let tone = stone * (0.8 + 0.4 * hash((span * 11 + i) as f32));
            stones.push(turned(vec3(0.72, 0.42, 2.2), at, turn, tone).rough(0.85));
        }
        stones.push(thing(
            vec3(0.65, 1.9, 2.5),
            vec3(middle - 2.5, 0.6, -14.0),
            stone,
        ));
    }
    stones.push(thing(vec3(0.65, 1.9, 2.5), vec3(12.5, 0.6, -14.0), stone));
    stones.push(thing(
        vec3(28.0, 0.45, 2.3),
        vec3(0.0, 1.85, -14.0),
        stone * 0.9,
    ));
    stones.push(thing(
        vec3(28.0, 0.5, 0.18),
        vec3(0.0, 2.3, -12.95),
        stone * 0.7,
    ));
    stones
}

fn town(stones: &mut Vec<Thing>, windows: &mut Vec<Thing>) {
    for i in 0..14 {
        let n = i as f32 + 3.0;
        let x = (i as f32 - 6.5) * 3.4 + around(n);
        let high = 2.6 + 3.4 * hash(n + 0.4);
        let at = vec3(x, high * 0.5 + 0.7, -31.0 - hash(n + 0.8) * 2.0);
        stones.push(thing(vec3(3.0, high, 2.5), at, vec3(0.06, 0.05, 0.06)).rough(1.0));
        for k in 0..6 {
            let m = n * 7.0 + k as f32;
            if hash(m) < 0.55 {
                continue;
            }
            let off = vec3((k % 2) as f32 - 0.5, (k / 2) as f32 * 0.9 + 1.4, 0.0);
            let pane = vec3(x, 0.0, at.z + 1.27) + off;
            if pane.y > high + 0.3 {
                continue;
            }
            let warm = kelvin(2400.0 + 1800.0 * hash(m + 0.5));
            windows.push(thing(vec3(0.34, 0.45, 0.04), pane, warm).glow(2.4));
        }
    }
}

fn bridge(props: &mut Props) {
    let stone = vec3(0.3, 0.25, 0.21);
    let mut stones = arches(stone);
    let mut windows = Vec::new();
    town(&mut stones, &mut windows);
    let dark = stone * 0.6;
    stones.push(thing(vec3(70.0, 1.6, 6.0), vec3(0.0, 0.0, -31.0), dark));
    for side in [-1.0, 1.0] {
        stones.push(thing(
            vec3(8.0, 1.2, 40.0),
            vec3(side * 14.5, 0.0, -10.0),
            dark,
        ));
    }
    let bed = thing(vec3(70.0, 0.4, 60.0), vec3(0.0, -2.0, -15.0), dark * 0.3);
    stones.push(bed);
    props.add(0, Layer::Solid, mesh::block(0.02), stones);
    props.add(0, Layer::Bare, mesh::block(0.01), windows);

    let iron = vec3(0.02, 0.02, 0.025);
    let posts = lanterns().map(|at| {
        let foot = if at.z == -14.0 { 2.1 } else { 0.5 };
        let high = at.y - foot;
        thing(
            vec3(0.09, high, 0.09),
            vec3(at.x, foot + high * 0.5, at.z),
            iron,
        )
    });
    props.add(0, Layer::Solid, mesh::tube(0.4, 8), posts.to_vec());
    let lights = lanterns().map(|at| thing(Vec3::splat(0.34), at, kelvin(2300.0)).glow(9.0));
    props.add(0, Layer::Bare, mesh::ball(10), lights.to_vec());
}

/// The clusters of crystals about the pool, each with its own colour.
const CLUSTERS: [(Vec3, Vec3); 4] = [
    (vec3(-2.9, 0.0, -4.6), vec3(0.15, 0.85, 1.0)),
    (vec3(2.6, 0.0, -5.6), vec3(0.85, 0.25, 1.0)),
    (vec3(0.3, 0.0, -7.6), vec3(0.2, 1.0, 0.55)),
    (vec3(3.0, 0.0, -2.6), vec3(1.0, 0.45, 0.2)),
];

/// A six-sided crystal, a metre high, pointed.
fn crystal() -> Mesh {
    let profile = [
        vec2(0.0, -0.5),
        vec2(0.4, -0.5),
        vec2(0.5, 0.2),
        vec2(0.0, 0.5),
    ];
    mesh::lathe(&profile, 6)
}

fn mirror(props: &mut Props) {
    let dark = vec3(0.05, 0.05, 0.065);
    let bed = thing(vec3(30.0, 0.4, 30.0), vec3(0.0, -0.75, -8.0), dark).rough(0.9);
    props.add(0, Layer::Solid, mesh::block(0.01), vec![bed]);
    let rim = (0..90).map(|i| {
        let n = i as f32;
        let a = n / 90.0 * TAU;
        let out = 1.0 + 0.12 * hash(n);
        let at = vec3(a.cos() * 4.6 * out, -0.04, -4.4 + a.sin() * 3.9 * out);
        let size = vec3(0.6, 0.35, 0.6) * (0.6 + 0.9 * hash(n + 0.5));
        thing(size, at, dark * 1.8).rough(0.6)
    });
    boulders(props, 11.0, rim.collect());
    let cliffs = (0..16).map(|i| {
        let n = i as f32 + 40.0;
        let at = vec3((i as f32 - 7.5) * 2.2, 0.0, -13.0 - hash(n) * 3.0);
        thing(vec3(3.5, 2.0 + 3.5 * hash(n + 0.3), 3.0), at, dark * 0.7).rough(1.0)
    });
    boulders(props, 2.0, cliffs.collect());

    let (mut bright, mut glass) = (Vec::new(), Vec::new());
    for (c, (middle, colour)) in CLUSTERS.into_iter().enumerate() {
        for i in 0..9 {
            let n = (c * 9 + i) as f32 + 0.3;
            let lean = vec2(around(n), around(n + 0.1)) * if i == 0 { 0.2 } else { 1.1 };
            let turn = Quat::from_rotation_x(lean.y) * Quat::from_rotation_z(-lean.x);
            let high = if i == 0 {
                2.0
            } else {
                0.4 + 0.9 * hash(n + 0.2)
            };
            let size = vec3(0.24 * high.sqrt(), high, 0.24 * high.sqrt());
            let off = vec3(lean.x, 0.0, lean.y) * 0.8;
            let at = middle + off + turn * Vec3::Y * high * 0.35;
            let one = turned(size, at, turn, colour).rough(0.08);
            match i % 3 {
                1 => glass.push(one.glow(0.5)),
                _ => bright.push(one.glow(0.35 + 0.5 * hash(n + 0.4)).metal(0.6)),
            }
        }
    }
    props.add(0, Layer::Solid, crystal(), bright);
    props.add(0, Layer::Sheet, crystal(), glass);

    let drops = (0..RINGS).map(|i| {
        let pearl = thing(vec3(0.035, 0.06, 0.035), Vec3::ZERO, vec3(0.6, 0.85, 1.0));
        pearl
            .glow(1.6)
            .kind(DROP)
            .home(Vec4::new(i as f32, 0.0, 0.0, 0.0))
    });
    props.add(0, Layer::Bare, mesh::ball(8), drops.collect());
}

impl Small {
    pub fn new(kind: Kind) -> Self {
        let mut props = Props::default();
        match kind {
            Kind::Coast => coast(&mut props),
            Kind::Deep => deep(&mut props),
            Kind::Bridge => bridge(&mut props),
            Kind::Mirror => mirror(&mut props),
        }
        let gone = Ring {
            at: Vec2::ZERO,
            age: 100.0,
            height: 0.0,
        };
        Self {
            kind,
            props,
            waters: kind.waters(),
            clock: 0.0,
            rings: [gone; RINGS],
            beats: 0.0,
            bass: 0.0,
            high: 0.0,
        }
    }

    /// Time goes on while music sounds; on each beat a drop sets out.
    fn run(&mut self, seconds: f32, sound: &Sound) {
        let seconds = seconds * (sound.level * 4.0).min(1.0);
        self.clock += seconds;
        let glide = 1.0 - (-seconds / GLIDE).exp();
        self.bass += (sound.low - self.bass) * glide;
        self.high += (sound.high - self.high) * glide;
        for ring in &mut self.rings {
            ring.age += seconds;
        }
        let beats = sound.count.floor();
        if beats <= self.beats {
            return;
        }
        self.beats = beats;
        let n = beats * 1.7;
        let (middle, wide) = match self.kind {
            Kind::Mirror => (vec2(0.0, -3.8), vec2(4.2, 3.2)),
            Kind::Bridge => (vec2(0.0, -8.0), vec2(12.0, 7.0)),
            _ => (vec2(0.0, -8.0), vec2(8.0, 6.0)),
        };
        let height = match self.kind {
            Kind::Mirror => 0.012 + 0.014 * sound.low,
            Kind::Bridge => 0.008 + 0.01 * sound.low,
            _ => 0.03 * sound.low,
        };
        let oldest = self.rings.iter_mut().max_by(|a, b| a.age.total_cmp(&b.age));
        if let Some(ring) = oldest {
            *ring = Ring {
                at: middle + vec2(around(n), around(n + 0.5)) * wide,
                age: -FALL,
                height,
            };
        }
    }

    fn own(&self, sound: &Sound) -> [Vec4; OWN] {
        let (top, low) = match self.kind {
            Kind::Coast => (vec3(0.045, 0.09, 0.22), vec3(0.85, 0.3, 0.13)),
            Kind::Deep => (vec3(0.16, 0.42, 0.66), vec3(0.01, 0.06, 0.12)),
            Kind::Bridge => (vec3(0.008, 0.018, 0.065), vec3(0.075, 0.09, 0.2)),
            Kind::Mirror => (vec3(0.002, 0.003, 0.016), vec3(0.012, 0.014, 0.045)),
        };
        let mut own = [Vec4::ZERO; OWN];
        own[0] = top.extend(0.0);
        own[1] = low.extend(0.0);
        own[2] = Vec4::new(self.clock, sound.swell, self.bass, self.high);
        for (i, ring) in self.rings.iter().enumerate() {
            own[4 + i] = Vec4::new(ring.at.x, ring.at.y, ring.age, ring.height);
            // The drop: below everything once it has landed.
            let falling = (-ring.age).max(0.0);
            let high = if falling > 0.0 {
                4.9 * falling * falling + 0.03
            } else {
                -100.0
            };
            own[8 + i] = Vec4::new(ring.at.x, ring.at.y, high, 0.0);
        }
        own
    }

    fn lamps(&self, sound: &Sound) -> Vec<Lamp> {
        match self.kind {
            Kind::Coast => {
                let power = 25.0 + 20.0 * sound.swell;
                vec![Lamp::bulb(LIGHTHOUSE, 14.0, kelvin(2600.0) * power).halo(0.3)]
            }
            Kind::Deep => Vec::new(),
            Kind::Bridge => {
                let each = |(i, at): (usize, Vec3)| {
                    let band = sound.bands[i * 3];
                    let power = 9.0 + 5.0 * self.bass + 2.0 * band;
                    Lamp::bulb(at, 9.0, kelvin(2300.0) * power).halo(0.07)
                };
                lanterns().into_iter().enumerate().map(each).collect()
            }
            Kind::Mirror => {
                let each = |(i, (at, colour)): (usize, (Vec3, Vec3))| {
                    let band = sound.bands[2 + i * 8];
                    let power = 3.0 + 1.5 * band + 3.0 * self.bass;
                    Lamp::bulb(at + vec3(0.0, 1.3, 0.5), 8.0, colour * power).halo(0.12)
                };
                CLUSTERS.into_iter().enumerate().map(each).collect()
            }
        }
    }

    fn sun(&self, sound: &Sound) -> Sun {
        let (way, colour, beams) = match self.kind {
            Kind::Coast => {
                let warm = vec3(1.0, 0.5, 0.2) * (3.4 + 1.2 * sound.swell);
                (vec3(0.2, 0.13, -1.0), warm, 0.12)
            }
            Kind::Deep => (vec3(0.3, 1.0, -0.3), vec3(0.95, 1.0, 0.95) * 3.6, 0.0),
            Kind::Bridge => (vec3(-0.25, 0.3, -0.9), vec3(0.3, 0.4, 0.65) * 1.6, 0.0),
            Kind::Mirror => (vec3(-0.3, 0.6, -0.5), vec3(0.3, 0.4, 0.7) * 0.6, 0.0),
        };
        Sun {
            way: way.normalize(),
            colour,
            beams,
            about: vec3(0.0, 0.0, -10.0),
            radius: 18.0,
        }
    }
}

impl Scene for Small {
    fn shader(&self) -> Cow<'static, str> {
        format!("{}{}", include_str!("common.wgsl"), self.kind.shader()).into()
    }

    fn props(&self) -> &Props {
        &self.props
    }

    fn waters(&self) -> &[Water] {
        &self.waters
    }

    fn step(&mut self, seconds: f32, sound: &Sound) -> Setting {
        self.run(seconds, sound);
        let own = self.own(sound);
        let (ambient, ground, haze) = match self.kind {
            Kind::Coast => (vec3(0.16, 0.16, 0.28), vec3(0.14, 0.08, 0.05), 0.006),
            Kind::Deep => (vec3(0.08, 0.2, 0.32), vec3(0.04, 0.07, 0.08), 0.0),
            Kind::Bridge => (vec3(0.07, 0.1, 0.2), vec3(0.02, 0.022, 0.035), 0.004),
            Kind::Mirror => (vec3(0.025, 0.03, 0.07), vec3(0.008, 0.01, 0.016), 0.012),
        };
        Setting {
            sun: self.sun(sound),
            sky: ambient,
            ground,
            lamps: self.lamps(sound),
            own,
            hidden: 0,
            dry: 0,
            sparks: match self.kind {
                Kind::Deep => 240,
                Kind::Mirror => 90,
                _ => 0,
            },
            close: Vec::new(),
            exposure: match self.kind {
                Kind::Coast => 0.85,
                _ => 1.0,
            },
            bloom: match self.kind {
                Kind::Deep => 0.04,
                Kind::Coast => 0.06,
                Kind::Bridge => 0.07,
                Kind::Mirror => 0.11,
            },
            air: Air {
                haze: Haze {
                    colour: own[1].truncate() * 0.7,
                    density: haze,
                    height: 6.0,
                },
                ..Default::default()
            },
        }
    }
}
