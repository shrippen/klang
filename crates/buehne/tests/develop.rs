//! What the screen shows for the light of a scene: the development (`after.wgsl`).

mod common;

use std::borrow::Cow;

use common::develop::shown;
use common::gpu;
use klang_buehne::glam::{Vec3, Vec4, vec3};
use klang_buehne::gpu::Gpu;
use klang_buehne::light::{Fog, Sun};
use klang_buehne::props::Props;
use klang_buehne::quality::Quality;
use klang_buehne::scene::{OWN, Scene, Setting};
use klang_buehne::sound::{Ear, Sound};
use klang_buehne::stage::{Now, Stage};
use klang_buehne::still::still;
use klang_buehne::view::{Lens, View};

const SIZE: [u32; 2] = [64, 64];
/// Levels of grain and rounding.
const WITHIN: f32 = 2.5;

/// Nothing but a sky of one light.
struct Glare {
    light: Vec3,
    /// Multiplies the light just before development: the way for what is no number to
    /// reach it (the sky itself is clamped on its way).
    exposure: f32,
    props: Props,
}

impl Scene for Glare {
    fn shader(&self) -> Cow<'static, str> {
        "
        fn bend(at: vec3f, c: Corner) -> vec3f { return at; }
        fn surface(p: Point) -> Stuff { return Stuff(vec3f(0.), 1., 0., vec3f(0.), p.normal); }
        fn sheet(p: Point) -> vec4f { return vec4f(0.); }
        fn sky(way: vec3f) -> vec3f { return frame.own[0].xyz; }
        fn glance(way: vec3f) -> vec3f { return vec3f(0.); }
        fn spark(i: u32) -> Spark { return Spark(vec3f(0.), 0., vec3f(0.)); }
        "
        .into()
    }

    fn props(&self) -> &Props {
        &self.props
    }

    fn step(&mut self, _: f32, _: &Sound) -> Setting {
        let mut own = [Vec4::ZERO; OWN];
        own[0] = self.light.extend(0.0);
        Setting {
            sun: Sun {
                way: Vec3::Y,
                colour: Vec3::ZERO,
                beams: 0.0,
                about: Vec3::ZERO,
                radius: 10.0,
            },
            sky: Vec3::ZERO,
            ground: Vec3::ZERO,
            fog: Fog {
                colour: Vec3::ZERO,
                density: 0.0,
                height: 10.0,
            },
            lamps: Vec::new(),
            own,
            hidden: 0,
            dry: 0,
            sparks: 0,
            close: Vec::new(),
            exposure: self.exposure,
            bloom: 0.0,
            air: Default::default(),
        }
    }
}

/// The middle of the picture of a scene that shines `light` everywhere.
fn seen(gpu: &Gpu, light: Vec3, exposure: f32) -> [f32; 3] {
    let mut scene = Glare {
        light,
        exposure,
        props: Props::default(),
    };
    let mut stage = Stage::new(gpu, &scene, Quality::HIGH).unwrap_or_else(|why| panic!("{why}"));
    let sound = Ear::default().sound;
    let setting = scene.step(0.0, &sound);
    let now = Now {
        props: scene.props(),
        setting: &setting,
        sound: &sound,
        time: 0.0,
    };
    let view = View {
        at: Vec3::ZERO,
        turned: Default::default(),
        lens: Lens::even(1.0, 1.0),
    };
    let pictures = still(gpu, &mut stage, &[view], SIZE, &now).expect("a picture");
    let middle = ((SIZE[1] / 2 * SIZE[0] + SIZE[0] / 2) * 4) as usize;
    [0, 1, 2].map(|c| f32::from(pictures[0][middle + c]))
}

#[track_caller]
fn assert_shows(gpu: &Gpu, light: Vec3, exposure: f32, want: [f32; 3]) {
    let got = seen(gpu, light, exposure);
    let off = got.iter().zip(want).map(|(g, w)| (g - w).abs());
    assert!(
        off.fold(0.0, f32::max) <= WITHIN,
        "{light} times {exposure}: {got:?}, not {want:?}"
    );
}

#[test]
fn light_is_developed_by_the_agx_curve() {
    let Some(gpu) = gpu() else { return };
    let lights = [
        Vec3::ZERO,
        Vec3::splat(0.18),
        Vec3::ONE,
        Vec3::splat(16.0),
        vec3(4.0, 0.0, 0.0),
        vec3(0.0, 4.0, 0.0),
        vec3(0.0, 0.0, 4.0),
        vec3(0.6, 0.2, 0.05),
    ];
    for light in lights {
        assert_shows(&gpu, light, 1.0, shown(light));
    }
}

/// A bright coloured light runs out to white: its weaker parts come up, and its colour
/// does not turn into another.
#[test]
fn bright_colour_runs_out_to_white() {
    let Some(gpu) = gpu() else { return };
    let colour = vec3(1.0, 0.25, 0.02);
    let mut spread = f32::INFINITY;
    for much in [1.0, 4.0, 16.0, 64.0, 256.0] {
        let got = seen(&gpu, colour * much, 1.0);
        let [r, g, b] = got;
        assert!(
            r + WITHIN >= g && g + WITHIN >= b,
            "{much}: the hue turned, {got:?}"
        );

        let apart = r - b;
        assert!(
            apart < spread + WITHIN,
            "{much}: {got:?} is not nearer to white"
        );
        spread = apart;
    }
    assert!(spread < 40.0, "the brightest is still coloured: {spread}");
}

#[test]
fn light_that_is_no_light_shows_as_black() {
    let Some(gpu) = gpu() else { return };
    let black = shown(Vec3::ZERO);
    assert_shows(&gpu, Vec3::ONE, f32::NAN, black);
    assert_shows(&gpu, Vec3::ONE, -3.0, black);

    // Without end, each channel apart: none of it (0 times it) is no number, less than
    // none is black, and the rest is as bright as a picture holds.
    let brightest = shown(vec3(0.0, f32::from(u16::MAX), 0.0));
    assert_shows(&gpu, vec3(0.0, 1.0, -1.0), f32::INFINITY, brightest);
}
