//! The four pictures of land: where the ground lies, what grows on it, its light, and how
//! it all moves to the music.

use std::borrow::Cow;
use std::f32::consts::TAU;

use klang_buehne::air::{Air, Haze};
use klang_buehne::glam::{Affine3A, Quat, Vec2, Vec3, Vec4, vec2, vec3};
use klang_buehne::land::{Form, Land, Plant, Spot};
use klang_buehne::light::{Lamp, Sun, kelvin};
use klang_buehne::mesh::{self, hash};
use klang_buehne::props::{Layer, Props, Thing};
use klang_buehne::scene::{OWN, Scene, Setting, Water};
use klang_buehne::sound::Sound;
use klang_buehne::view::{Lens, View};

/// Metres the air is lit, where lamps have a halo.
const REACH: f32 = 90.0;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Alps,
    Rain,
    Meadow,
    Garden,
}

// ---- noise ----------------------------------------------------------------------------------

/// Even noise 0..1, one bump a metre.
fn noise(at: Vec2) -> f32 {
    let cell = at.floor();
    let f = at - cell;
    let f = f * f * (Vec2::splat(3.0) - 2.0 * f);
    let h = |dx: f32, dz: f32| hash((cell.x + dx) * 57.31 + (cell.y + dz) * 113.97);
    let near = h(0.0, 0.0) + (h(1.0, 0.0) - h(0.0, 0.0)) * f.x;
    let far = h(0.0, 1.0) + (h(1.0, 1.0) - h(0.0, 1.0)) * f.x;
    near + (far - near) * f.y
}

fn rolling(at: Vec2, octaves: i32) -> f32 {
    let (mut sum, mut share, mut p) = (0.0, 0.5, at);
    for _ in 0..octaves {
        sum += noise(p) * share;
        p = vec2(p.x * 1.6 - p.y * 1.2, p.x * 1.2 + p.y * 1.6) + 17.3;
        share *= 0.5;
    }
    sum
}

/// Sharp crests, 0..1.
fn ridged(at: Vec2, octaves: i32) -> f32 {
    let (mut sum, mut share, mut p, mut carry) = (0.0, 0.5, at, 1.0);
    for _ in 0..octaves {
        let crest = 1.0 - (noise(p) * 2.0 - 1.0).abs();
        let crest = crest * crest * carry;
        sum += crest * share;
        carry = (crest * 1.6).min(1.0);
        p = vec2(p.x * 1.7 - p.y * 1.1, p.x * 1.1 + p.y * 1.7) + 9.1;
        share *= 0.5;
    }
    sum
}

fn rise(from: f32, to: f32, x: f32) -> f32 {
    let t = ((x - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

// ---- the lands ------------------------------------------------------------------------------

/// A pass: a meadow shoulder, a valley ahead of it, peaks all around.
fn alps_height(at: Vec2) -> f32 {
    let valley = -70.0 * rise(20.0, 420.0, -at.y);
    let side = (at.x + 90.0 * (at.y * 0.0021).sin()).abs();
    let wall = rise(120.0, 1100.0, side) + rise(900.0, 2100.0, -at.y);
    let peaks = ridged(at / 620.0 + 3.0, 7);
    let high = wall.min(1.0) * (120.0 + 620.0 * peaks * rise(200.0, 1300.0, at.length()));
    let lumps = (rolling(at / 38.0, 4) - 0.5) * 9.0 * rise(4.0, 60.0, at.length());
    valley + high + lumps + (rolling(at / 9.0, 3) - 0.5) * 1.1
}

fn rain_height(at: Vec2) -> f32 {
    let hummocks = (rolling(at / 3.5, 4) - 0.5) * 1.3;
    let lie = (rolling(at / 22.0, 3) - 0.5) * 6.0;
    hummocks + lie + 4.0 * rise(12.0, 60.0, -at.y)
}

fn meadow_height(at: Vec2) -> f32 {
    let swell = (rolling(at / 90.0, 4) - 0.45) * 16.0;
    let near = (rolling(at / 8.0, 3) - 0.5) * 0.5;
    swell * rise(6.0, 70.0, at.length()) + near + 22.0 * rise(180.0, 420.0, -at.y)
}

/// Where the garden's pond lies.
const POND: Vec2 = Vec2::new(2.6, -9.5);

fn garden_height(at: Vec2) -> f32 {
    let bed = (rolling(at / 5.0, 3) - 0.5) * 0.5;
    let pond = 1.0 - rise(0.55, 1.15, ((at - POND) / vec2(3.6, 2.6)).length());
    bed * (1.0 - pond) - 0.9 * pond + 2.5 * rise(14.0, 30.0, at.length())
}

/// The garden's path, how far `at` lies beside its middle.
fn beside_path(at: Vec2) -> f32 {
    (at.x + 0.9 - 1.3 * (at.y * 0.28).sin()).abs()
}

// ---- what grows -----------------------------------------------------------------------------

fn thick(spot: Spot, size: f32, from: f32, seed: f32) -> f32 {
    let n = noise(vec2(spot.at.x, spot.at.z) / size + seed);
    rise(from - 0.08, from + 0.08, n)
}

fn alp_grass(s: Spot) -> f32 {
    (1.0 - rise(0.25, 0.4, s.slope)) * (1.0 - rise(90.0, 140.0, s.at.y))
}

fn alp_flower(s: Spot) -> f32 {
    alp_grass(s) * thick(s, 6.0, 0.62, 4.0) * 0.6
}

fn alp_fir(s: Spot) -> f32 {
    let wood = thick(s, 90.0, 0.5, 11.0);
    let clear = rise(30.0, 80.0, vec2(s.at.x, s.at.z).length());
    wood * clear * (1.0 - rise(0.45, 0.6, s.slope)) * (1.0 - rise(150.0, 230.0, s.at.y))
}

fn alp_shrub(s: Spot) -> f32 {
    thick(s, 11.0, 0.7, 2.0) * (1.0 - rise(0.3, 0.5, s.slope))
}

fn anywhere(_: Spot) -> f32 {
    1.0
}

fn rain_leaves(s: Spot) -> f32 {
    let path = rise(0.7, 1.6, (s.at.x - 0.5 * (s.at.z * 0.4).sin()).abs());
    thick(s, 3.0, 0.42, 1.0) * path
}

fn rain_fern(s: Spot) -> f32 {
    let path = rise(0.5, 1.2, (s.at.x - 0.5 * (s.at.z * 0.4).sin()).abs());
    thick(s, 2.0, 0.3, 7.0) * path
}

fn rain_bush(s: Spot) -> f32 {
    thick(s, 6.0, 0.55, 3.0) * rise(5.0, 9.0, vec2(s.at.x, s.at.z).length())
}

fn rain_tree(s: Spot) -> f32 {
    // Nothing before the camera: a trunk there would hide all.
    let beside = vec2(s.at.x.abs() - 1.0, (s.at.z + 3.0) * 0.45).length();
    let clear = rise(3.5, 5.0, beside);
    0.8 * clear
}

fn meadow_grass(s: Spot) -> f32 {
    0.55 + 0.45 * thick(s, 5.0, 0.4, 0.0)
}

fn daisies(s: Spot) -> f32 {
    thick(s, 4.0, 0.57, 21.0) * 0.8
}

fn poppies(s: Spot) -> f32 {
    thick(s, 7.0, 0.66, 5.0) * 0.8
}

fn buttercups(s: Spot) -> f32 {
    thick(s, 3.0, 0.6, 33.0) * 0.7
}

fn meadow_bush(s: Spot) -> f32 {
    thick(s, 16.0, 0.72, 8.0) * rise(18.0, 30.0, vec2(s.at.x, s.at.z).length())
}

fn meadow_tree(s: Spot) -> f32 {
    thick(s, 60.0, 0.58, 14.0) * rise(45.0, 80.0, vec2(s.at.x, s.at.z).length())
}

fn lawn(s: Spot) -> f32 {
    let at = vec2(s.at.x, s.at.z);
    rise(0.7, 1.1, beside_path(at)) * rise(-0.3, -0.15, s.at.y)
}

fn garden_bloom(s: Spot) -> f32 {
    let at = vec2(s.at.x, s.at.z);
    let edge = 1.0 - rise(1.6, 2.6, beside_path(at));
    lawn(s) * edge * thick(s, 1.6, 0.5, 6.0)
}

fn garden_fern(s: Spot) -> f32 {
    let at = vec2(s.at.x, s.at.z);
    let bank = 1.0 - rise(1.1, 1.8, ((at - POND) / vec2(3.6, 2.6)).length());
    bank * rise(-0.3, -0.1, s.at.y) + lawn(s) * thick(s, 4.0, 0.72, 9.0)
}

fn garden_bush(s: Spot) -> f32 {
    let at = vec2(s.at.x, s.at.z);
    let off_pond = rise(4.5, 6.0, (at - POND).length());
    lawn(s) * thick(s, 4.0, 0.6, 12.0) * rise(3.0, 4.5, beside_path(at)) * off_pond
}

fn garden_tree(s: Spot) -> f32 {
    lawn(s) * rise(11.0, 14.0, vec2(s.at.x, s.at.z + 6.0).length())
}

#[allow(clippy::too_many_arguments)]
const fn plant(
    form: Form,
    apart: f32,
    tall: f32,
    reach: f32,
    colour: [f32; 3],
    stem: [f32; 3],
    grows: fn(Spot) -> f32,
) -> Plant {
    Plant {
        form,
        apart,
        tall,
        reach,
        colour: Vec3::from_array(colour),
        stem: Vec3::from_array(stem),
        grows,
    }
}

const BARK: [f32; 3] = [0.07, 0.045, 0.03];
const STALK: [f32; 3] = [0.05, 0.13, 0.025];

fn alps_plants() -> Vec<Plant> {
    use Form::{Bush, Conifer, Flower, Grass};
    vec![
        plant(Grass, 0.28, 0.3, 55.0, [0.17, 0.27, 0.05], STALK, alp_grass),
        plant(
            Flower,
            0.45,
            0.28,
            45.0,
            [0.75, 0.7, 0.8],
            STALK,
            alp_flower,
        ),
        plant(
            Conifer,
            5.5,
            11.0,
            1100.0,
            [0.045, 0.13, 0.07],
            BARK,
            alp_fir,
        ),
        plant(Bush, 2.4, 0.7, 90.0, [0.13, 0.2, 0.05], BARK, alp_shrub),
    ]
}

fn rain_plants() -> Vec<Plant> {
    use Form::{Broadleaf, Bush, Fern, Grass, Leaves};
    vec![
        plant(
            Leaves,
            1.3,
            1.5,
            45.0,
            [0.035, 0.2, 0.035],
            STALK,
            rain_leaves,
        ),
        plant(Fern, 0.9, 0.8, 35.0, [0.08, 0.27, 0.04], STALK, rain_fern),
        plant(Bush, 2.6, 2.4, 70.0, [0.025, 0.12, 0.035], BARK, rain_bush),
        plant(
            Broadleaf,
            6.5,
            14.0,
            120.0,
            [0.04, 0.16, 0.03],
            BARK,
            rain_tree,
        ),
        plant(Grass, 0.4, 0.3, 25.0, [0.07, 0.2, 0.04], STALK, anywhere),
    ]
}

fn meadow_plants() -> Vec<Plant> {
    use Form::{Broadleaf, Bush, Flower, Grass};
    vec![
        plant(
            Grass,
            0.17,
            0.42,
            60.0,
            [0.28, 0.36, 0.06],
            STALK,
            meadow_grass,
        ),
        plant(Flower, 0.4, 0.46, 55.0, [0.85, 0.85, 0.8], STALK, daisies),
        plant(
            Flower,
            0.45,
            0.55,
            60.0,
            [0.75, 0.035, 0.015],
            STALK,
            poppies,
        ),
        plant(
            Flower,
            0.35,
            0.38,
            45.0,
            [0.9, 0.6, 0.02],
            STALK,
            buttercups,
        ),
        plant(Bush, 3.0, 1.6, 160.0, [0.07, 0.16, 0.03], BARK, meadow_bush),
        plant(
            Broadleaf,
            8.0,
            9.0,
            600.0,
            [0.08, 0.2, 0.035],
            BARK,
            meadow_tree,
        ),
    ]
}

fn garden_plants() -> Vec<Plant> {
    use Form::{Broadleaf, Bush, Fern, Flower, Grass};
    vec![
        plant(Grass, 0.16, 0.16, 30.0, [0.08, 0.2, 0.05], STALK, lawn),
        plant(
            Flower,
            0.24,
            0.4,
            35.0,
            [0.8, 0.5, 0.75],
            STALK,
            garden_bloom,
        ),
        plant(
            Fern,
            0.7,
            0.65,
            35.0,
            [0.05, 0.17, 0.05],
            STALK,
            garden_fern,
        ),
        plant(Bush, 1.5, 1.2, 50.0, [0.04, 0.12, 0.04], BARK, garden_bush),
        plant(
            Broadleaf,
            5.0,
            7.0,
            90.0,
            [0.03, 0.1, 0.035],
            BARK,
            garden_tree,
        ),
    ]
}

impl Kind {
    pub const ALL: [Self; 4] = [Self::Alps, Self::Rain, Self::Meadow, Self::Garden];

    #[allow(dead_code)]
    pub fn name(self) -> &'static str {
        match self {
            Self::Alps => "alpen",
            Self::Rain => "regenwald",
            Self::Meadow => "wiese",
            Self::Garden => "garten",
        }
    }

    /// Seconds before the first picture taken, and between the four.
    #[allow(dead_code)]
    pub fn times(self) -> (f32, f32) {
        match self {
            Self::Alps => (3.0, 1.3),
            Self::Rain => (3.0, 1.1),
            Self::Meadow => (3.0, 0.55),
            Self::Garden => (3.1, 0.62),
        }
    }

    fn plants(self) -> Vec<Plant> {
        match self {
            Self::Alps => alps_plants(),
            Self::Rain => rain_plants(),
            Self::Meadow => meadow_plants(),
            Self::Garden => garden_plants(),
        }
    }
    pub fn land(self) -> Land {
        let plants = self.plants();
        match self {
            Self::Alps => Land::new(2400.0, 2.4, alps_height, plants),
            Self::Rain => Land::new(128.0, 0.5, rain_height, plants),
            Self::Meadow => Land::new(512.0, 1.0, meadow_height, plants),
            Self::Garden => Land::new(64.0, 0.25, garden_height, plants),
        }
    }

    /// From where it is looked at: how high above the ground, turned, tipped, the lens.
    pub fn view(self, land: &Land, aspect: f32) -> View {
        let (at, above, turn, tip, height) = match self {
            Self::Alps => (vec2(0.0, -14.0), 9.0, 0.06, -0.06, 0.82),
            Self::Rain => (vec2(0.0, 4.0), 1.7, 0.0, 0.14, 1.0),
            Self::Meadow => (vec2(0.0, 4.0), 1.5, 0.12, -0.1, 0.85),
            Self::Garden => (vec2(0.4, -1.0), 2.7, -0.2, -0.27, 0.95),
        };
        View {
            at: vec3(at.x, land.height(at) + above, at.y),
            turned: Quat::from_rotation_y(turn) * Quat::from_rotation_x(tip),
            lens: Lens::even(height, aspect),
        }
    }

    fn shader(self) -> &'static str {
        match self {
            Self::Alps => include_str!("alps.wgsl"),
            Self::Rain => include_str!("rain.wgsl"),
            Self::Meadow => include_str!("meadow.wgsl"),
            Self::Garden => include_str!("garden.wgsl"),
        }
    }
}

// ---- the scene ------------------------------------------------------------------------------

pub struct Small {
    kind: Kind,
    land: Land,
    props: Props,
    waters: Vec<Water>,
    lanterns: Vec<(Vec3, Vec3)>,
    /// Seconds of music gone by: it stands in a pause.
    clock: f32,
    /// Metres the gusts have run.
    travel: f32,
    /// Bass, swelling and ebbing.
    bass: f32,
}

fn thing(size: Vec3, at: Vec3, colour: Vec3) -> Thing {
    let by = Affine3A::from_scale_rotation_translation(size, Quat::IDENTITY, at);
    Thing::new(by, colour)
}

/// Where the garden's lanterns hang, and their colours: two strings and a few on the ground.
fn lanterns(land: &Land) -> Vec<(Vec3, Vec3)> {
    let colours = [
        kelvin(2000.0),
        vec3(1.0, 0.22, 0.08),
        kelvin(2700.0),
        vec3(1.0, 0.45, 0.55),
    ];
    let ends = [
        (vec2(-4.5, -3.5), vec2(3.5, -7.0)),
        (vec2(-5.5, -11.0), vec2(4.5, -14.0)),
    ];
    let mut all = Vec::new();
    for (string, (from, to)) in ends.into_iter().enumerate() {
        for i in 0..7 {
            let share = (i as f32 + 0.5) / 7.0;
            let at = from.lerp(to, share);
            let sag = 0.5 * (1.0 - (2.0 * share - 1.0).powi(2));
            let high = land.height(from) + 2.7 - sag;
            all.push((vec3(at.x, high, at.y), colours[(i + string) % 4]));
        }
    }
    // The last two stand at the pond's far bank and shine up out of it.
    let low = [
        vec2(-2.2, -1.5),
        vec2(0.6, -6.6),
        vec2(-2.6, -8.0),
        vec2(2.0, -12.3),
        vec2(5.4, -11.0),
    ];
    for at in low {
        all.push((vec3(at.x, land.height(at) + 0.45, at.y), colours[0]));
    }
    all
}

fn garden(land: &Land, props: &mut Props, hung: &[(Vec3, Vec3)]) {
    let paper = hung.iter().enumerate().map(|(i, &(at, colour))| {
        let wide = 0.2 + 0.08 * hash(i as f32);
        thing(vec3(wide, wide * 1.15, wide), at, colour).glow(3.2)
    });
    props.add(0, Layer::Bare, mesh::ball(12), paper.collect());

    let wood = vec3(0.05, 0.03, 0.02);
    let posts = [(-4.5, -3.5), (3.5, -7.0), (-5.5, -11.0), (4.5, -14.0)].map(|(x, z)| {
        let foot = land.height(vec2(x, z));
        thing(vec3(0.09, 3.0, 0.09), vec3(x, foot + 1.4, z), wood)
    });
    props.add(0, Layer::Solid, mesh::block(0.01), posts.to_vec());

    let stone = vec3(0.16, 0.15, 0.14);
    let stones = (0..34).map(|i| {
        let n = i as f32;
        let a = n / 34.0 * TAU;
        let at = POND + vec2(a.cos() * 3.1, a.sin() * 2.25) * (1.0 + 0.1 * hash(n));
        let size = vec3(0.55, 0.28, 0.5) * (0.6 + 0.8 * hash(n + 0.5));
        thing(size, vec3(at.x, land.height(at), at.y), stone).rough(0.7)
    });
    props.add(0, Layer::Solid, mesh::boulder(4.0, 8), stones.collect());
}

impl Small {
    pub fn new(kind: Kind) -> Self {
        let land = kind.land();
        let mut props = Props::default();
        let mut waters = Vec::new();
        let mut hung = Vec::new();
        if kind == Kind::Garden {
            hung = lanterns(&land);
            garden(&land, &mut props, &hung);
            waters.push(Water {
                at: vec3(POND.x, -0.32, POND.y),
                half: vec2(3.6, 2.7),
            });
        }
        Self {
            kind,
            land,
            props,
            waters,
            lanterns: hung,
            clock: 0.0,
            travel: 0.0,
            bass: 0.0,
        }
    }

    fn sun(&self, sound: &Sound) -> (Sun, Vec3, Vec3, Haze) {
        let swell = sound.swell;
        let sun = |way: Vec3, colour: Vec3, beams: f32, about: Vec3, radius: f32| Sun {
            way: way.normalize(),
            colour,
            beams,
            about,
            radius,
        };
        let haze = |colour: Vec3, density: f32, height: f32| Haze {
            colour,
            density,
            height,
        };
        match self.kind {
            Kind::Alps => (
                sun(
                    vec3(0.85, 0.24, -0.35),
                    kelvin(3900.0) * (5.2 + 0.5 * swell),
                    0.12,
                    vec3(0.0, 0.0, -25.0),
                    60.0,
                ),
                vec3(0.28, 0.4, 0.66),
                vec3(0.12, 0.11, 0.09),
                // The valley lies under the pass, at -70: its mist reaches up from there.
                haze(vec3(0.62, 0.62, 0.72), 0.00035 + 0.00005 * sound.low, 45.0),
            ),
            Kind::Rain => (
                sun(
                    vec3(0.25, 0.85, -0.45),
                    kelvin(5200.0) * 7.0,
                    0.5 + 0.25 * swell + 0.1 * self.bass,
                    vec3(0.0, 0.0, -10.0),
                    26.0,
                ),
                vec3(0.12, 0.22, 0.17),
                vec3(0.05, 0.07, 0.03),
                haze(vec3(0.09, 0.17, 0.13), 0.022, 14.0),
            ),
            Kind::Meadow => (
                sun(
                    vec3(-0.55, 0.55, -0.35),
                    kelvin(4600.0) * (4.6 + 0.4 * swell),
                    0.1,
                    vec3(0.0, 0.0, -18.0),
                    35.0,
                ),
                vec3(0.42, 0.55, 0.85),
                vec3(0.2, 0.18, 0.09),
                haze(vec3(0.55, 0.65, 0.82), 0.0015, 40.0),
            ),
            Kind::Garden => (
                sun(
                    vec3(-0.4, 0.65, -0.65),
                    kelvin(9000.0) * 0.35,
                    0.0,
                    vec3(0.0, 0.0, -7.0),
                    18.0,
                ),
                vec3(0.035, 0.05, 0.11),
                vec3(0.012, 0.012, 0.02),
                haze(vec3(0.012, 0.018, 0.04), 0.012, 6.0),
            ),
        }
    }

    fn lamps(&self, sound: &Sound) -> Vec<Lamp> {
        let pulse = |i: usize| {
            let band = sound.bands[(i * 3) % 24];
            0.9 + 0.1 * band + 0.1 * sound.beat * f32::from(i % 2 == sound.count as usize % 2)
        };
        let hung = self.lanterns.iter().enumerate();
        hung.map(|(i, &(at, colour))| {
            let under = at - Vec3::Y * 0.18;
            Lamp::bulb(under, 7.0, colour * 2.4 * pulse(i)).halo(0.035)
        })
        .collect()
    }
}

impl Scene for Small {
    /// For the halos of the garden's lanterns.
    fn air(&self) -> f32 {
        if self.kind == Kind::Garden {
            REACH
        } else {
            0.0
        }
    }

    fn shader(&self) -> Cow<'static, str> {
        let shared = include_str!("common.wgsl");
        let water = if self.waters.is_empty() {
            ""
        } else {
            include_str!("pond.wgsl")
        };
        [shared, self.kind.shader(), water].join("\n").into()
    }

    fn props(&self) -> &Props {
        &self.props
    }

    fn land(&self) -> Option<&Land> {
        Some(&self.land)
    }

    fn waters(&self) -> &[Water] {
        &self.waters
    }

    fn step(&mut self, seconds: f32, sound: &Sound) -> Setting {
        let playing = (sound.level * 4.0).min(1.0);
        self.bass += (sound.low - self.bass) * (1.0 - (-seconds / 0.35).exp());
        self.clock += seconds * playing;
        self.travel += seconds * playing * (2.5 + 7.0 * self.bass);
        let (sun, sky, ground, haze) = self.sun(sound);
        let mut own = [Vec4::ZERO; OWN];
        own[0] = Vec4::new(self.clock, self.travel, self.bass, sound.high);
        own[1] = Vec4::new(sound.beat, sound.swell, sound.mid, sound.count);
        Setting {
            sun,
            sky,
            ground,
            lamps: self.lamps(sound),
            own,
            hidden: 0,
            dry: 0,
            sparks: if self.kind == Kind::Rain || self.kind == Kind::Garden {
                260
            } else {
                0
            },
            close: Vec::new(),
            exposure: 1.0,
            bloom: if self.kind == Kind::Garden { 0.5 } else { 0.25 },
            air: Air {
                haze,
                ..Default::default()
            },
        }
    }
}
