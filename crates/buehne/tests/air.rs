//! The air over a land (`Scene::air`): the sun lights it past ridges and clouds.

mod common;
// The land tests use all of it.
#[allow(dead_code)]
#[path = "land/field.rs"]
mod field;

use std::borrow::Cow;

use common::{gpu, luminance};
use field::Field;
use klang_buehne::glam::{Quat, Vec2, Vec3, Vec4, vec3};
use klang_buehne::land::Land;
use klang_buehne::props::Props;
use klang_buehne::quality::Quality;
use klang_buehne::scene::{Scene, Setting};
use klang_buehne::sound::{Ear, Sound};
use klang_buehne::stage::{Now, Stage};
use klang_buehne::still::still;
use klang_buehne::view::{Lens, View};

const SIZE: [u32; 2] = [160, 120];
/// Metres the air reaches.
const REACH: f32 = 400.0;
/// The uniform that says how misty it is (x) and what the clouds leave of the sun (y).
const MISTY: usize = 4;

/// A field with even mist over it, whose sky is seen through it.
struct Misty {
    field: Field,
    mist: f32,
    clouds: f32,
}

/// A ridge of 30 m along z, steep to both sides.
fn ridge(at: Vec2) -> f32 {
    (30.0 - at.x.abs() * 3.0).max(0.0)
}

impl Scene for Misty {
    fn shader(&self) -> Cow<'static, str> {
        // Black ground: what is seen is the air's.
        let code = self
            .field
            .shader()
            .replace("vec3f(.25, .2, .15)", "vec3f(0.)");
        let code = code.replace("frame.own[2].rgb", "airlight(s.at).rgb");
        let code = code.replace(
            "return frame.own[1].rgb;",
            "let a = airlight(frame.at + way * 400.); return frame.own[1].rgb * a.w + a.rgb;",
        );
        let air = "
            fn breath(at: vec3f, high: f32) -> Breath { return Breath(frame.own[4].x, vec3f(0.)); }
            fn overhead(at: vec3f) -> f32 { return frame.own[4].y; }";
        (code + air).into()
    }

    fn props(&self) -> &Props {
        self.field.props()
    }

    fn land(&self) -> Option<&Land> {
        self.field.land()
    }

    fn air(&self) -> f32 {
        REACH
    }

    fn step(&mut self, seconds: f32, sound: &Sound) -> Setting {
        let mut setting = self.field.step(seconds, sound);
        setting.own[MISTY] = Vec4::new(self.mist, self.clouds, 0.0, 0.0);
        setting
    }
}

/// Mist under a low sun from the right, behind a black sky.
fn misty() -> Misty {
    let mut field = Field::new(Land::new(256.0, 1.0, ridge, Vec::new()));
    field.sun = (vec3(1.0, 0.2, 0.0).normalize(), 6.0);
    field.ambient = 0.0;
    field.sky = Vec3::ZERO;
    Misty {
        field,
        mist: 0.01,
        clouds: 1.0,
    }
}

/// From over the end of the ridge, along it: half the picture on each side.
fn along() -> View {
    View {
        at: vec3(0.0, 34.0, 60.0),
        turned: Quat::from_rotation_x(-0.25),
        lens: Lens::even(1.0, SIZE[0] as f32 / SIZE[1] as f32),
    }
}

/// How bright the picture is around `x` (0..1 from left to right), at the horizon.
fn bright(picture: &[u8], x: f32) -> f32 {
    let middle = (x * SIZE[0] as f32) as u32;
    let rows = SIZE[1] / 2..SIZE[1] / 2 + 8;
    let spots = rows.flat_map(|y| (middle - 4..middle + 4).map(move |x| (x, y)));
    let all = spots.map(|(x, y)| {
        let i = ((y * SIZE[0] + x) * 4) as usize;
        luminance(&picture[i..i + 4])
    });
    all.sum::<f32>() / 64.0
}

fn seen(scene: &mut Misty, quality: Quality, views: &[View]) -> Option<Vec<Vec<u8>>> {
    let gpu = gpu()?;
    let mut stage = Stage::new(&gpu, scene, quality).unwrap_or_else(|why| panic!("{why}"));
    let sound = Ear::default().sound;
    let setting = scene.step(0.0, &sound);
    let now = Now {
        props: scene.props(),
        setting: &setting,
        sound: &sound,
        time: 0.0,
    };
    Some(still(&gpu, &mut stage, views, SIZE, &now).expect("a picture"))
}

#[test]
fn a_ridge_throws_its_shadow_into_the_mist() {
    for quality in [Quality::HIGH, Quality::LOW] {
        let Some(pictures) = seen(&mut misty(), quality, &[along()]) else {
            return;
        };
        let (behind, before) = (bright(&pictures[0], 0.3), bright(&pictures[0], 0.7));
        assert!(before > 0.02, "no light in the mist: {before}");
        assert!(behind < before * 0.8, "behind {behind}, before {before}");
    }
}

#[test]
fn clouds_take_the_sun_from_the_mist() {
    let mut scene = misty();
    scene.clouds = 0.0;
    let Some(pictures) = seen(&mut scene, Quality::HIGH, &[along()]) else {
        return;
    };
    let left = bright(&pictures[0], 0.7);
    assert!(left < 0.002, "light without a sun: {left}");
}

#[test]
fn mist_hides_what_is_behind_it() {
    let sky = |mist: f32| {
        let mut scene = misty();
        scene.field.sun.1 = 0.0;
        scene.field.sky = Vec3::splat(0.6);
        scene.mist = mist;
        let up = View {
            turned: Quat::from_rotation_x(0.6),
            ..along()
        };
        seen(&mut scene, Quality::HIGH, &[up]).map(|p| bright(&p[0], 0.5))
    };
    let (Some(clear), Some(thick)) = (sky(0.0), sky(0.02)) else {
        return;
    };
    assert!(clear > 0.1 && thick < clear * 0.05, "{clear}, {thick}");
}

#[test]
fn both_eyes_see_the_same_air() {
    let views = along().pair(0.064);
    let Some(pictures) = seen(&mut misty(), Quality::HIGH, &views) else {
        return;
    };
    for x in [0.1, 0.3, 0.7, 0.9] {
        let (left, right) = (bright(&pictures[0], x), bright(&pictures[1], x));
        assert!(
            (left - right).abs() < 0.03 * left.max(0.02),
            "{left}, {right}"
        );
    }
}
