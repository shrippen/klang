//! Sifted groups (`Props::sift`): what an eye cannot see is left out, and the picture is the
//! same. Runs on any Vulkan driver (`common::gpu`).

mod common;

use std::borrow::Cow;

use common::{gpu, gpu_metered};
use klang_buehne::glam::{Affine3A, Quat, Vec3, Vec4, vec3};
use klang_buehne::gpu::Gpu;
use klang_buehne::light::{Fog, Sun};
use klang_buehne::mesh;
use klang_buehne::props::{Layer, Props, Thing};
use klang_buehne::quality::Quality;
use klang_buehne::scene::{OWN, Scene, Setting};
use klang_buehne::sound::{Ear, Sound};
use klang_buehne::stage::{Now, Stage};
use klang_buehne::still::still;
use klang_buehne::view::{Lens, View};

const SIZE: [u32; 2] = [200, 100];

/// Blocks in a wide field, before and behind the eye and far to its sides. `bend` moves
/// each a metre up: they are seen where it puts them, not where they are made.
struct Field(Props);

impl Field {
    fn new(sifted: bool) -> Self {
        let mut props = Props::default();
        let things = (0..2000)
            .map(|i| {
                let (x, z) = ((i % 50) as f32 * 3.0 - 73.0, (i / 50) as f32 * 1.5 - 40.0);
                let size = Vec3::splat(0.4 + (i % 3) as f32 * 0.3);
                let by = Affine3A::from_scale_rotation_translation(
                    size,
                    Quat::from_rotation_y(i as f32),
                    vec3(x, -2.5, z),
                );
                Thing::new(by, vec3(0.9, 0.5, 0.2))
            })
            .collect();
        let group = props.add(0, Layer::Solid, mesh::block(0.05), things);
        if sifted {
            props.sift(group);
        }
        Self(props)
    }
}

impl Scene for Field {
    fn shader(&self) -> Cow<'static, str> {
        "
        fn bend(at: vec3f, c: Corner) -> vec3f { return at + vec3f(0., 1., 0.); }
        fn surface(p: Point) -> Stuff {
            return Stuff(p.tint.rgb, .8, 0., p.tint.rgb * .5, p.normal);
        }
        fn sheet(p: Point) -> vec4f { return vec4f(0.); }
        fn sky(way: vec3f) -> vec3f { return vec3f(0.); }
        fn glance(way: vec3f) -> vec3f { return vec3f(0.); }
        fn spark(i: u32) -> Spark { return Spark(vec3f(0.), 0., vec3f(0.)); }
        "
        .into()
    }

    fn props(&self) -> &Props {
        &self.0
    }

    fn step(&mut self, _: f32, _: &Sound) -> Setting {
        Setting {
            sun: Sun {
                way: vec3(0.3, 1.0, 0.2).normalize(),
                colour: Vec3::ONE,
                beams: 0.0,
                about: vec3(0.0, 0.0, -10.0),
                radius: 30.0,
            },
            sky: Vec3::splat(0.2),
            ground: Vec3::splat(0.1),
            fog: Fog {
                colour: Vec3::ZERO,
                density: 0.0,
                height: 10.0,
            },
            lamps: Vec::new(),
            own: [Vec4::ZERO; OWN],
            hidden: 0,
            dry: 0,
            sparks: 0,
            close: Vec::new(),
            exposure: 1.0,
            bloom: 0.0,
        }
    }
}

/// The picture of each view, and the runs of the corners' shader.
fn shoot(gpu: &Gpu, sifted: bool, views: &[View]) -> Vec<Vec<u8>> {
    let mut field = Field::new(sifted);
    let mut stage = Stage::new(gpu, &field, Quality::HIGH).unwrap_or_else(|why| panic!("{why}"));
    let sound = Ear::default().sound;
    let setting = field.step(0.0, &sound);
    let now = Now {
        props: field.props(),
        setting: &setting,
        sound: &sound,
        time: 0.0,
    };
    // Twice: what was kept the first time is not left over.
    still(gpu, &mut stage, views, SIZE, &now).expect("a picture");
    still(gpu, &mut stage, views, SIZE, &now).expect("a picture")
}

fn look(turn: f32) -> View {
    View {
        at: Vec3::ZERO,
        turned: Quat::from_rotation_y(turn) * Quat::from_rotation_x(-0.2),
        lens: Lens::even(0.9, SIZE[0] as f32 / SIZE[1] as f32),
    }
}

#[test]
fn a_sifted_group_looks_the_same_from_any_side() {
    let Some(gpu) = gpu() else { return };
    for turn in [0.0, 1.2, 2.9, -1.9] {
        let (all, kept) = (
            shoot(&gpu, false, &[look(turn)]),
            shoot(&gpu, true, &[look(turn)]),
        );
        let off = all[0]
            .iter()
            .zip(&kept[0])
            .filter(|(a, b)| a.abs_diff(**b) > 2)
            .count();
        assert!(off == 0, "turned {turn}: {off} values differ");
        assert!(all[0].iter().step_by(4).any(|&r| r > 40), "nothing seen");
    }
}

/// Each eye keeps its own: two that look apart miss nothing.
#[test]
fn each_eye_keeps_what_it_sees() {
    let Some(gpu) = gpu() else { return };
    let views = [look(1.2), look(-1.2)];
    let (all, kept) = (shoot(&gpu, false, &views), shoot(&gpu, true, &views));
    for (eye, (a, b)) in all.iter().zip(&kept).enumerate() {
        let off = a.iter().zip(b).filter(|(a, b)| a.abs_diff(**b) > 2).count();
        assert!(off == 0, "eye {eye}: {off} values differ");
    }
}

/// The card works fewer corners: without the counts of runs there is nothing to compare.
#[test]
fn what_is_left_out_costs_no_corners() {
    let Some(gpu) = gpu_metered() else { return };
    let runs = |sifted| {
        let mut field = Field::new(sifted);
        let mut stage = Stage::new(&gpu, &field, Quality::HIGH).expect("a scene");
        stage.meter(&gpu);
        let sound = Ear::default().sound;
        let setting = field.step(0.0, &sound);
        let now = Now {
            props: field.props(),
            setting: &setting,
            sound: &sound,
            time: 0.0,
        };
        still(&gpu, &mut stage, &[look(0.0)], SIZE, &now).expect("a picture");
        stage.spent(&gpu).runs.map(|[vertex, _]| vertex)
    };
    let (Some(all), Some(kept)) = (runs(false), runs(true)) else {
        return;
    };
    assert!(kept * 2 < all, "{kept} corners of {all}");
}
