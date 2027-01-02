//! One stage, one scene after the other: what is seen on the way, and what is left after it.

mod common;

use std::borrow::Cow;

use common::{FRAME, MOST, gpu, luminance, worst_swing};
use klang_buehne::glam::{Affine3A, Quat, Vec3, Vec4, vec3};
use klang_buehne::gpu::Gpu;
use klang_buehne::light::{Fog, Sun};
use klang_buehne::mesh;
use klang_buehne::props::{Layer, Props, Thing};
use klang_buehne::quality::Quality;
use klang_buehne::scene::{OWN, Scene, Setting};
use klang_buehne::sound::{Ear, Sound};
use klang_buehne::stage::{Change, Now, Stage, Way};
use klang_buehne::still::{still, still_changing};
use klang_buehne::view::{Lens, View};

const SIZE: [u32; 2] = [96, 72];
const TIERS: [Quality; 4] = [Quality::HIGH, Quality::MIDDLE, Quality::LOW, Quality::PLAIN];
/// Frames of a change of `SECOND`.
const FRAMES: usize = 60;
/// How far one frame on may be off: the grain is another, and a one-second fade steps up
/// to 13 levels where the curve is steep (AgX, near its end).
const NEAR: u8 = 14;
const SECOND: Change = Change {
    way: Way::Fade,
    seconds: 1.0,
};

/// A sky of one colour and a block in front of it.
struct Room {
    sky: Vec3,
    /// How fast the sky brightens: what tells a scene that runs from one that stands.
    grows: f32,
    age: f32,
    props: Props,
}

impl Room {
    fn new(sky: Vec3, at: f32) -> Self {
        let by = Affine3A::from_scale_rotation_translation(
            Vec3::splat(1.2),
            Quat::from_rotation_y(0.5),
            vec3(at, 0.0, -4.0),
        );
        let mut props = Props::default();
        let things = vec![Thing::new(by, Vec3::splat(0.5))];
        props.add(0, Layer::Solid, mesh::block(0.05), things);
        Self {
            sky,
            grows: 0.0,
            age: 0.0,
            props,
        }
    }

    fn red() -> Self {
        Self::new(vec3(0.25, 0.03, 0.02), -0.9)
    }

    fn blue() -> Self {
        Self::new(vec3(0.04, 0.12, 0.45), 0.9)
    }

    fn green() -> Self {
        Self::new(vec3(0.02, 0.2, 0.05), 0.0)
    }
}

impl Scene for Room {
    fn shader(&self) -> Cow<'static, str> {
        "
        fn bend(at: vec3f, c: Corner) -> vec3f { return at; }
        fn surface(p: Point) -> Stuff { return Stuff(p.tint.rgb, .8, 0., vec3f(0.), p.normal); }
        fn sheet(p: Point) -> vec4f { return vec4f(0.); }
        fn sky(way: vec3f) -> vec3f { return frame.own[0].rgb; }
        fn glance(way: vec3f) -> vec3f { return sky(way); }
        fn spark(i: u32) -> Spark { return Spark(vec3f(0.), 0., vec3f(0.)); }
        "
        .into()
    }

    fn props(&self) -> &Props {
        &self.props
    }

    fn step(&mut self, seconds: f32, _: &Sound) -> Setting {
        self.age += seconds;
        let mut own = [Vec4::ZERO; OWN];
        own[0] = (self.sky * (1.0 + self.grows * self.age)).extend(0.0);
        Setting {
            sun: Sun {
                way: vec3(0.3, 0.8, 0.5),
                colour: Vec3::splat(1.0),
                beams: 0.0,
                about: vec3(0.0, 0.0, -4.0),
                radius: 6.0,
            },
            sky: Vec3::splat(0.2),
            ground: Vec3::splat(0.1),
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
            exposure: 1.0,
            bloom: 0.0,
            air: Default::default(),
        }
    }
}

fn eye() -> View {
    View {
        at: Vec3::ZERO,
        turned: Quat::IDENTITY,
        lens: Lens::even(0.9, SIZE[0] as f32 / SIZE[1] as f32),
    }
}

/// A stage and the clock of what it shows.
struct Run {
    gpu: Gpu,
    stage: Stage,
    frame: usize,
    views: Vec<View>,
    size: [u32; 2],
}

impl Run {
    fn new(scene: &Room, quality: Quality) -> Option<Self> {
        let gpu = gpu()?;
        let stage = Stage::new(&gpu, scene, quality).unwrap_or_else(|why| panic!("{why}"));
        Some(Self {
            gpu,
            stage,
            frame: 0,
            views: vec![eye()],
            size: SIZE,
        })
    }

    /// The next frame of `scene`, coming from `before` while the stage changes.
    fn show(&mut self, scene: &mut Room, before: Option<&mut Room>) -> Vec<Vec<u8>> {
        self.frame += 1;
        let time = self.frame as f32 * FRAME;
        let sound = Ear::default().sound;
        let setting = scene.step(FRAME, &sound);
        let now = Now {
            props: scene.props(),
            setting: &setting,
            sound: &sound,
            time,
        };
        let (gpu, stage, views) = (&self.gpu, &mut self.stage, &self.views);
        let Some(before) = before else {
            return still(gpu, stage, views, self.size, &now).expect("a picture");
        };
        let old = before.step(FRAME, &sound);
        let then = Now {
            props: before.props(),
            setting: &old,
            sound: &sound,
            time,
        };
        still_changing(gpu, stage, views, self.size, &now, &then).expect("a picture")
    }

    /// The first eye's next picture.
    fn one(&mut self, scene: &mut Room, before: Option<&mut Room>) -> Vec<u8> {
        self.show(scene, before).remove(0)
    }

    /// Loads `to` on a thread of its own, then begins the change.
    fn change(&mut self, to: &Room, how: Change) {
        let loader = self.stage.loader(&self.gpu);
        let loaded = std::thread::scope(|s| s.spawn(|| loader.load(to)).join())
            .expect("a thread")
            .unwrap_or_else(|why| panic!("{why}"));
        self.stage.change(&self.gpu, loaded, how);
    }

    /// What a stage that always showed `scene` shows at the clock of this one.
    fn fresh(&self, mut scene: Room) -> Vec<u8> {
        let mut other = Run::new(&scene, Quality::HIGH).expect("a card");
        other.stage.refine(&other.gpu, self.stage.quality());
        (other.frame, other.views, other.size) = (self.frame - 1, self.views.clone(), self.size);
        other.one(&mut scene, None)
    }
}

/// The largest difference between two pictures.
fn apart(a: &[u8], b: &[u8]) -> u8 {
    assert_eq!(a.len(), b.len());
    a.iter()
        .zip(b)
        .map(|(a, b)| a.abs_diff(*b))
        .max()
        .unwrap_or(0)
}

/// Every value of `picture` lies between those of `a` and `b`.
#[track_caller]
fn between(picture: &[u8], a: &[u8], b: &[u8]) {
    let slack = 3;
    let off = picture
        .iter()
        .zip(a.iter().zip(b))
        .filter(|(p, (a, b))| {
            let (low, high) = (
                a.min(b).saturating_sub(slack),
                a.max(b).saturating_add(slack),
            );
            !(low..=high).contains(*p)
        })
        .count();
    assert_eq!(off, 0, "values darker or brighter than both scenes");
}

/// A change from red to blue: every frame, from the first on.
fn red_to_blue(quality: Quality, how: Change) -> Option<(Run, Vec<Vec<u8>>)> {
    let (mut red, mut blue) = (Room::red(), Room::blue());
    let mut run = Run::new(&red, quality)?;
    run.one(&mut red, None);
    run.change(&blue, how);
    let frames = (how.seconds / FRAME).round() as usize;
    let seen = (0..frames)
        .map(|_| {
            assert!(run.stage.changing(), "over too soon");
            run.one(&mut blue, Some(&mut red))
        })
        .collect();
    Some((run, seen))
}

#[test]
fn a_fade_goes_from_one_to_the_other_at_every_quality() {
    for quality in TIERS {
        let Some((mut run, seen)) = red_to_blue(quality, SECOND) else {
            return;
        };
        let (mut red, mut blue) = (Room::red(), Room::blue());
        let mut one = Run::new(&red, quality).expect("a card");
        let mut two = Run::new(&blue, quality).expect("a card");
        // The clocks of the references: the change began after one frame.
        (one.frame, two.frame) = (1, 1);
        for picture in &seen {
            let (a, b) = (one.one(&mut red, None), two.one(&mut blue, None));
            between(picture, &a, &b);
        }
        let start = run.fresh(Room::red());
        let near = apart(&seen[0], &start);
        assert!(near <= NEAR, "begins {near} off the old: {quality:?}");

        let lum: Vec<_> = seen.iter().map(|p| luminance(p)).collect();
        let up = luminance(&run.fresh(Room::blue())) > lum[0];
        let steady = lum
            .windows(2)
            .all(|w| (w[1] >= w[0] - 1e-3) == up || (w[1] - w[0]).abs() < 1e-3);
        assert!(steady, "back and forth: {lum:?}");
        let middle = &seen[FRAMES / 2];
        assert!(apart(middle, &seen[0]) > 20 && apart(middle, &run.fresh(Room::blue())) > 20);

        let after = run.one(&mut blue, Some(&mut red));
        assert!(!run.stage.changing(), "never over: {quality:?}");
        assert_eq!(apart(&after, &run.fresh(Room::blue())), 0, "{quality:?}");
    }
}

#[test]
fn a_slow_fade_is_no_flash() {
    let how = Change {
        way: Way::Fade,
        seconds: 2.0,
    };
    let Some((_, seen)) = red_to_blue(Quality::HIGH, how) else {
        return;
    };
    let lum: Vec<_> = seen.iter().map(|p| luminance(p)).collect();
    let swing = worst_swing(&lum);
    assert!(swing <= MOST, "{swing}");
}

#[test]
fn a_cut_goes_through_black_or_light() {
    for (through, sign) in [(Vec3::ZERO, -1.0), (Vec3::splat(4.0), 1.0)] {
        let how = Change {
            way: Way::Through(through),
            seconds: 1.0,
        };
        let Some((mut run, seen)) = red_to_blue(Quality::HIGH, how) else {
            return;
        };
        let lum: Vec<_> = seen.iter().map(|p| luminance(p) * sign).collect();
        let (red, blue) = (
            luminance(&run.fresh(Room::red())),
            luminance(&run.fresh(Room::blue())),
        );
        let middle = lum[FRAMES / 2];
        assert!(middle > (red * sign).max(blue * sign) + 0.02, "{middle}");
        let rise = lum[..=FRAMES / 2].windows(2).all(|w| w[1] >= w[0] - 1e-3);
        let fall = lum[FRAMES / 2..].windows(2).all(|w| w[1] <= w[0] + 1e-3);
        assert!(rise && fall, "{lum:?}");
        let after = run.one(&mut Room::blue(), None);
        assert_eq!(apart(&after, &run.fresh(Room::blue())), 0);
    }
}

#[test]
fn a_change_within_a_change_does_not_jump() {
    for quality in TIERS {
        let (mut red, mut blue, mut green) = (Room::red(), Room::blue(), Room::green());
        let Some(mut run) = Run::new(&red, quality) else {
            return;
        };
        run.one(&mut red, None);
        run.change(&blue, SECOND);
        let mut last = Vec::new();
        for _ in 0..FRAMES / 2 {
            last = run.one(&mut blue, Some(&mut red));
        }
        run.change(&green, SECOND);
        let first = run.one(&mut green, Some(&mut blue));
        let near = apart(&first, &last);
        assert!(near <= NEAR, "jumps by {near}: {quality:?}");

        let low = luminance(&last).min(luminance(&run.fresh(Room::green()))) - 0.01;
        for _ in 0..FRAMES {
            let picture = run.one(&mut green, Some(&mut blue));
            assert!(luminance(&picture) > low, "dark on the way");
        }
        assert!(!run.stage.changing());
        let after = run.one(&mut green, None);
        assert_eq!(apart(&after, &run.fresh(Room::green())), 0);
    }
}

#[test]
fn another_quality_right_before_a_change_does_not_jump() {
    for (from, to) in [
        (Quality::HIGH, Quality::MIDDLE),
        (Quality::HIGH, Quality::LOW),
        (Quality::LOW, Quality::HIGH),
    ] {
        let (mut red, mut blue, mut green) = (Room::red(), Room::blue(), Room::green());
        let Some(mut run) = Run::new(&red, from) else {
            return;
        };
        run.one(&mut red, None);
        run.change(&blue, SECOND);
        let mut last = Vec::new();
        for _ in 0..FRAMES * 11 / 12 {
            last = run.one(&mut blue, Some(&mut red));
        }
        run.stage.refine(&run.gpu, to);
        run.change(&green, SECOND);
        let first = run.one(&mut green, Some(&mut blue));
        let near = apart(&first, &last);
        assert!(near <= NEAR, "jumps by {near}: {from:?} to {to:?}");
    }
}

/// How the clock comes to jump back.
#[derive(Clone, Copy, Debug)]
enum Within {
    OneChange,
    ASecond,
}

#[test]
fn a_clock_that_jumps_back_holds_nothing_up() {
    for within in [Within::OneChange, Within::ASecond] {
        let (mut red, mut blue, mut green) = (Room::red(), Room::blue(), Room::green());
        let Some(mut run) = Run::new(&red, Quality::HIGH) else {
            return;
        };
        // Late in a long run, as a ride's clock is before it starts over.
        run.frame = 1000;
        run.one(&mut red, None);
        run.change(&blue, SECOND);
        let mut last = (0..FRAMES / 2)
            .map(|_| run.one(&mut blue, Some(&mut red)))
            .last()
            .expect("frames");
        let (to, from) = match within {
            Within::OneChange => (&mut blue, &mut red),
            Within::ASecond => {
                run.change(&green, SECOND);
                last = run.one(&mut green, Some(&mut blue));
                (&mut green, &mut blue)
            }
        };

        // The clock starts over; the change has its second left at most.
        run.frame = 0;
        for _ in 0..=FRAMES + 1 {
            let picture = run.one(to, Some(&mut *from));
            let jump = apart(&picture, &last);
            assert!(jump <= NEAR, "jumps by {jump} at {}: {within:?}", run.frame);
            last = picture;
        }
        assert!(!run.stage.changing(), "stands still: {within:?}");
    }
}

#[test]
fn the_old_scene_lives_on_where_the_quality_allows() {
    for quality in TIERS {
        // The middle of the way, from a red that brightens or from one that stands.
        let middle = |grows: f32| {
            let (mut red, mut blue) = (Room::red(), Room::blue());
            red.grows = grows;
            let mut run = Run::new(&red, quality)?;
            run.one(&mut red, None);
            run.change(&blue, SECOND);
            (0..FRAMES / 2)
                .map(|_| run.one(&mut blue, Some(&mut red)))
                .last()
        };
        let (Some(moving), Some(standing)) = (middle(3.0), middle(0.0)) else {
            return;
        };
        let lives = quality.air > 0;
        assert_eq!(apart(&moving, &standing) > 4, lives, "{quality:?}");
    }
}

#[test]
fn size_and_quality_may_change_on_the_way() {
    let (mut red, mut blue) = (Room::red(), Room::blue());
    let Some(mut run) = Run::new(&red, Quality::HIGH) else {
        return;
    };
    run.one(&mut red, None);
    run.change(&blue, SECOND);
    for frame in 0..FRAMES {
        match frame {
            10 => run.size = [128, 80],
            20 => run.stage.refine(&run.gpu, Quality::LOW),
            30 => run.size = SIZE,
            40 => run.stage.refine(&run.gpu, Quality::HIGH),
            _ => {}
        }
        let picture = run.one(&mut blue, Some(&mut red));
        assert!(luminance(&picture) > 0.01, "black at {frame}");
    }
    let after = run.one(&mut blue, None);
    assert_eq!(apart(&after, &run.fresh(Room::blue())), 0);
}

#[test]
fn a_change_with_no_picture_yet_still_begins_with_the_old() {
    for quality in TIERS {
        let (mut red, mut blue) = (Room::red(), Room::blue());
        let Some(mut run) = Run::new(&red, quality) else {
            return;
        };
        run.change(&blue, SECOND);
        let first = run.one(&mut blue, Some(&mut red));
        let near = apart(&first, &run.fresh(Room::red()));
        assert!(near <= NEAR, "{near} off: {quality:?}");
    }
}

#[test]
fn both_eyes_go_the_same_way() {
    let (mut red, mut blue) = (Room::red(), Room::blue());
    let Some(mut run) = Run::new(&red, Quality::HIGH) else {
        return;
    };
    run.views = eye().pair(0.4).to_vec();
    let before = run.show(&mut red, None);
    run.change(&blue, SECOND);
    let first = run.show(&mut blue, Some(&mut red));
    for (a, b) in first.iter().zip(&before) {
        assert!(
            apart(a, b) <= NEAR,
            "an eye does not begin with its own old picture"
        );
    }
    assert!(
        apart(&first[0], &first[1]) > 12,
        "one picture for both eyes"
    );
    for _ in 0..FRAMES {
        run.show(&mut blue, Some(&mut red));
    }
    let after = run.show(&mut blue, None);
    run.views = vec![eye().pair(0.4)[1]];
    assert_eq!(apart(&after[1], &run.fresh(Room::blue())), 0);
}

#[test]
fn the_same_way_is_the_same_pictures() {
    let (Some((_, one)), Some((_, two))) = (
        red_to_blue(Quality::HIGH, SECOND),
        red_to_blue(Quality::HIGH, SECOND),
    ) else {
        return;
    };
    assert!(one == two, "pictures differ");
}

/// Bytes of all textures and of all buffers on the device, once the card is done.
fn held(gpu: &Gpu) -> [isize; 2] {
    gpu.finish();
    let _ = gpu
        .device
        .poll(klang_buehne::wgpu::PollType::wait_indefinitely());
    let hal = gpu.device.get_internal_counters().hal;
    [hal.texture_memory, hal.buffer_memory].map(|c| c.read())
}

#[test]
fn nothing_of_the_old_scene_is_left() {
    for quality in [Quality::HIGH, Quality::LOW] {
        let (mut red, mut blue) = (Room::red(), Room::blue());
        let Some(mut run) = Run::new(&red, quality) else {
            return;
        };
        let mut plain = Run::new(&blue, quality).expect("a card");
        plain.one(&mut blue, None);

        run.one(&mut red, None);
        run.change(&blue, SECOND);
        run.one(&mut blue, Some(&mut red));
        run.change(&red, SECOND);
        run.one(&mut red, Some(&mut blue));
        run.change(&blue, SECOND);
        for _ in 0..=FRAMES {
            run.one(&mut blue, Some(&mut red));
        }
        assert_eq!(held(&run.gpu), held(&plain.gpu), "{quality:?}");
    }
}

#[test]
fn a_release_within_a_change_leaves_no_picture() {
    let (mut red, mut blue) = (Room::red(), Room::blue());
    let Some(mut run) = Run::new(&blue, Quality::HIGH) else {
        return;
    };
    run.one(&mut blue, None);
    run.stage.release(&run.gpu);
    let empty = held(&run.gpu);

    run.change(&red, SECOND);
    run.one(&mut red, Some(&mut blue));
    run.change(&blue, SECOND);
    run.one(&mut blue, Some(&mut red));
    run.stage.release(&run.gpu);
    assert_eq!(held(&run.gpu)[0], empty[0], "bytes of textures");
    let after = run.one(&mut blue, Some(&mut red));
    assert_eq!(apart(&after, &run.fresh(Room::blue())), 0);
}
