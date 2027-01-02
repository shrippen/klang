//! The stage through a made-up headset (`examples/headset/fake.rs`): two lopsided eyes on a
//! head that moves, a pose that arrives late, the lenses' hidden rim and two hands.

#[path = "../examples/clouds/scenes.rs"]
#[allow(dead_code)]
mod clouds;
mod common;
#[path = "../examples/headset/fake.rs"]
#[allow(dead_code)]
mod fake;
#[path = "land/field.rs"]
#[allow(dead_code)]
mod field;
#[path = "../examples/touch/table.rs"]
#[allow(dead_code)]
mod table;
#[path = "../examples/water/scenes.rs"]
#[allow(dead_code)]
mod water;

use std::borrow::Cow;

use common::{FRAME, MOST, gpu, gpu_metered, luminance, pound, riding, worst_swing};
use field::Field;
use klang_buehne::air::{Air, Haze};
use klang_buehne::glam::{Affine3A, Quat, Vec2, Vec3, Vec4, vec2, vec3};
use klang_buehne::gpu::Gpu;
use klang_buehne::hands::{Button, Buzz, Hand, Hands, Touch};
use klang_buehne::land::{Form, Land};
use klang_buehne::light::{Lamp, Sun};
use klang_buehne::mesh;
use klang_buehne::props::{Layer, Props, Thing};
use klang_buehne::quality::Quality;
use klang_buehne::ride::Ride;
use klang_buehne::ride::track::Motion;
use klang_buehne::ride::world::Kind;
use klang_buehne::scene::{OWN, Scene, Setting};
use klang_buehne::sound::{Ear, Sound};
use klang_buehne::stage::{FORMAT, Now, Shot, Stage};
use klang_buehne::still::still;
use klang_buehne::view::View;
use klang_buehne::wgpu;
use table::Table;

const SIZE: [u32; 2] = [320, 320];
const SMALL: [u32; 2] = [160, 160];
const TIERS: [Quality; 4] = [Quality::PLAIN, Quality::LOW, Quality::MIDDLE, Quality::HIGH];

/// Balls that shine in the dark, and lamps over a floor if wanted.
struct Dots {
    props: Props,
    lamps: Vec<Lamp>,
}

impl Dots {
    fn new(balls: &[Vec3]) -> Self {
        let mut props = Props::default();
        let things = balls.iter().map(|&at| {
            let by =
                Affine3A::from_scale_rotation_translation(Vec3::splat(0.08), Quat::IDENTITY, at);
            Thing::new(by, Vec3::ONE).glow(4.0)
        });
        props.add(0, Layer::Bare, mesh::ball(16), things.collect());
        Self {
            props,
            lamps: Vec::new(),
        }
    }

    /// A floor under a row of bulbs: more than a plain quality takes.
    fn lamps() -> Self {
        let mut dots = Self::new(&[]);
        let size = vec3(20.0, 0.2, 20.0);
        let by =
            Affine3A::from_scale_rotation_translation(size, Quat::IDENTITY, vec3(0.0, -1.1, -4.0));
        dots.props.add(
            0,
            Layer::Solid,
            mesh::block(0.02),
            vec![Thing::new(by, Vec3::splat(0.6))],
        );
        dots.lamps = (0..24)
            .map(|i| {
                let x = i as f32 * 0.45 - 5.0;
                Lamp::bulb(vec3(x, -0.4, -4.0), 6.0, Vec3::splat(2.0))
            })
            .collect();
        dots
    }
}

impl Scene for Dots {
    fn shader(&self) -> Cow<'static, str> {
        "
        fn bend(at: vec3f, c: Corner) -> vec3f { return at; }
        fn surface(p: Point) -> Stuff {
            return Stuff(p.tint.rgb * p.paint, p.tint.w, p.stuff.x, p.tint.rgb * p.stuff.y, p.normal);
        }
        fn sheet(p: Point) -> vec4f { return vec4f(0.); }
        fn sky(way: vec3f) -> vec3f { return vec3f(0.); }
        fn glance(way: vec3f) -> vec3f { return vec3f(0.); }
        fn spark(i: u32) -> Spark { return Spark(vec3f(0.), 0., vec3f(0.)); }
        "
        .into()
    }

    fn props(&self) -> &Props {
        &self.props
    }

    fn step(&mut self, _: f32, _: &Sound) -> Setting {
        Setting {
            sun: Sun {
                way: Vec3::Y,
                colour: Vec3::ZERO,
                beams: 0.0,
                about: Vec3::ZERO,
                radius: 5.0,
            },
            sky: Vec3::ZERO,
            ground: Vec3::ZERO,
            lamps: self.lamps.clone(),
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

/// A scene as it stands after `frames`.
struct Moment<'a> {
    scene: &'a dyn Scene,
    setting: Setting,
    sound: Sound,
    time: f32,
}

impl<'a> Moment<'a> {
    fn of(scene: &'a mut dyn Scene, frames: u32) -> Self {
        let mut ear = Ear::default();
        let mut setting = scene.step(0.0, &ear.sound);
        for frame in 1..=frames {
            pound(&mut ear, frame as f32 * FRAME);
            setting = scene.step(FRAME, &ear.sound);
        }
        Self {
            scene,
            setting,
            sound: ear.sound,
            time: frames as f32 * FRAME,
        }
    }

    fn now(&self) -> Now<'_> {
        Now {
            props: self.scene.props(),
            setting: &self.setting,
            sound: &self.sound,
            time: self.time,
        }
    }
}

fn stage(gpu: &Gpu, scene: &dyn Scene, quality: Quality) -> Stage {
    Stage::new(gpu, scene, quality).unwrap_or_else(|why| panic!("{why}"))
}

fn level() -> View {
    View {
        at: Vec3::ZERO,
        turned: Quat::IDENTITY,
        lens: fake::lenses()[0],
    }
}

/// Where `target` is in an eye's picture, in pixels, reckoned without the engine: the eye
/// `side` (-0.5, 0.5) of a head `at`, `turned`, on `seat`.
fn reckoned(seat: &View, (at, turned): (Vec3, Quat), eye: usize, target: Vec3) -> Vec2 {
    let side = eye as f32 - 0.5;
    let from = seat.at + seat.turned * (at + turned * Vec3::X * side * 0.064);
    let q = (seat.turned * turned).inverse() * (target - from);
    let lens = fake::lenses()[eye];
    let across = (q.x / -q.z - lens.left) / (lens.right - lens.left);
    let down = (lens.up - q.y / -q.z) / (lens.up - lens.down);
    vec2(across, down) * vec2(SIZE[0] as f32, SIZE[1] as f32)
}

/// The middle of what shines, in pixels.
fn middle(picture: &[u8]) -> Vec2 {
    let mut sum = Vec2::ZERO;
    let mut all = 0.0;
    for (i, pixel) in picture.as_chunks::<4>().0.iter().enumerate() {
        let shine = (f32::from(pixel[1]) - 40.0).max(0.0);
        let at = vec2((i % SIZE[0] as usize) as f32, (i / SIZE[0] as usize) as f32) + 0.5;
        sum += at * shine;
        all += shine;
    }
    assert!(all > 0.0, "nothing shines");
    sum / all
}

#[test]
fn a_thing_stands_in_both_eyes_where_it_is_reckoned() {
    let Some(gpu) = gpu() else { return };
    let ball = vec3(0.15, -0.1, -1.6);
    let mut dots = Dots::new(&[ball]);
    let mut stage = stage(&gpu, &dots, Quality::HIGH);
    let moment = Moment::of(&mut dots, 0);
    let seat = View {
        at: vec3(0.0, 0.1, 0.2),
        ..level()
    };
    let heads = [
        ("level", (Vec3::ZERO, Quat::IDENTITY)),
        ("nods", (Vec3::ZERO, Quat::from_rotation_x(-0.3))),
        ("turns", (Vec3::ZERO, Quat::from_rotation_y(0.35))),
        ("tilts", (Vec3::ZERO, Quat::from_rotation_z(0.4))),
        ("steps aside", (vec3(0.25, 0.0, 0.0), Quat::IDENTITY)),
        ("all of it", fake::head(1.3)),
    ];
    for (name, head) in heads {
        let eyes = fake::eyes(&seat, head.0, head.1);
        let pictures = still(&gpu, &mut stage, &eyes, SIZE, &moment.now()).expect("a picture");
        let mut off = [0.0; 2];
        for (eye, picture) in pictures.iter().enumerate() {
            let seen = middle(picture);
            let meant = reckoned(&seat, head, eye, ball);
            off[eye] = seen.x - meant.x;
            assert!(
                seen.distance(meant) < 1.0,
                "{name}, eye {eye}: {seen} for {meant}"
            );
        }
        // The two eyes' places differ as the eyes' distance says.
        let parallax = middle(&pictures[0]).x - middle(&pictures[1]).x;
        let meant = reckoned(&seat, head, 0, ball).x - reckoned(&seat, head, 1, ball).x;
        assert!(
            meant.abs() > 3.0 && (parallax - meant).abs() < 1.0,
            "{name}: {parallax} for {meant}, {off:?}"
        );
    }
}

#[test]
fn the_rides_seat_is_level_and_stands_still() {
    let seat = Ride::seat();
    assert_eq!(seat.turned, Quat::IDENTITY);
    assert_eq!(seat.at.x, 0.0);
}

/// Both eyes in one call show what each shows drawn alone, to `off` steps of a colour.
fn alike<S: Scene>(gpu: &Gpu, name: &str, mut scene: S, (seat, frames): (View, u32), off: u8) {
    let moment = Moment::of(&mut scene, frames);
    let head = fake::head(0.8);
    let eyes = fake::eyes(&seat, head.0, head.1);
    for quality in TIERS {
        let draw = |views: &[View]| {
            let mut stage = stage(gpu, moment.scene, quality);
            still(gpu, &mut stage, views, SMALL, &moment.now()).expect("a picture")
        };
        let both = draw(&eyes);
        assert!(both[0] != both[1], "{name}: the eyes see the same");
        for (i, eye) in eyes.iter().enumerate() {
            let alone = draw(&[*eye]).remove(0);
            let most = alone
                .iter()
                .zip(&both[i])
                .map(|(a, b)| a.abs_diff(*b))
                .max();
            assert!(most <= Some(off), "{name}, eye {i}: {most:?}: {quality:?}");
        }
    }
}

#[test]
fn both_eyes_at_once_are_each_eye_alone() {
    let Some(gpu) = gpu() else { return };
    let seat = |at| View { at, ..level() };
    alike(
        &gpu,
        "table",
        Table::new(),
        (seat(vec3(0.0, 0.6, 0.8)), 2),
        0,
    );
    let fire = clouds::Small::new(clouds::Kind::Fire);
    // The clouds' light is made once, as the first eye sees it: a step apart for the other.
    alike(&gpu, "fire", fire, (clouds::Kind::Fire.view(1.0), 30), 1);
    let coast = water::Kind::ALL[0];
    alike(
        &gpu,
        "water",
        water::Small::new(coast),
        (coast.view(1.0), 2),
        0,
    );
}

#[test]
fn lamps_are_chosen_for_the_head_not_for_one_eye() {
    let Some(gpu) = gpu() else { return };
    let mut dots = Dots::lamps();
    let moment = Moment::of(&mut dots, 0);
    let mut stage = stage(&gpu, moment.scene, Quality::PLAIN);
    // Far apart, so that each eye alone would choose otherwise.
    let [left, right] = level().pair(1.6);
    let draw = |stage: &mut Stage, views: &[View]| {
        still(&gpu, stage, views, SMALL, &moment.now()).expect("a picture")
    };
    let one = draw(&mut stage, &[left, right]);
    let other = draw(&mut stage, &[right, left]);
    assert!(one[0] == other[1] && one[1] == other[0]);
}

/// The names of the passes one frame of `views` takes.
fn passes(gpu: &Gpu, moment: &Moment, views: &[View]) -> Vec<&'static str> {
    let mut stage = stage(gpu, moment.scene, Quality::HIGH);
    stage.meter(gpu);
    still(gpu, &mut stage, views, SMALL, &moment.now()).expect("a picture");
    stage.spent(gpu).passes.iter().map(|p| p.0).collect()
}

#[test]
fn what_both_eyes_share_is_made_once() {
    let Some(gpu) = gpu_metered() else { return };
    let count = |all: &[&str], name: &str| all.iter().filter(|&&n| n == name).count();
    let same = |moment: &Moment, view: View, names: &[&str]| {
        let eyes = view.pair(fake::APART);
        let (one, two) = (
            passes(&gpu, moment, &eyes[..1]),
            passes(&gpu, moment, &eyes),
        );
        for &name in names {
            assert!(count(&one, name) > 0, "{name} not among {one:?}");
            assert_eq!(count(&one, name), count(&two, name), "{name}");
        }
        assert_eq!(count(&two, "scene"), 2);
    };
    let mut table = Table::new();
    let seat = View {
        at: vec3(0.0, 0.9, 1.0),
        ..level()
    };
    same(&Moment::of(&mut table, 2), seat, &["shade"]);
    let mut fire = clouds::Small::new(clouds::Kind::Fire);
    let view = clouds::Kind::Fire.view(1.0);
    same(&Moment::of(&mut fire, 10), view, &["herd", "cloud light"]);
}

/// Two eyes drawn into textures of the test's own; `late` moves them after the drawing is
/// written down and before it is sent.
fn drawn(
    gpu: &Gpu,
    stage: &mut Stage,
    views: [View; 2],
    late: Option<[View; 2]>,
    now: &Now,
) -> Vec<Vec<u8>> {
    let extent = wgpu::Extent3d {
        width: SIZE[0],
        height: SIZE[1],
        depth_or_array_layers: 1,
    };
    let targets = views.map(|_| {
        gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: None,
            size: extent,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
            texture_binding_view_dimension: None,
        })
    });
    let seen = targets
        .each_ref()
        .map(|t| t.create_view(&Default::default()));
    let shots: Vec<_> = views
        .iter()
        .zip(&seen)
        .map(|(view, target)| Shot {
            view: *view,
            target,
            size: SIZE,
        })
        .collect();
    let mut orders = gpu.device.create_command_encoder(&Default::default());
    stage.draw(gpu, &mut orders, &shots, now);
    if let Some(late) = late {
        stage.late(gpu, &late);
    }
    let out: Vec<_> = targets
        .iter()
        .map(|texture| {
            let buffer = gpu.device.create_buffer(&wgpu::BufferDescriptor {
                label: None,
                size: u64::from(SIZE[0] * SIZE[1] * 4),
                usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                mapped_at_creation: false,
            });
            let layout = wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(SIZE[0] * 4),
                rows_per_image: None,
            };
            let to = wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout,
            };
            orders.copy_texture_to_buffer(texture.as_image_copy(), to, extent);
            buffer
        })
        .collect();
    gpu.queue.submit([orders.finish()]);
    stage.sent(gpu);
    out.iter()
        .map(|buffer| {
            buffer.map_async(wgpu::MapMode::Read, .., |_| {});
            gpu.device
                .poll(wgpu::PollType::wait_indefinitely())
                .expect("done");
            buffer.get_mapped_range(..).expect("mapped").to_vec()
        })
        .collect()
}

#[test]
fn a_late_pose_shows_in_the_same_frame() {
    let Some(gpu) = gpu() else { return };
    let seat = View {
        at: vec3(0.0, 0.6, 0.8),
        ..level()
    };
    // The table, and water, whose mirrored pictures move with the eyes too.
    let coast = water::Kind::ALL[0];
    let mut table = Table::new();
    let mut pond = water::Small::new(coast);
    let scenes: [(&mut dyn Scene, View); 2] = [(&mut table, seat), (&mut pond, coast.view(1.0))];
    for (scene, seat) in scenes {
        let moment = Moment::of(scene, 2);
        let early = fake::eyes(&seat, Vec3::ZERO, Quat::from_rotation_x(-0.4));
        let true_ = fake::eyes(
            &seat,
            vec3(0.05, 0.0, 0.0),
            Quat::from_rotation_x(-0.55) * Quat::from_rotation_y(0.2),
        );
        let draw = |views, late| {
            let mut stage = stage(&gpu, moment.scene, Quality::HIGH);
            drawn(&gpu, &mut stage, views, late, &moment.now())
        };
        let (wanted, late) = (draw(true_, None), draw(early, Some(true_)));
        assert!(wanted != draw(early, None));
        assert!(late == wanted, "the late pose did not arrive");
    }
}

/// Ground and plants are chosen by what the eyes see: the choice has to last for a head that
/// turns fast (300 degrees a second, a frame and a half) after it.
#[test]
fn a_late_turn_finds_the_land_there() {
    let Some(gpu) = gpu() else { return };
    let grass = field::plant(Form::Grass, 0.5, 0.4);
    let mut field = Field::new(Land::new(64.0, 0.5, |_| 0.0, vec![grass]));
    let moment = Moment::of(&mut field, 1);
    let seat = View {
        at: vec3(0.0, 1.6, 0.0),
        ..level()
    };
    let mut stage = stage(&gpu, moment.scene, Quality::PLAIN);
    let mut draw = |views, late| drawn(&gpu, &mut stage, views, late, &moment.now());
    let mut missing = 0;
    // All around: whether a tile's edge lies at the picture's hangs on the way looked.
    for way in 0..12 {
        let turned = |by: f32| {
            let way = way as f32 * std::f32::consts::TAU / 12.0;
            fake::eyes(&seat, Vec3::ZERO, Quat::from_rotation_y(way + by))
        };
        let early = turned(0.0);
        for true_ in [turned(-0.08), turned(0.08)] {
            let (wanted, late) = (draw(true_, None), draw(early, Some(true_)));
            let pixels = wanted.iter().flatten().zip(late.iter().flatten());
            missing += pixels.filter(|(a, b)| a != b).count();
        }
    }
    assert_eq!(missing, 0, "colours without their land");
}

#[test]
fn the_rim_no_lens_shows_stays_dark() {
    let Some(gpu) = gpu() else { return };
    let mut table = Table::new();
    let moment = Moment::of(&mut table, 2);
    let seat = View {
        at: vec3(0.0, 0.6, 0.8),
        ..level()
    };
    let eyes = fake::eyes(&seat, Vec3::ZERO, Quat::from_rotation_x(-0.6));
    for quality in TIERS {
        let mut stage = stage(&gpu, moment.scene, quality);
        let open = drawn(&gpu, &mut stage, eyes, None, &moment.now());
        stage.hide(&gpu, 0, eyes[0].lens, &fake::hidden(eyes[0].lens));
        let masked = drawn(&gpu, &mut stage, eyes, None, &moment.now());

        // The left eye's corner is dark, its middle as it was; the right eye is untouched.
        let at = |x: u32, y: u32| ((y * SIZE[0] + x) * 4) as usize;
        for (x, y) in [(1, 1), (SIZE[0] - 2, 1), (1, SIZE[1] - 2)] {
            assert!(
                masked[0][at(x, y)..][..3].iter().all(|&v| v < 6),
                "{quality:?}"
            );
        }
        assert!(open[0][at(1, SIZE[1] - 2)..][..3].iter().any(|&v| v >= 6));
        let centre = at(SIZE[0] / 2, SIZE[1] / 2);
        let off = (0..3)
            .map(|c| masked[0][centre + c].abs_diff(open[0][centre + c]))
            .max();
        assert!(off <= Some(3), "{quality:?}: the middle changed by {off:?}");
        assert!(masked[1] == open[1]);
    }
}

/// A hand at `at` that points at `aim`.
fn hand(at: Vec3, aim: Vec3, trigger: Button) -> Option<Hand> {
    Some(Hand {
        at,
        turned: Quat::from_rotation_arc(Vec3::NEG_Z, (aim - at).normalize()),
        trigger,
        grip: Button::Up,
    })
}

const LEFT: Vec3 = vec3(-0.3, 0.5, 0.6);
const RIGHT: Vec3 = vec3(0.3, 0.5, 0.6);
const DIE: usize = 5;
const RECORD: usize = 3;

struct Play {
    table: Table,
    hands: Hands,
}

impl Play {
    fn new() -> Self {
        Self {
            table: Table::new(),
            hands: Hands::default(),
        }
    }

    fn frame(&mut self, hands: [Option<Hand>; 2]) -> [Touch; 2] {
        let touches = self
            .hands
            .step(hands, self.table.picker(), Table::role, FRAME);
        self.table.grabbed(&hands, &touches);
        self.table.step(FRAME, &Ear::default().sound);
        touches
    }

    fn at(&self, thing: usize) -> Vec3 {
        self.table.things[thing].at
    }
}

fn buzzes(touches: [Touch; 2]) -> [Option<Buzz>; 2] {
    touches.map(|t| t.buzz)
}

#[test]
fn two_hands_take_two_things_and_let_them_fall() {
    use Button::{Down, Up};
    let mut play = Play::new();
    let (die, record) = (play.at(DIE), play.at(RECORD));
    let (die_id, record_id) = (play.table.things[DIE].id, play.table.things[RECORD].id);
    let hands = |a, b| [hand(LEFT, die, a), hand(RIGHT, record, b)];

    let first = play.frame(hands(Up, Up));
    assert_eq!(buzzes(first), [Some(Buzz::Over); 2]);
    assert_eq!(
        first.map(|t| t.over.map(|h| h.id())),
        [Some(die_id), Some(record_id)]
    );
    assert_eq!(
        buzzes(play.frame(hands(Up, Up))),
        [None; 2],
        "one buzz an arrival"
    );

    let taken = play.frame(hands(Down, Down));
    assert_eq!(buzzes(taken), [Some(Buzz::Taken); 2]);
    assert_eq!(
        taken.map(|t| t.held.map(|h| h.id)),
        [Some(die_id), Some(record_id)]
    );

    // Both hands go up and apart, the wrists as they were.
    let lifted = [(-0.1, 0.2), (0.1, 0.15)];
    let mut moved = hands(Down, Down);
    for (hand, (x, y)) in moved.iter_mut().zip(lifted) {
        if let Some(hand) = hand {
            hand.at += vec3(x, y, 0.0);
        }
    }
    play.frame(moved);
    assert!(
        play.at(DIE).distance(die + vec3(-0.1, 0.2, 0.0)) < 1e-3,
        "{}",
        play.at(DIE)
    );
    assert!(
        play.at(RECORD).distance(record + vec3(0.1, 0.15, 0.0)) < 1e-3,
        "{}",
        play.at(RECORD)
    );

    // The left lets go; the right is lost.
    let mut let_go = moved;
    if let Some(left) = &mut let_go[0] {
        left.trigger = Up;
    }
    assert_eq!(play.frame(let_go)[0].buzz, Some(Buzz::Let));
    let lost = play.frame([let_go[0], None]);
    assert!(lost[1].held.is_none() && lost[1].buzz.is_none());
    for _ in 0..180 {
        play.frame([let_go[0], None]);
    }
    for thing in [DIE, RECORD] {
        assert_eq!(
            play.at(thing).y,
            play.table.things[thing].rest,
            "still in the air"
        );
    }

    // Found again with the trigger down: nothing is taken until it is pressed anew.
    let die = play.at(DIE);
    let back = |b| [None, hand(RIGHT, die, b)];
    assert!(play.frame(back(Down))[1].held.is_none());
    assert!(play.frame(back(Down))[1].held.is_none());
    play.frame(back(Up));
    assert!(play.frame(back(Down))[1].held.is_some());
}

#[test]
fn one_hand_takes_a_thing_over_from_the_other() {
    use Button::{Down, Up};
    let mut play = Play::new();
    let die = play.at(DIE);
    let hands = |a, b| [hand(LEFT, die, a), hand(RIGHT, die, b)];
    play.frame(hands(Up, Up));
    play.frame(hands(Down, Up));
    let over = play.frame(hands(Down, Down));
    assert!(over[0].held.is_none() && over[1].held.is_some());
    assert_eq!(buzzes(over), [Some(Buzz::Let), Some(Buzz::Taken)]);
    // The first does not snatch it back while its trigger stays down.
    assert!(play.frame(hands(Down, Down))[0].held.is_none());
}

#[test]
fn the_ride_does_not_flash_in_either_eye() {
    let Some(gpu) = gpu() else { return };
    let eyes = fake::eyes(&Ride::seat(), Vec3::ZERO, Quat::IDENTITY);
    for (kind, quality) in Kind::ALL
        .into_iter()
        .zip([Quality::HIGH, Quality::LOW, Quality::PLAIN])
    {
        let mut ride = riding(kind, Motion::Full);
        let mut stage = stage(&gpu, &ride, quality);
        let mut ear = Ear::default();
        let mut seen = [Vec::new(), Vec::new()];
        for frame in 0..60 {
            pound(&mut ear, frame as f32 * FRAME);
            let setting = ride.step(FRAME, &ear.sound);
            let now = Now {
                props: ride.props(),
                setting: &setting,
                sound: &ear.sound,
                time: ride.time(),
            };
            let pictures = still(&gpu, &mut stage, &eyes, [96, 96], &now).expect("a picture");
            for (all, picture) in seen.iter_mut().zip(pictures) {
                all.push(luminance(&picture));
            }
        }
        for (eye, lights) in seen.iter().enumerate() {
            let worst = worst_swing(lights);
            assert!(worst < MOST, "{kind:?}, eye {eye}: {worst}");
        }
    }
}
