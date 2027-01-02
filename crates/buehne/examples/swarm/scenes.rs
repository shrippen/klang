//! The four pictures: what stands in them, their light and their particles.

use std::borrow::Cow;

use klang_buehne::air::{Air, Haze};
use klang_buehne::glam::{Affine3A, Quat, Vec3, Vec4, vec3};
use klang_buehne::light::{Lamp, Sun, kelvin};
use klang_buehne::mesh;
use klang_buehne::props::{Layer, Props, Thing};
use klang_buehne::scene::{Body, OWN, Scene, Setting, Swarm};
use klang_buehne::sound::Sound;
use klang_buehne::view::{Lens, View};

/// Metres the air is lit, where lamps have a halo.
const REACH: f32 = 90.0;

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Snow,
    Sparks,
    Ink,
    Neon,
}

impl Kind {
    pub const ALL: [Self; 4] = [Self::Snow, Self::Sparks, Self::Ink, Self::Neon];

    pub fn name(self) -> &'static str {
        match self {
            Self::Snow => "schnee",
            Self::Sparks => "funken",
            Self::Ink => "tusche",
            Self::Neon => "neon",
        }
    }

    /// Seconds before the first picture taken, and between the four.
    pub fn times(self) -> (f32, f32) {
        match self {
            Self::Snow => (6.0, 8.0),
            Self::Sparks => (3.0, 0.14),
            Self::Ink => (2.5, 2.2),
            Self::Neon => (4.0, 1.3),
        }
    }

    pub fn view(self, aspect: f32) -> View {
        let (at, tip, height) = match self {
            Self::Snow => (vec3(0.0, 0.25, 0.0), -0.14, 0.75),
            Self::Sparks => (vec3(0.0, 0.45, -0.9), -0.25, 0.8),
            Self::Ink => (vec3(0.0, 0.0, 0.0), 0.0, 0.8),
            Self::Neon => (vec3(0.0, 0.55, -0.6), -0.11, 0.85),
        };
        View {
            at,
            turned: Quat::from_rotation_x(tip),
            lens: Lens::even(height, aspect),
        }
    }

    fn swarm(self) -> Swarm {
        let (count, body) = match self {
            Self::Snow => (40_000, Body::Solid),
            Self::Sparks => (20_000, Body::Light),
            Self::Ink => (60_000, Body::Solid),
            Self::Neon => (240 * 48, Body::Light),
        };
        Swarm { count, body }
    }

    fn shader(self) -> &'static str {
        match self {
            Self::Snow => include_str!("snow.wgsl"),
            Self::Sparks => include_str!("sparks.wgsl"),
            Self::Ink => include_str!("ink.wgsl"),
            Self::Neon => include_str!("neon.wgsl"),
        }
    }
}

pub struct Small {
    kind: Kind,
    props: Props,
    swarms: [Swarm; 1],
}

fn thing(size: Vec3, at: Vec3, colour: Vec3) -> Thing {
    let by = Affine3A::from_scale_rotation_translation(size, Quat::IDENTITY, at);
    Thing::new(by, colour)
}

/// A floor, its top at -1, of the surface the scene knows as `kind` 1.
fn floor(colour: Vec3) -> Thing {
    let at = vec3(0.0, -1.1, -7.0);
    thing(vec3(30.0, 0.2, 30.0), at, colour).kind(1.0)
}

fn snow(props: &mut Props) {
    let wood = vec3(0.12, 0.06, 0.03);
    let iron = vec3(0.04, 0.045, 0.05);
    let lamp = vec3(-2.1, 0.55, -5.8);
    let blocks = vec![
        floor(vec3(0.5, 0.55, 0.65)).rough(0.95),
        // The bench as `snow.wgsl` catches the flakes, its back and legs.
        thing(vec3(1.6, 0.12, 0.6), vec3(-1.1, -0.62, -5.2), wood),
        thing(vec3(1.6, 0.35, 0.08), vec3(-1.1, -0.3, -5.52), wood),
        thing(vec3(0.1, 0.34, 0.5), vec3(-1.8, -0.83, -5.2), iron),
        thing(vec3(0.1, 0.34, 0.5), vec3(-0.4, -0.83, -5.2), iron),
        thing(vec3(0.09, 2.1, 0.09), vec3(lamp.x, -0.05, lamp.z), iron),
    ];
    props.add(0, Layer::Solid, mesh::block(0.02), blocks);
    let bulb = thing(Vec3::splat(0.22), lamp + Vec3::Y * 0.5, kelvin(2600.0));
    let ball = thing(
        Vec3::splat(0.64),
        vec3(1.25, -0.68, -4.6),
        vec3(0.35, 0.02, 0.02),
    );
    props.add(
        0,
        Layer::Solid,
        mesh::ball(16),
        vec![bulb.glow(9.0), ball.rough(0.35)],
    );
    // Dark firs behind.
    let firs = (0..14)
        .map(|i| {
            let n = i as f32;
            let high = 1.6 + mesh::hash(n) * 1.8;
            let at = vec3(
                -8.0 + n * 1.25,
                high * 0.5 - 1.0,
                -10.5 - mesh::hash(n + 0.4) * 2.0,
            );
            thing(vec3(1.0, high, 1.0), at, vec3(0.012, 0.028, 0.03)).rough(1.0)
        })
        .collect();
    props.add(0, Layer::Solid, mesh::tube(0.0, 7), firs);
}

fn forge(props: &mut Props) {
    let iron = vec3(0.12, 0.12, 0.13);
    let blocks = vec![
        floor(vec3(0.09, 0.07, 0.06)),
        thing(vec3(1.1, 0.2, 0.48), vec3(0.0, -0.42, -4.0), iron)
            .metal(1.0)
            .rough(0.3),
        thing(vec3(0.44, 0.48, 0.32), vec3(0.0, -0.76, -4.0), iron)
            .metal(1.0)
            .rough(0.45),
        // The back wall.
        thing(
            vec3(14.0, 6.0, 0.4),
            vec3(0.0, 0.5, -8.0),
            vec3(0.05, 0.025, 0.018),
        )
        .rough(0.95),
    ];
    props.add(0, Layer::Solid, mesh::block(0.02), blocks);
}

fn paper(props: &mut Props) {
    let sheet = thing(
        vec3(12.0, 8.0, 0.2),
        vec3(0.0, 0.0, -4.12),
        vec3(0.82, 0.72, 0.56),
    );
    props.add(0, Layer::Solid, mesh::block(0.01), vec![sheet]);
}

fn room(props: &mut Props) {
    let dark = vec3(0.012, 0.012, 0.02);
    let walls = vec![
        floor(dark).rough(0.12),
        thing(vec3(12.0, 7.0, 0.2), vec3(0.0, 1.0, -8.5), dark).kind(1.0),
        thing(vec3(0.2, 7.0, 12.0), vec3(-4.2, 1.0, -5.0), dark).kind(1.0),
        thing(vec3(0.2, 7.0, 12.0), vec3(4.2, 1.0, -5.0), dark).kind(1.0),
    ];
    props.add(0, Layer::Solid, mesh::block(0.0), walls);
    let hearts = [vec3(-1.1, 0.15, -5.0), vec3(1.1, 0.25, -5.2)];
    let hearts = hearts.map(|at| thing(Vec3::splat(0.22), at, vec3(0.6, 0.7, 1.0)).glow(3.0));
    props.add(0, Layer::Solid, mesh::ball(16), hearts.to_vec());
}

impl Small {
    pub fn new(kind: Kind) -> Self {
        let mut props = Props::default();
        match kind {
            Kind::Snow => snow(&mut props),
            Kind::Sparks => forge(&mut props),
            Kind::Ink => paper(&mut props),
            Kind::Neon => room(&mut props),
        }
        Self {
            kind,
            props,
            swarms: [kind.swarm()],
        }
    }

    /// As many particles as asked for, to measure.
    pub fn crowded(kind: Kind, count: u32) -> Self {
        let mut small = Self::new(kind);
        small.swarms[0].count = count;
        small
    }

    fn lamps(&self, sound: &Sound) -> Vec<Lamp> {
        let hit = sound.onset[0];
        match self.kind {
            Kind::Snow => {
                let warm = kelvin(2600.0) * (6.0 + 1.5 * sound.low);
                let at = vec3(-2.1, 1.05, -5.8);
                vec![
                    Lamp::bulb(at, 9.0, warm).halo(0.5),
                    Lamp::bulb(vec3(2.5, 1.8, -3.0), 10.0, vec3(0.25, 0.4, 0.9) * 3.0),
                ]
            }
            Kind::Sparks => {
                let fire = kelvin(1800.0) * (0.5 + 5.0 * hit * hit);
                vec![
                    Lamp::bulb(vec3(0.0, -0.05, -3.9), 6.0, fire).halo(0.25),
                    Lamp::bulb(vec3(-2.8, 1.4, -5.5), 8.0, kelvin(1600.0) * 3.0).halo(0.3),
                    Lamp::bulb(vec3(2.5, 1.5, -2.5), 7.0, vec3(0.15, 0.25, 0.6) * 2.0),
                ]
            }
            Kind::Ink => Vec::new(),
            Kind::Neon => {
                let pulse = 1.0 + 2.0 * sound.beat;
                vec![
                    Lamp::bulb(vec3(-1.1, 0.15, -5.0), 6.0, vec3(0.1, 0.6, 1.0) * pulse).halo(0.3),
                    Lamp::bulb(vec3(1.1, 0.25, -5.2), 6.0, vec3(1.0, 0.1, 0.7) * pulse).halo(0.3),
                ]
            }
        }
    }
}

impl Scene for Small {
    /// For the halos of its lamps; the ink has none.
    fn air(&self) -> f32 {
        if self.kind == Kind::Ink { 0.0 } else { REACH }
    }

    fn shader(&self) -> Cow<'static, str> {
        format!("{}{}", include_str!("common.wgsl"), self.kind.shader()).into()
    }

    fn props(&self) -> &Props {
        &self.props
    }

    fn swarms(&self) -> &[Swarm] {
        &self.swarms
    }

    fn step(&mut self, _: f32, sound: &Sound) -> Setting {
        let (top, low, ambient) = match self.kind {
            Kind::Snow => (vec3(0.004, 0.008, 0.03), vec3(0.03, 0.045, 0.09), 0.16),
            Kind::Sparks => (vec3(0.0, 0.0, 0.0), vec3(0.008, 0.004, 0.003), 0.05),
            Kind::Ink => (Vec3::splat(0.6), Vec3::splat(0.6), 0.1),
            Kind::Neon => (vec3(0.0, 0.0, 0.004), vec3(0.004, 0.002, 0.012), 0.03),
        };
        let mut own = [Vec4::ZERO; OWN];
        own[0] = top.extend(0.0);
        own[1] = low.extend(0.0);
        let moon = if self.kind == Kind::Snow { 0.35 } else { 0.0 };
        Setting {
            sun: Sun {
                way: vec3(0.5, 0.6, 0.4),
                colour: vec3(0.5, 0.65, 1.0) * moon,
                beams: 0.0,
                about: vec3(0.0, 0.0, -6.0),
                radius: 9.0,
            },
            sky: Vec3::splat(ambient) * vec3(0.8, 0.9, 1.2),
            ground: Vec3::splat(ambient * 0.5),
            lamps: self.lamps(sound),
            own,
            hidden: 0,
            dry: 0,
            sparks: 0,
            close: Vec::new(),
            exposure: 1.0,
            bloom: match self.kind {
                Kind::Ink => 0.0,
                Kind::Snow => 0.06,
                Kind::Sparks => 0.12,
                Kind::Neon => 0.14,
            },
            air: Air {
                haze: Haze {
                    colour: low * 0.7,
                    density: if self.kind == Kind::Snow { 0.03 } else { 0.0 },
                    height: 6.0,
                },
                ..Default::default()
            },
        }
    }
}
