//! The four pictures: what stands in them, their light and what hangs in their air.

use std::borrow::Cow;

use klang_buehne::air::{Air, Haze};
use klang_buehne::glam::{Affine3A, Quat, Vec3, Vec4, vec3};
use klang_buehne::light::{Lamp, Sun, kelvin};
use klang_buehne::mesh::{self, hash};
use klang_buehne::props::{Layer, Props, Thing};
use klang_buehne::scene::{Body, Cloud, OWN, Scene, Setting, Swarm};
use klang_buehne::sound::Sound;
use klang_buehne::view::{Lens, View};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Storm,
    Smoke,
    Fire,
    Ink,
}

/// Seconds between two lightnings at least: never more than three flashes a second.
const BETWEEN: f32 = 0.7;
/// Seconds in which a lightning comes to its brightest: a swell, not a flash. It fades as
/// slowly again and again.
const RISES: f32 = 0.12;
/// Beats from one drop of ink to the next, and how many are kept.
const DROP_EVERY: f32 = 3.0;
const DROPS: usize = 4;
/// Seconds a beat of ink's age counts.
const BEAT: f32 = 0.5;

impl Kind {
    pub const ALL: [Self; 4] = [Self::Storm, Self::Smoke, Self::Fire, Self::Ink];

    #[allow(dead_code)]
    pub fn name(self) -> &'static str {
        match self {
            Self::Storm => "gewitter",
            Self::Smoke => "rauch",
            Self::Fire => "feuer",
            Self::Ink => "tinte",
        }
    }

    /// Seconds before the first picture taken, and between the four.
    #[allow(dead_code)]
    pub fn times(self) -> (f32, f32) {
        match self {
            Self::Storm => (3.05, 1.55),
            Self::Smoke => (3.0, 1.3),
            Self::Fire => (3.0, 0.6),
            Self::Ink => (4.6, 1.1),
        }
    }

    pub fn view(self, aspect: f32) -> View {
        let (at, tip, height) = match self {
            Self::Storm => (vec3(0.0, 0.0, 0.0), 0.16, 0.8),
            Self::Smoke => (vec3(0.0, 0.25, 0.3), -0.04, 0.8),
            Self::Fire => (vec3(0.0, 0.15, -0.6), -0.11, 0.8),
            Self::Ink => (vec3(0.0, 0.0, 0.0), 0.0, 0.7),
        };
        View {
            at,
            turned: Quat::from_rotation_x(tip),
            lens: Lens::even(height, aspect),
        }
    }

    fn clouds(self) -> Vec<Cloud> {
        let boxed = |at, half| Cloud { at, half };
        match self {
            Self::Storm => vec![
                boxed(vec3(-5.0, 4.6, -17.0), vec3(9.0, 2.8, 4.0)),
                boxed(vec3(8.0, 6.0, -22.0), vec3(11.0, 3.6, 5.0)),
            ],
            Self::Smoke => vec![
                boxed(vec3(0.0, 0.4, -4.4), vec3(2.4, 1.4, 1.5)),
                boxed(vec3(-0.15, 0.1, -4.3), vec3(0.95, 1.1, 0.8)),
            ],
            Self::Fire => vec![
                boxed(vec3(0.0, -0.2, -4.2), vec3(0.6, 0.8, 0.6)),
                boxed(vec3(0.0, 1.1, -4.2), vec3(1.0, 1.3, 0.9)),
            ],
            Self::Ink => vec![boxed(vec3(0.0, 0.0, -4.0), vec3(2.4, 1.45, 0.7))],
        }
    }

    fn swarms(self) -> Vec<Swarm> {
        match self {
            Self::Fire => vec![Swarm {
                count: 900,
                body: Body::Light,
            }],
            _ => Vec::new(),
        }
    }

    fn shader(self) -> &'static str {
        match self {
            Self::Storm => include_str!("storm.wgsl"),
            Self::Smoke => include_str!("smoke.wgsl"),
            Self::Fire => include_str!("fire.wgsl"),
            Self::Ink => include_str!("ink.wgsl"),
        }
    }
}

pub struct Small {
    kind: Kind,
    props: Props,
    clouds: Vec<Cloud>,
    swarms: Vec<Swarm>,
    /// Seconds gone by; how far the wind has blown (faster when loud).
    time: f32,
    wind: f32,
    /// Where the last lightning struck, and when.
    struck: Vec3,
    last: f32,
}

fn turned(size: Vec3, at: Vec3, turn: Quat, colour: Vec3) -> Thing {
    let by = Affine3A::from_scale_rotation_translation(size, turn, at);
    Thing::new(by, colour)
}

fn thing(size: Vec3, at: Vec3, colour: Vec3) -> Thing {
    turned(size, at, Quat::IDENTITY, colour)
}

/// A floor, its top at -1.
fn floor(colour: Vec3) -> Thing {
    thing(vec3(60.0, 0.2, 60.0), vec3(0.0, -1.1, -20.0), colour).rough(0.95)
}

/// Firs, `count` of them in a row `deep` metres away.
fn firs(count: u32, deep: f32, wide: f32, colour: Vec3) -> Vec<Thing> {
    (0..count)
        .map(|i| {
            let n = i as f32 + deep;
            let high = 1.3 + hash(n) * 2.0;
            let x = (i as f32 / count as f32 - 0.5) * wide + hash(n + 0.7);
            let at = vec3(x, high * 0.5 - 1.05, -deep - hash(n + 0.4) * 1.5);
            thing(vec3(1.0, high, 1.0), at, colour).rough(1.0)
        })
        .collect()
}

fn storm(props: &mut Props) {
    let dark = vec3(0.012, 0.016, 0.022);
    props.add(0, Layer::Solid, mesh::block(0.02), vec![floor(dark)]);
    let hills = (0..7).map(|i| {
        let n = i as f32;
        let size = vec3(14.0, 2.0 + hash(n) * 3.0, 6.0);
        let at = vec3(-30.0 + n * 10.0, -1.4, -30.0 - hash(n + 0.5) * 8.0);
        thing(size, at, dark).rough(1.0)
    });
    props.add(0, Layer::Solid, mesh::ball(20), hills.collect());
    let trees = firs(26, 16.0, 30.0, vec3(0.005, 0.01, 0.012));
    props.add(0, Layer::Solid, mesh::tube(0.0, 7), trees);
}

fn hall(props: &mut Props) {
    let black = vec3(0.012, 0.012, 0.014);
    let blocks = vec![
        floor(vec3(0.06, 0.055, 0.05)).rough(0.45),
        thing(vec3(16.0, 8.0, 0.2), vec3(0.0, 1.0, -7.5), black),
        // The lamp's hood.
        thing(vec3(0.3, 0.16, 0.3), vec3(0.75, 2.02, -4.4), black),
    ];
    props.add(0, Layer::Solid, mesh::block(0.02), blocks);
    // A globe hung into the beam: its shadow runs down through the smoke.
    let globe = thing(
        Vec3::splat(0.24),
        vec3(0.58, 1.12, -4.3),
        vec3(0.3, 0.02, 0.02),
    );
    let jet = thing(
        vec3(0.12, 0.1, 0.12),
        vec3(-0.15, -0.97, -4.3),
        Vec3::splat(0.08),
    );
    props.add(
        0,
        Layer::Solid,
        mesh::ball(20),
        vec![globe.rough(0.25), jet],
    );
}

fn camp(props: &mut Props) {
    let wood = vec3(0.09, 0.04, 0.018);
    let logs = (0..6).map(|i| {
        let a = i as f32 * std::f32::consts::TAU / 6.0 + 0.3;
        // Leaning on each other.
        let turn = Quat::from_rotation_y(-a) * Quat::from_rotation_z(1.2);
        let at = vec3(a.cos() * 0.2, -0.88, -4.2 + a.sin() * 0.2);
        turned(vec3(0.11, 0.62, 0.11), at, turn, wood).rough(0.9)
    });
    props.add(0, Layer::Solid, mesh::tube(0.8, 9), logs.collect());
    let stones = (0..13).map(|i| {
        let a = i as f32 * std::f32::consts::TAU / 13.0;
        let size = vec3(0.2, 0.14 + 0.06 * hash(i as f32), 0.18);
        let at = vec3(a.cos() * 0.55, -0.98, -4.2 + a.sin() * 0.55);
        thing(size, at, vec3(0.09, 0.085, 0.08)).rough(0.8)
    });
    props.add(0, Layer::Solid, mesh::ball(8), stones.collect());
    let ground = vec![floor(vec3(0.05, 0.035, 0.02))];
    props.add(0, Layer::Solid, mesh::block(0.02), ground);
    let mut trees = firs(16, 9.0, 16.0, vec3(0.012, 0.025, 0.018));
    trees.extend(firs(20, 13.0, 24.0, vec3(0.008, 0.016, 0.016)));
    props.add(0, Layer::Solid, mesh::tube(0.0, 7), trees);
}

fn glass(props: &mut Props) {
    let pale = vec3(0.6, 0.66, 0.7);
    let wall = thing(vec3(12.0, 8.0, 0.2), vec3(0.0, 0.0, -5.2), pale).glow(1.0);
    props.add(0, Layer::Solid, mesh::block(0.01), vec![wall]);
}

impl Small {
    pub fn new(kind: Kind) -> Self {
        let mut props = Props::default();
        match kind {
            Kind::Storm => storm(&mut props),
            Kind::Smoke => hall(&mut props),
            Kind::Fire => camp(&mut props),
            Kind::Ink => glass(&mut props),
        }
        Self {
            kind,
            props,
            clouds: kind.clouds(),
            swarms: kind.swarms(),
            time: 0.0,
            wind: 0.0,
            struck: Vec3::ZERO,
            last: -10.0,
        }
    }

    /// Lightning on a hit of the bass, somewhere else each time, not too soon after the last.
    fn strike(&mut self, sound: &Sound) {
        let hit = sound.onset[0].max(sound.drop);
        if hit < 0.5 || self.time - self.last < BETWEEN {
            return;
        }
        self.last = self.time;
        let n = (self.time * 7.0).floor();
        let cloud = self.clouds[(hash(n) * 1.99) as usize];
        let off = vec3(hash(n + 1.0), hash(n + 2.0) * 0.5, hash(n + 3.0)) * 1.2 - 0.6;
        self.struck = cloud.at + cloud.half * off;
    }

    /// How bright the last lightning is now, 0..1.
    fn flash(&self) -> f32 {
        let age = (self.time - self.last).max(0.0) / RISES;
        age * (1.0 - age).exp()
    }

    fn lamps(&self, sound: &Sound) -> Vec<Lamp> {
        match self.kind {
            Kind::Storm => {
                let bolt = vec3(0.55, 0.65, 1.0) * 45.0 * self.flash();
                let far = vec3(0.9, 0.4, 0.8) * (3.0 + 9.0 * sound.swell);
                vec![
                    Lamp::bulb(self.struck, 9.0, bolt),
                    Lamp::bulb(vec3(10.0, 5.0, -21.0), 8.0, far),
                ]
            }
            Kind::Smoke => {
                let warm = kelvin(2900.0).lerp(vec3(0.5, 0.4, 1.0), sound.mid * 0.7);
                let power = 75.0 + 35.0 * sound.low;
                let at = vec3(0.75, 1.95, -4.4);
                let way = vec3(-0.34, -1.0, 0.02);
                let rim = vec3(0.1, 0.3, 0.9) * (1.2 + 2.5 * sound.high);
                vec![
                    Lamp::spot(at, 7.0, warm * power, way, 0.36),
                    Lamp::bulb(vec3(-3.0, 0.6, -5.8), 6.0, rim),
                ]
            }
            Kind::Fire => {
                let t = self.time;
                let flicker = 1.0 + 0.08 * (t * 9.0).sin() + 0.06 * (t * 15.7).sin();
                let fire = kelvin(1900.0) * (4.0 + 3.0 * sound.low) * flicker;
                vec![
                    Lamp::bulb(vec3(0.0, -0.45, -4.2), 9.0, fire),
                    Lamp::bulb(vec3(-4.0, 3.0, -2.0), 14.0, vec3(0.1, 0.18, 0.45) * 5.0),
                ]
            }
            Kind::Ink => Vec::new(),
        }
    }

    /// The drops of ink as `ink.wgsl` reads them: each born on its beat, sinking.
    fn drops(&self, sound: &Sound, own: &mut [Vec4; OWN]) {
        let newest = (sound.count / DROP_EVERY).floor();
        for k in 0..DROPS {
            let n = newest - k as f32;
            if n < 0.0 {
                continue;
            }
            let age = (sound.count - n * DROP_EVERY) * BEAT;
            let x = (hash(n * 3.1) - 0.5) * 0.7 + [-1.3, 0.2, 1.3, -0.4][n as usize % 4];
            let y = 0.75 - 0.3 * age.sqrt() * (1.0 + 0.4 * hash(n + 0.2));
            let z = -4.0 + (hash(n + 0.6) - 0.5) * 0.3;
            own[3 + n as usize % DROPS] = Vec4::new(x, y, z, age);
        }
    }

    fn sun(&self) -> Sun {
        let (way, colour) = match self.kind {
            Kind::Storm => (vec3(-0.12, 0.38, -0.9), vec3(0.5, 0.62, 0.95) * 0.9),
            _ => (Vec3::Y, Vec3::ZERO),
        };
        Sun {
            way: way.normalize(),
            colour,
            beams: 0.0,
            about: vec3(0.0, 0.0, -14.0),
            radius: 22.0,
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

    fn clouds(&self) -> &[Cloud] {
        &self.clouds
    }

    fn swarms(&self) -> &[Swarm] {
        &self.swarms
    }

    fn step(&mut self, seconds: f32, sound: &Sound) -> Setting {
        self.time += seconds;
        self.wind += seconds * (0.35 + 0.9 * sound.level);
        if self.kind == Kind::Storm {
            self.strike(sound);
        }
        let (top, low, ambient) = match self.kind {
            Kind::Storm => (vec3(0.004, 0.007, 0.022), vec3(0.035, 0.045, 0.085), 0.07),
            Kind::Smoke => (Vec3::ZERO, Vec3::splat(0.002), 0.012),
            Kind::Fire => (vec3(0.002, 0.004, 0.016), vec3(0.012, 0.018, 0.04), 0.04),
            Kind::Ink => (Vec3::splat(0.8), Vec3::splat(0.8), 0.3),
        };
        let mut own = [Vec4::ZERO; OWN];
        own[0] = top.extend(0.0);
        own[1] = low.extend(0.0);
        own[2] = Vec4::new(self.wind, sound.swell, 0.0, 0.0);
        if self.kind == Kind::Ink {
            self.drops(sound, &mut own);
        }
        Setting {
            sun: self.sun(),
            sky: Vec3::splat(ambient) * vec3(0.8, 0.9, 1.25),
            ground: Vec3::splat(ambient * 0.4),
            lamps: self.lamps(sound),
            own,
            hidden: 0,
            dry: 0,
            sparks: 0,
            close: Vec::new(),
            exposure: 1.0,
            bloom: match self.kind {
                Kind::Ink => 0.0,
                Kind::Storm => 0.06,
                Kind::Smoke => 0.05,
                Kind::Fire => 0.11,
            },
            air: Air {
                haze: Haze {
                    colour: low * 0.8,
                    density: if self.kind == Kind::Storm { 0.012 } else { 0.0 },
                    height: 8.0,
                },
                ..Default::default()
            },
        }
    }
}
