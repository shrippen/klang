//! Swarms: particles with a memory (`shaders/flock.wgsl`).

mod common;

use std::borrow::Cow;

use common::{gpu, gpu_metered};
use klang_buehne::air::{Air, Haze};
use klang_buehne::glam::{Affine3A, Quat, Vec3, Vec4, vec3};
use klang_buehne::gpu::Gpu;
use klang_buehne::light::Sun;
use klang_buehne::mesh;
use klang_buehne::props::{Layer, Props, Thing};
use klang_buehne::quality::Quality;
use klang_buehne::scene::{Body, OWN, Scene, Setting, Swarm};
use klang_buehne::sound::{Ear, Sound};
use klang_buehne::stage::{Change, Now, Stage};
use klang_buehne::still::{still, still_changing};
use klang_buehne::view::{Lens, View};

const SIZE: [u32; 2] = [160, 120];
const FRAME: f32 = 1.0 / 60.0;

// ---- scenes -------------------------------------------------------------------------------

/// A black floor in the dark: what is bright is a particle.
struct Dark {
    swarms: Vec<Swarm>,
    code: &'static str,
    props: Props,
}

impl Dark {
    fn new(body: Body, count: u32, code: &'static str) -> Self {
        let mut props = Props::default();
        let by = Affine3A::from_scale_rotation_translation(
            vec3(20.0, 0.2, 20.0),
            Quat::IDENTITY,
            vec3(0.0, -1.1, -6.0),
        );
        props.add(
            0,
            Layer::Solid,
            mesh::block(0.02),
            vec![Thing::new(by, Vec3::ZERO)],
        );
        Self {
            swarms: vec![Swarm { count, body }],
            code,
            props,
        }
    }

    fn bare() -> Self {
        let mut dark = Self::new(Body::Light, 0, "");
        dark.swarms.clear();
        dark
    }
}

const PLAIN_SCENE: &str = "
fn bend(at: vec3f, c: Corner) -> vec3f { return at; }
fn surface(p: Point) -> Stuff { return Stuff(vec3f(0.), 1., 0., vec3f(0.), p.normal); }
fn sheet(p: Point) -> vec4f { return vec4f(0.); }
fn sky(way: vec3f) -> vec3f { return vec3f(0.); }
fn glance(way: vec3f) -> vec3f { return vec3f(0.); }
fn spark(i: u32) -> Spark { return Spark(vec3f(0.), 0., vec3f(0.)); }
";

impl Scene for Dark {
    fn shader(&self) -> Cow<'static, str> {
        format!("{PLAIN_SCENE}{}", self.code).into()
    }

    fn props(&self) -> &Props {
        &self.props
    }

    fn swarms(&self) -> &[Swarm] {
        &self.swarms
    }

    fn step(&mut self, _: f32, _: &Sound) -> Setting {
        Setting {
            sun: Sun {
                way: Vec3::Y,
                colour: Vec3::ZERO,
                beams: 0.0,
                about: vec3(0.0, 0.0, -5.0),
                radius: 12.0,
            },
            sky: Vec3::ZERO,
            ground: Vec3::ZERO,
            lamps: Vec::new(),
            own: [Vec4::ZERO; OWN],
            hidden: 0,
            dry: 0,
            sparks: 0,
            close: Vec::new(),
            exposure: 1.0,
            bloom: 0.0,
            air: Air {
                haze: Haze {
                    colour: Vec3::ZERO,
                    density: 0.0,
                    height: 10.0,
                },
                ..Default::default()
            },
        }
    }
}

/// Born high up, then falling until the floor keeps them.
const FALLING: &str = "
fn grain_born(s: u32, i: u32, birth: u32, t: Tick) -> Grain {
    if birth > 0u { return Grain(); }
    let r = rand3(i, birth, 0u);
    let at = vec3f(r.x * 2. - 1., r.y * .4, -4.5 - r.z);
    return Grain(at, 0., vec3f(0.), 1e9, vec3f(0.), 0u);
}
fn grain_moved(s: u32, i: u32, g: Grain, t: Tick) -> Grain {
    var o = g;
    o.vel.y -= 4. * t.dt;
    o.at += o.vel * t.dt;
    return floored(o, -.97, 0., 1.);
}
fn grain_look(s: u32, i: u32, g: Grain) -> Look { return Look(.03, vec3f(3.), 1., 0.); }
";

/// Stirred by the flow while they fall, streaked.
const STIRRED: &str = "
fn grain_born(s: u32, i: u32, birth: u32, t: Tick) -> Grain {
    let r = rand3(i, birth, 0u);
    let at = vec3f(r.x * 3. - 1.5, r.y * 1.5 - .5, -4. - r.z * 2.);
    return Grain(at, -rand(i, birth, 3u), vec3f(0.), 2., vec3f(0.), 0u);
}
fn grain_moved(s: u32, i: u32, g: Grain, t: Tick) -> Grain {
    var o = g;
    o.vel = drag(o.vel + swirl(o.at * 2., t.time) * 3. * t.dt, 1., t.dt);
    o.vel.y -= t.dt;
    o.at += o.vel * t.dt;
    return floored(o, -.97, .5, .1);
}
fn grain_look(s: u32, i: u32, g: Grain) -> Look { return Look(.02, vec3f(1.), 1., .05); }
";

/// Born only while something is struck.
const STRUCK: &str = "
fn grain_born(s: u32, i: u32, birth: u32, t: Tick) -> Grain {
    if frame.hits.x < .5 { return Grain(); }
    let r = rand3(i, birth, 0u);
    let at = vec3f(r.x * 2. - 1., r.y - .5, -5.);
    return Grain(at, 0., vec3f(0.), .5, vec3f(0.), 0u);
}
fn grain_moved(s: u32, i: u32, g: Grain, t: Tick) -> Grain { return g; }
fn grain_look(s: u32, i: u32, g: Grain) -> Look { return Look(.03, vec3f(3.), 1., 0.); }
";

/// Standing still, spread over the view.
const STANDING: &str = "
fn grain_born(s: u32, i: u32, birth: u32, t: Tick) -> Grain {
    let r = rand3(i, birth, 0u);
    let at = vec3f(r.x * 4. - 2., r.y * 1.6 - .8, -5.);
    return Grain(at, 0., vec3f(0.), 1e9, vec3f(0.), 0u);
}
fn grain_moved(s: u32, i: u32, g: Grain, t: Tick) -> Grain { return g; }
fn grain_look(s: u32, i: u32, g: Grain) -> Look { return Look(.02, vec3f(3.), 1., 0.); }
";

/// Climbing, without end.
const CLIMBING: &str = "
fn grain_born(s: u32, i: u32, birth: u32, t: Tick) -> Grain {
    let r = rand3(i, birth, 0u);
    let at = vec3f(r.x * 2. - 1., r.y * .2 - .8, -5.);
    return Grain(at, 0., vec3f(0., .5, 0.), 1e9, vec3f(0.), 0u);
}
fn grain_moved(s: u32, i: u32, g: Grain, t: Tick) -> Grain {
    var o = g;
    o.at += o.vel * t.dt;
    return o;
}
fn grain_look(s: u32, i: u32, g: Grain) -> Look { return Look(.03, vec3f(0., 3., 0.), 1., 0.); }
";

/// No speed, but drawn along it; pushed by the flow's and a pull's zero.
const AT_REST: &str = "
fn grain_born(s: u32, i: u32, birth: u32, t: Tick) -> Grain {
    return Grain(vec3f(0., 0., -5.), 0., vec3f(0.), 1e9, vec3f(0.), 0u);
}
fn grain_moved(s: u32, i: u32, g: Grain, t: Tick) -> Grain {
    var o = g;
    o.vel = drag(o.vel + pull(o.at, o.at, 5., 0.) * t.dt, 0., t.dt);
    o = hit_ball(o, o.at, .5, 1., 0.);
    o.at = vec3f(0., 0., -5.);
    o.vel = vec3f(0.);
    return o;
}
fn grain_look(s: u32, i: u32, g: Grain) -> Look { return Look(.1, vec3f(3.), 1., .1); }
";

// ---- looking ------------------------------------------------------------------------------

fn head() -> View {
    View {
        at: vec3(0.0, 0.4, 0.0),
        turned: Quat::from_rotation_x(-0.2),
        lens: Lens::even(1.0, SIZE[0] as f32 / SIZE[1] as f32),
    }
}

/// A scene on its stage, and how far its time has gone.
struct Run {
    gpu: Gpu,
    stage: Stage,
    scene: Dark,
    time: f32,
}

impl Run {
    fn new(scene: Dark, quality: Quality) -> Option<Self> {
        let gpu = gpu()?;
        let stage = Stage::new(&gpu, &scene, quality).unwrap_or_else(|why| panic!("{why}"));
        Some(Self {
            gpu,
            stage,
            scene,
            time: 0.0,
        })
    }

    /// The pictures of `views`, `seconds` later.
    fn seen(&mut self, seconds: f32, sound: &Sound, views: &[View]) -> Vec<Vec<u8>> {
        self.time += seconds;
        let setting = self.scene.step(seconds, sound);
        let now = Now {
            props: self.scene.props(),
            setting: &setting,
            sound,
            time: self.time,
        };
        still(&self.gpu, &mut self.stage, views, SIZE, &now).expect("a picture")
    }

    fn frame(&mut self, seconds: f32) -> Vec<u8> {
        let sound = Ear::default().sound;
        self.seen(seconds, &sound, &[head()]).remove(0)
    }

    /// `seconds` at `rate` pictures a second; the last one.
    fn run(&mut self, seconds: f32, rate: u32) -> Vec<u8> {
        let mut last = self.frame(0.0);
        for _ in 0..(seconds * rate as f32).round() as u32 {
            last = self.frame(1.0 / rate as f32);
        }
        last
    }
}

/// The sum of one channel.
fn sum(picture: &[u8], channel: usize) -> f32 {
    picture
        .iter()
        .skip(channel)
        .step_by(4)
        .map(|&v| f32::from(v))
        .sum()
}

/// The mean row (0 top) of one channel's light.
fn row(picture: &[u8], channel: usize) -> f32 {
    const LINE: usize = SIZE[0] as usize * 4;
    let weighed: f32 = picture
        .as_chunks::<LINE>()
        .0
        .iter()
        .enumerate()
        .map(|(y, line)| y as f32 * sum(line, channel))
        .sum();
    weighed / sum(picture, channel).max(1.0)
}

/// Values apart by more than the development's grain, which changes with the time.
fn differs(a: &[u8], b: &[u8]) -> usize {
    a.iter()
        .zip(b)
        .filter(|(a, b)| a.abs_diff(**b) > GRAIN)
        .count()
}

/// The grain's whole swing, in levels.
const GRAIN: u8 = 3;

/// Dim grain of the development: what a black picture sums to stays below this.
const DARK: f32 = 8_000.0;

// ---- tests --------------------------------------------------------------------------------

#[test]
fn it_falls_and_lies_on_the_floor() {
    let scene = Dark::new(Body::Solid, 200, FALLING);
    let Some(mut run) = Run::new(scene, Quality::HIGH) else {
        return;
    };
    let high = run.run(0.1, 60);
    assert!(sum(&high, 0) > DARK, "nothing to see: {}", sum(&high, 0));
    let low = run.run(3.0, 60);
    assert!(
        row(&low, 0) > row(&high, 0) + 15.0,
        "from row {} to {}",
        row(&high, 0),
        row(&low, 0)
    );
    assert!(sum(&low, 0) > DARK, "fallen through");
    let later = run.run(1.0, 60);
    assert_eq!(differs(&low, &later), 0, "it does not lie still");
}

#[test]
fn the_same_way_is_the_same_picture() {
    let way = || {
        let mut run = Run::new(Dark::new(Body::Light, 500, STIRRED), Quality::HIGH)?;
        Some(run.run(0.5, 60))
    };
    let Some(first) = way() else { return };
    assert!(sum(&first, 0) > DARK, "nothing to see");
    assert_eq!(first, way().expect("a card"));
}

/// Both rates take the same 60 steps of the same size with the same numbers; only the last
/// bits of the summed time differ. Nothing may differ beyond the grain: the few values
/// allowed are a driver's rounding at a rim.
#[test]
fn thirty_and_120_frames_end_alike() {
    let at = |rate| {
        let mut run = Run::new(Dark::new(Body::Light, 500, STIRRED), Quality::HIGH)?;
        Some(run.run(1.0, rate))
    };
    let Some(slow) = at(30) else { return };
    assert!(sum(&slow, 0) > DARK, "nothing to see");
    let off = differs(&slow, &at(120).expect("a card"));
    assert!(off < 20, "{off} values differ");
}

#[test]
fn a_pause_stands_still() {
    let scene = Dark::new(Body::Light, 500, STIRRED);
    let Some(mut run) = Run::new(scene, Quality::HIGH) else {
        return;
    };
    let before = run.run(0.5, 60);
    assert!(sum(&before, 0) > DARK, "nothing to see");
    for _ in 0..3 {
        assert_eq!(differs(&run.frame(0.0), &before), 0);
    }
    assert!(
        differs(&run.run(0.2, 60), &before) > 100,
        "it does not go on"
    );
}

#[test]
fn a_long_pause_is_a_few_steps() {
    let after = |gap| {
        let mut run = Run::new(Dark::new(Body::Light, 500, STIRRED), Quality::HIGH)?;
        run.run(0.5, 60);
        Some(run.frame(gap))
    };
    let Some(long) = after(600.0) else { return };
    assert!(sum(&long, 0) > DARK, "nothing to see");
    let short = after(4.0 * FRAME).expect("a card");
    assert_eq!(differs(&long, &short), 0);
}

#[test]
fn a_hit_throws_them_out() {
    let scene = Dark::new(Body::Light, 500, STRUCK);
    let Some(mut run) = Run::new(scene, Quality::HIGH) else {
        return;
    };
    let quiet = run.run(0.5, 60);
    assert!(sum(&quiet, 0) < DARK, "born without a hit");
    let mut sound = Ear::default().sound;
    sound.onset = [1.0; 3];
    let hit = run.seen(FRAME, &sound, &[head()]).remove(0);
    assert!(sum(&hit, 0) > 2.0 * DARK, "nothing came: {}", sum(&hit, 0));
}

#[test]
fn no_swarms_cost_nothing() {
    let Some(gpu) = gpu_metered() else { return };
    let spent = |mut scene: Dark| {
        let mut stage = Stage::new(&gpu, &scene, Quality::HIGH).expect("a scene");
        stage.meter(&gpu);
        let sound = Ear::default().sound;
        let setting = scene.step(FRAME, &sound);
        let now = Now {
            props: scene.props(),
            setting: &setting,
            sound: &sound,
            time: FRAME,
        };
        still(&gpu, &mut stage, &[head()], SIZE, &now).expect("a picture");
        stage.spent(&gpu)
    };
    let without = spent(Dark::bare());
    let with = spent(Dark::new(Body::Light, 500, STANDING));
    let ours = |name: &str| name == "herd" || name == "swarm";
    assert_eq!(without.tally.grains, 0);
    assert!(
        !without.passes.iter().any(|p| ours(p.0)),
        "{:?}",
        without.passes
    );
    assert_eq!(with.tally.grains, 500);
    if !with.passes.is_empty() {
        assert_eq!(with.passes.iter().filter(|p| ours(p.0)).count(), 2);
        assert_eq!(with.passes.len(), without.passes.len() + 2);
    }
}

#[test]
fn a_change_of_quality_does_not_jump() {
    let scene = Dark::new(Body::Light, 300, STANDING);
    let Some(mut run) = Run::new(scene, Quality::HIGH) else {
        return;
    };
    let all = sum(&run.run(0.2, 60), 0);
    assert!(all > 2.0 * DARK, "nothing to see: {all}");
    let mut fewer = Quality::HIGH;
    fewer.swarms = 0.2;
    run.stage.refine(&run.gpu, fewer);
    let next = sum(&run.frame(FRAME), 0);
    assert!(next > all * 0.85, "a jump from {all} to {next}");
    let settled = sum(&run.run(2.0, 30), 0);
    assert!(settled < all * 0.55, "still {settled} of {all}");
}

#[test]
fn two_eyes_share_one_herd() {
    let way = |views: &[View]| {
        let mut run = Run::new(Dark::new(Body::Light, 500, STIRRED), Quality::HIGH)?;
        let sound = Ear::default().sound;
        for _ in 0..30 {
            run.seen(FRAME, &sound, views);
        }
        Some(run.seen(FRAME, &sound, views))
    };
    let Some(one) = way(&[head()]) else { return };
    assert!(sum(&one[0], 0) > DARK, "nothing to see");
    // Two eyes in one place: stepped twice a frame, they would be twice as far.
    let both = way(&head().pair(0.0)).expect("a card");
    assert_eq!(differs(&one[0], &both[0]), 0);
    assert_eq!(differs(&one[0], &both[1]), 0);
    let apart = way(&head().pair(0.3)).expect("a card");
    assert!(differs(&apart[0], &apart[1]) > 100);
}

#[test]
fn both_scenes_go_on_while_changing() {
    let scene = Dark::new(Body::Solid, 200, FALLING);
    let Some(mut run) = Run::new(scene, Quality::HIGH) else {
        return;
    };
    run.run(0.1, 60);
    let mut next = Dark::new(Body::Light, 200, CLIMBING);
    let loaded = run.stage.loader(&run.gpu).load(&next).expect("a scene");
    let how = Change {
        seconds: 2.0,
        ..Change::CALM
    };
    run.stage.change(&run.gpu, loaded, how);

    let sound = Ear::default().sound;
    let mut pictures = Vec::new();
    for frame in 1..=90 {
        let time = frame as f32 * FRAME;
        let (new, old) = (next.step(FRAME, &sound), run.scene.step(FRAME, &sound));
        let now = Now {
            props: next.props(),
            setting: &new,
            sound: &sound,
            time,
        };
        let before = Now {
            props: run.scene.props(),
            setting: &old,
            sound: &sound,
            time: run.time + time,
        };
        let drawn = still_changing(&run.gpu, &mut run.stage, &[head()], SIZE, &now, &before);
        pictures.push(drawn.expect("a picture").remove(0));
    }
    // Red is the old scene's alone, green mostly the new one's (white has both).
    let (early, late) = (&pictures[20], &pictures[60]);
    assert!(sum(early, 0) > DARK && sum(late, 0) > DARK);
    assert!(row(late, 0) > row(early, 0) + 5.0, "the old ones stand");
    let green = |p: &[u8]| -> Vec<u8> {
        p.as_chunks::<4>()
            .0
            .iter()
            .flat_map(|c| [c[1].saturating_sub(c[0]), 0, 0, 0])
            .collect()
    };
    let (early, late) = (green(early), green(late));
    assert!(row(&late, 0) < row(&early, 0) - 5.0, "the new ones stand");
}

#[test]
fn at_rest_is_no_broken_number() {
    let scene = Dark::new(Body::Light, 4, AT_REST);
    let Some(mut run) = Run::new(scene, Quality::HIGH) else {
        return;
    };
    let picture = run.run(0.2, 60);
    let at = |x: u32, y: u32| picture[((y * SIZE[0] + x) * 4) as usize];
    let p = head().matrix().project_point3(vec3(0.0, 0.0, -5.0));
    let x = ((p.x * 0.5 + 0.5) * SIZE[0] as f32) as u32;
    let y = ((0.5 - p.y * 0.5) * SIZE[1] as f32) as u32;
    assert!(at(x, y) > 200, "{} in the middle", at(x, y));
}
