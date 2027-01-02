//! What is seen through, and what flies, has the air before it as a solid surface does.

mod common;

use std::borrow::Cow;

use common::gpu;
use klang_buehne::air::{Air, Haze, Mist};
use klang_buehne::glam::{Affine3A, Quat, Vec3, Vec4, vec3};
use klang_buehne::gpu::Gpu;
use klang_buehne::light::Sun;
use klang_buehne::mesh;
use klang_buehne::props::{Layer, Props, Thing};
use klang_buehne::quality::Quality;
use klang_buehne::scene::{Body, Cloud, OWN, Scene, Setting, Swarm};
use klang_buehne::sound::{Ear, Sound};
use klang_buehne::stage::{Now, Stage};
use klang_buehne::still::still;
use klang_buehne::view::{Lens, View};

const SIZE: [u32; 2] = [160, 120];
/// Metres from the eye to what is looked at.
const AWAY: f32 = 8.0;
/// What is looked at shines so much: well within what development can be undone.
const SHINE: f32 = 0.4;
/// Steps of a colour two pictures of the same may differ: grain.
const SAME: f32 = 2.5;
/// The air must change a surface by so many steps, or the test shows nothing.
const SEEN: f32 = 12.0;

/// What stands `AWAY` ahead.
#[derive(Clone, Copy, PartialEq)]
enum What {
    Nothing,
    Surface,
    Glass,
    /// A pane that neither shines nor covers, before a surface.
    EmptyGlass,
    Particle(Body),
    Spark,
    Cloud,
}

/// What hangs before it.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Between {
    Nothing,
    Haze,
    Mist,
}

struct Before {
    what: What,
    between: Between,
    /// What it shines.
    shine: f32,
    props: Props,
    swarms: Vec<Swarm>,
    clouds: Vec<Cloud>,
}

const CODE: &str = "
fn bend(at: vec3f, c: Corner) -> vec3f { return at; }
fn surface(p: Point) -> Stuff { return Stuff(vec3f(0.), 1., 0., vec3f(frame.own[0].x), p.normal); }
fn sheet(p: Point) -> vec4f {
    if p.stuff.y > 0. { return vec4f(0.); }
    return vec4f(vec3f(frame.own[0].x), 1.);
}
fn sky(way: vec3f) -> vec3f { return vec3f(0.); }
fn glance(way: vec3f) -> vec3f { return vec3f(0.); }
fn spark(i: u32) -> Spark {
    return Spark(frame.own[1].xyz, select(0., .5, i == 0u), vec3f(frame.own[0].x));
}
";

const GRAIN: &str = "
fn grain_born(s: u32, i: u32, birth: u32, t: Tick) -> Grain {
    return Grain(frame.own[1].xyz, 0., vec3f(0.), 1e9, vec3f(0.), 0u);
}
fn grain_moved(s: u32, i: u32, g: Grain, t: Tick) -> Grain { return g; }
fn grain_look(s: u32, i: u32, g: Grain) -> Look {
    return Look(select(0., 3., i == 0u), vec3f(frame.own[0].x), 1., 0.);
}
";

/// A black cloud, too thick to see through.
const SOOT: &str = "
fn cloud(c: u32, at: vec3f) -> Puff { return Puff(200., vec3f(0.), vec3f(0.)); }
";

/// A wide slab whose face is `away`.
fn slab(away: f32) -> Thing {
    let size = vec3(6.0, 6.0, 0.1);
    let at = vec3(0.0, 0.0, -away - size.z / 2.0);
    let by = Affine3A::from_scale_rotation_translation(size, Quat::IDENTITY, at);
    Thing::new(by, Vec3::ONE)
}

impl Before {
    fn new(what: What, between: Between) -> Self {
        let mut props = Props::default();
        let (mut swarms, mut clouds) = (Vec::new(), Vec::new());
        match what {
            What::Nothing | What::Spark => {}
            What::Surface => {
                props.add(0, Layer::Solid, mesh::block(0.0), vec![slab(AWAY)]);
            }
            What::Glass => {
                props.add(0, Layer::Sheet, mesh::block(0.0), vec![slab(AWAY)]);
            }
            What::EmptyGlass => {
                props.add(0, Layer::Solid, mesh::block(0.0), vec![slab(AWAY)]);
                let pane = vec![slab(AWAY / 2.0).glow(1.0)];
                props.add(0, Layer::Sheet, mesh::block(0.0), pane);
            }
            // `PLAIN` lets a twentieth live: enough that the first, the one seen, is whole.
            What::Particle(body) => swarms.push(Swarm { count: 400, body }),
            What::Cloud => clouds.push(Cloud {
                at: vec3(0.0, 0.0, -AWAY - 1.0),
                half: vec3(3.0, 3.0, 1.0),
            }),
        }
        Self {
            what,
            between,
            shine: SHINE,
            props,
            swarms,
            clouds,
        }
    }
}

impl Scene for Before {
    fn shader(&self) -> Cow<'static, str> {
        let mut code = CODE.to_string();
        if !self.swarms.is_empty() {
            code.push_str(GRAIN);
        }
        if !self.clouds.is_empty() {
            code.push_str(SOOT);
        }
        code.into()
    }

    fn props(&self) -> &Props {
        &self.props
    }

    fn swarms(&self) -> &[Swarm] {
        &self.swarms
    }

    fn clouds(&self) -> &[Cloud] {
        &self.clouds
    }

    fn air(&self) -> f32 {
        if self.between == Between::Mist {
            30.0
        } else {
            0.0
        }
    }

    fn step(&mut self, _: f32, _: &Sound) -> Setting {
        let mut own = [Vec4::ZERO; OWN];
        own[0].x = self.shine;
        own[1] = vec3(0.0, 0.0, -AWAY).extend(0.0);
        let mut air = Air::default();
        if self.between == Between::Haze {
            air.haze = Haze {
                colour: Vec3::splat(0.1),
                density: 0.1,
                height: 1000.0,
            };
        }
        if self.between == Between::Mist {
            air.mists = vec![Mist {
                low: -20.0,
                high: 20.0,
                density: 0.1,
                billow: 3.0,
                colour: Vec3::ONE,
                ..Mist::default()
            }];
        }
        Setting {
            sun: Sun {
                way: Vec3::Y,
                colour: Vec3::ZERO,
                beams: 0.0,
                about: Vec3::ZERO,
                radius: 10.0,
            },
            sky: Vec3::splat(0.3),
            ground: Vec3::splat(0.3),
            lamps: Vec::new(),
            own,
            hidden: 0,
            dry: 0,
            // `PLAIN` draws a tenth of them: the one that is seen stays.
            sparks: u32::from(self.what == What::Spark) * 100,
            close: Vec::new(),
            exposure: 1.0,
            bloom: 0.0,
            air,
        }
    }
}

/// The light at the middle of the picture, in steps of a colour.
fn seen(gpu: &Gpu, mut scene: Before, quality: Quality) -> f32 {
    let mut stage = Stage::new(gpu, &scene, quality).unwrap_or_else(|why| panic!("{why}"));
    let sound = Ear::default().sound;
    let view = View {
        at: Vec3::ZERO,
        turned: Quat::IDENTITY,
        lens: Lens::even(1.0, SIZE[0] as f32 / SIZE[1] as f32),
    };
    let setting = scene.step(0.0, &sound);
    let now = Now {
        props: &scene.props,
        setting: &setting,
        sound: &sound,
        time: 0.0,
    };
    let picture = still(gpu, &mut stage, &[view], SIZE, &now)
        .expect("a picture")
        .remove(0);
    let middle = (0..6).flat_map(|x| (0..6).map(move |y| (x, y)));
    let sum: f32 = middle
        .map(|(x, y)| {
            let at = ((SIZE[1] / 2 + y - 3) * SIZE[0] + SIZE[0] / 2 + x - 3) as usize * 4;
            f32::from(picture[at + 1])
        })
        .sum();
    sum / 36.0
}

/// The light as it was before development (`developed` in `after.wgsl`, at the middle).
fn linear(step: f32) -> f32 {
    let srgb = step / 255.0;
    let c = if srgb <= 0.04045 {
        srgb / 12.92
    } else {
        ((srgb + 0.055) / 1.055).powf(2.4)
    };
    // c = x (2.51 x + 0.03) / (x (2.43 x + 0.59) + 0.14), solved for x.
    let (a, b, d) = (2.43 * c - 2.51, 0.59 * c - 0.03, 0.14 * c);
    (-b - (b * b - 4.0 * a * d).sqrt()) / (2.0 * a)
}

const AIRS: [Between; 2] = [Between::Haze, Between::Mist];
const TIERS: [Quality; 2] = [Quality::HIGH, Quality::PLAIN];

/// Looks at `what` and at a surface shining the same, through the same air.
fn as_a_surface(what: What, shine: f32) {
    let Some(gpu) = gpu() else { return };
    for (between, quality) in AIRS.iter().flat_map(|a| TIERS.map(|q| (*a, q))) {
        let look = |what, between, shine| {
            let mut scene = Before::new(what, between);
            scene.shine = shine;
            seen(&gpu, scene, quality)
        };
        let clear = look(What::Surface, Between::Nothing, shine);
        let wanted = look(What::Surface, between, shine);
        let got = look(what, between, shine);
        assert!(
            (clear - wanted).abs() > SEEN,
            "{between:?}: the air shows not: {clear} and {wanted}"
        );
        assert!(
            (got - wanted).abs() <= SAME,
            "{between:?}, {quality:?}: {got}, a surface {wanted}"
        );
    }
}

#[test]
fn covering_glass_is_as_a_surface() {
    as_a_surface(What::Glass, SHINE);
}

#[test]
fn a_solid_particle_is_as_a_surface() {
    as_a_surface(What::Particle(Body::Solid), SHINE);
}

#[test]
fn a_black_cloud_is_as_a_black_surface() {
    let Some(gpu) = gpu() else { return };
    for (between, quality) in AIRS.iter().flat_map(|a| TIERS.map(|q| (*a, q))) {
        let look = |what, between| {
            let mut scene = Before::new(what, between);
            scene.shine = 0.0;
            seen(&gpu, scene, quality)
        };
        let clear = look(What::Surface, Between::Nothing);
        let wanted = look(What::Surface, between);
        let got = look(What::Cloud, between);
        assert!(
            wanted - clear > SEEN,
            "{between:?}: the air shows not: {clear} and {wanted}"
        );
        assert!(
            (got - wanted).abs() <= SAME,
            "{between:?}, {quality:?}: {got}, a surface {wanted}"
        );
    }
}

/// The air takes the same share of added light as of a surface's.
fn dimmed_as_a_surface(what: What) {
    let Some(gpu) = gpu() else { return };
    for (between, quality) in AIRS.iter().flat_map(|a| TIERS.map(|q| (*a, q))) {
        let look = |what, between, shine| {
            let mut scene = Before::new(what, between);
            scene.shine = shine;
            linear(seen(&gpu, scene, quality))
        };
        let lit = look(What::Surface, between, SHINE) - look(What::Surface, between, 0.0);
        let clear = look(What::Surface, Between::Nothing, SHINE)
            - look(What::Surface, Between::Nothing, 0.0);
        let wanted = lit / clear;
        let added = look(what, between, SHINE) - look(What::Nothing, between, 0.0);
        let bare = look(what, Between::Nothing, SHINE) - look(What::Nothing, Between::Nothing, 0.0);
        let got = added / bare;
        assert!(wanted < 0.7, "{between:?}: the air takes nothing: {wanted}");
        assert!(
            (got - wanted).abs() < 0.08,
            "{between:?}, {quality:?}: {got} is left, of a surface {wanted}"
        );
    }
}

#[test]
fn a_spark_is_dimmed_as_a_surface_is() {
    dimmed_as_a_surface(What::Spark);
}

#[test]
fn a_swarm_s_light_is_dimmed_as_a_surface_is() {
    dimmed_as_a_surface(What::Particle(Body::Light));
}

#[test]
fn empty_glass_changes_nothing() {
    let Some(gpu) = gpu() else { return };
    for (between, quality) in AIRS.iter().flat_map(|a| TIERS.map(|q| (*a, q))) {
        let look = |what| seen(&gpu, Before::new(what, between), quality);
        let (bare, paned) = (look(What::Surface), look(What::EmptyGlass));
        assert!(
            (bare - paned).abs() <= SAME,
            "{between:?}, {quality:?}: {paned}, without {bare}"
        );
    }
}
