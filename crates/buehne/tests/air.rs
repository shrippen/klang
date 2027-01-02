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
use klang_buehne::gpu::Gpu;
use klang_buehne::grain::Grain;
use klang_buehne::land::Land;
use klang_buehne::props::Props;
use klang_buehne::quality::Quality;
use klang_buehne::scene::{Scene, Setting};
use klang_buehne::sound::{Ear, Sound};
use klang_buehne::stage::{Change, Now, Stage, Way};
use klang_buehne::still::{still, still_changing};
use klang_buehne::view::{Lens, View};

const SIZE: [u32; 2] = [160, 120];
/// Metres the air reaches.
const REACH: f32 = 400.0;
/// The uniform that says how misty it is (x) and what the clouds leave of the sun (y).
const MISTY: usize = 4;

/// No cloud anywhere: ground further towards the sun has none of its shadow.
const NOWHERE: f32 = 1e9;

/// A map of one tone all over.
const EVEN: [Grain; 1] = [Grain {
    pattern: |_| [0.5, 0.8],
    deep: 0.0,
}];

/// A field with even mist over it, whose sky is seen through it.
struct Misty {
    field: Field,
    mist: f32,
    clouds: f32,
    /// Where the ground lies in a cloud's shadow: further towards the sun than this.
    shaded_from: f32,
    /// How much the ground glows with its grain's tone.
    tone: f32,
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
        let code = code.replace(
            "frame.own[2].rgb",
            "frame.own[4].z * grained(0u, vec2f(.5), vec2f(0.), vec2f(0.)).zzz",
        );
        let air = "
            fn breath(at: vec3f, high: f32) -> Breath { return Breath(frame.own[4].x, vec3f(0.)); }
            fn overhead(at: vec3f) -> f32 {
                if at.x > frame.own[4].w { return 0.; }
                return frame.own[4].y;
            }";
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

    fn grains(&self) -> &[Grain] {
        &EVEN
    }

    fn step(&mut self, seconds: f32, sound: &Sound) -> Setting {
        let mut setting = self.field.step(seconds, sound);
        setting.own[MISTY] = Vec4::new(self.mist, self.clouds, self.tone, self.shaded_from);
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
        shaded_from: NOWHERE,
        tone: 0.0,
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

/// The sun stands low on the right: what shades the ground far to the left shades the mist
/// high up much further right.
#[test]
fn a_cloud_s_shadow_comes_down_slanted() {
    let mut scene = misty();
    // All the ground in view is shaded; the air above it is not.
    scene.shaded_from = -100.0;
    let Some(pictures) = seen(&mut scene, Quality::HIGH, &[along()]) else {
        return;
    };
    let high_up = bright(&pictures[0], 0.7);
    assert!(high_up > 0.005, "a wall of shadow: {high_up}");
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

/// The sky at the top of the picture does not mix with the air at its bottom.
#[test]
fn the_air_at_the_top_is_not_that_of_the_bottom() {
    let mut scene = misty();
    let down = View {
        turned: Quat::from_rotation_x(-0.45),
        ..along()
    };
    let Some(pictures) = seen(&mut scene, Quality::HIGH, &[down]) else {
        return;
    };
    let row = |y: u32| -> f32 {
        let spots = (0..SIZE[0]).map(|x| ((y * SIZE[0] + x) * 4) as usize);
        let all = spots.map(|i| luminance(&pictures[0][i..i + 4]));
        all.sum::<f32>() / SIZE[0] as f32
    };
    let (top, under) = (row(0), row(2));
    assert!(
        (top - under).abs() < under * 0.05,
        "top {top}, under it {under}"
    );
}

#[test]
fn a_change_of_quality_cuts_the_air_anew() {
    let Some(gpu) = gpu() else {
        return;
    };
    let mut scene = misty();
    let sound = Ear::default().sound;
    let setting = scene.step(0.0, &sound);
    let now = Now {
        props: scene.props(),
        setting: &setting,
        sound: &sound,
        time: 0.0,
    };
    for (from, to) in [
        (Quality::MIDDLE, Quality::LOW),
        (Quality::LOW, Quality::MIDDLE),
    ] {
        let draw =
            |stage: &mut Stage| still(&gpu, stage, &[along()], SIZE, &now).expect("a picture");
        let mut changed = Stage::new(&gpu, &scene, from).expect("a stage");
        draw(&mut changed);
        changed.refine(&gpu, to);
        let mut fresh = Stage::new(&gpu, &scene, to).expect("a stage");
        let (a, b) = (draw(&mut changed), draw(&mut fresh));
        let off = a[0].iter().zip(&b[0]).filter(|(a, b)| a != b).count();
        assert_eq!(off, 0, "bytes differ from a fresh picture");
    }
}

/// One still picture of `scene` from `along`.
fn taken(gpu: &Gpu, stage: &mut Stage, scene: &mut dyn Scene) -> Vec<u8> {
    let sound = Ear::default().sound;
    let setting = scene.step(0.0, &sound);
    let now = Now {
        props: scene.props(),
        setting: &setting,
        sound: &sound,
        time: 0.0,
    };
    still(gpu, stage, &[along()], SIZE, &now)
        .expect("a picture")
        .remove(0)
}

fn change(gpu: &Gpu, stage: &mut Stage, to: &dyn Scene, seconds: f32) {
    let loaded = stage.loader(gpu).load(to).expect("the scene");
    let how = Change {
        way: Way::Fade,
        seconds,
    };
    stage.change(gpu, loaded, how);
}

#[test]
fn a_scene_changed_to_brings_its_air_and_grain() {
    let Some(gpu) = gpu() else {
        return;
    };
    let mut clear = misty().field;
    let mut grainy = misty();
    grainy.tone = 0.2;
    let mut changed = Stage::new(&gpu, &clear, Quality::HIGH).expect("a stage");
    taken(&gpu, &mut changed, &mut clear);
    change(&gpu, &mut changed, &grainy, 0.0);
    let mut fresh = Stage::new(&gpu, &grainy, Quality::HIGH).expect("a stage");

    let a = taken(&gpu, &mut changed, &mut grainy);
    let b = taken(&gpu, &mut fresh, &mut grainy);
    let off = a.iter().zip(&b).filter(|(a, b)| a != b).count();
    assert_eq!(off, 0, "bytes differ from a fresh picture");
}

/// While it leaves, the old scene keeps what is its own.
#[test]
fn a_scene_being_left_keeps_its_air_and_grain() {
    let Some(gpu) = gpu() else {
        return;
    };
    let mut clear = misty().field;
    let mut grainy = misty();
    grainy.tone = 0.2;
    let mut stage = Stage::new(&gpu, &grainy, Quality::HIGH).expect("a stage");
    let before = taken(&gpu, &mut stage, &mut grainy);
    change(&gpu, &mut stage, &clear, 1000.0);

    let sound = Ear::default().sound;
    let (new, old) = (clear.step(0.0, &sound), grainy.step(0.0, &sound));
    let now = Now {
        props: clear.props(),
        setting: &new,
        sound: &sound,
        time: 0.0,
    };
    let then = Now {
        props: grainy.props(),
        setting: &old,
        sound: &sound,
        time: 0.0,
    };
    let first = still_changing(&gpu, &mut stage, &[along()], SIZE, &now, &then);
    let first = first.expect("a picture").remove(0);
    let off = first
        .iter()
        .zip(&before)
        .filter(|(a, b)| a.abs_diff(**b) > 12);
    assert_eq!(off.count(), 0, "the old scene looks another");
}
