//! Pictures in a scene: a flat wall of them, looked at head on. Runs on any Vulkan driver
//! (`common::gpu`).

mod common;

use std::borrow::Cow;

use common::develop::{decode, encode, shown as developed, unmapped};
use common::gpu;
use klang_buehne::glam::{Affine3A, Quat, Vec3, Vec4, vec2, vec3};
use klang_buehne::gpu::Gpu;
use klang_buehne::light::{Fog, Sun};
use klang_buehne::mesh::Mesh;
use klang_buehne::picture::{IDS, Picture, Refused};
use klang_buehne::props::{Layer, Props, Thing};
use klang_buehne::quality::Quality;
use klang_buehne::scene::{OWN, Scene, Setting};
use klang_buehne::sound::{Ear, Sound};
use klang_buehne::stage::{Now, Stage};
use klang_buehne::still::still;
use klang_buehne::view::{Lens, View};

const SIZE: [u32; 2] = [600, 400];
/// Half the height of the view at the wall, one metre away.
const HALF: f32 = 0.5;
/// Nothing but what a thing shows of itself.
const PLAINLY: Quality = Quality {
    samples: 1,
    air: 0,
    spots: 0,
    sparks: 0.0,
    ..Quality::HIGH
};

/// Shows the picture of `seed` on each thing: in colour (`kind` 0), its letters (1), its
/// letters' outline (2). What is missing shows as magenta.
const SHADER: &str = "
    fn bend(at: vec3f, c: Corner) -> vec3f { return at; }
    fn surface(p: Point) -> Stuff {
        let id = u32(p.stuff.w + .5);
        let uv = vec2f(p.uv.x, 1. - p.uv.y);
        let colour = picture(id, uv);
        let fill = ink(id, uv, 0.);
        let edge = ink(id, uv, .08) - fill;
        var glow = select(vec3f(1., 0., 1.), colour.rgb, colour.a > 0.);
        if p.stuff.z > .5 { glow = vec3f(fill); }
        if p.stuff.z > 1.5 { glow = vec3f(edge); }
        return Stuff(vec3f(0.), 1., 0., glow, p.normal);
    }
    fn sheet(p: Point) -> vec4f { return vec4f(0.); }
    fn sky(way: vec3f) -> vec3f { return vec3f(0.); }
    fn glance(way: vec3f) -> vec3f { return vec3f(0.); }
    fn spark(i: u32) -> Spark { return Spark(vec3f(0.), 0., vec3f(0.)); }
";

/// Rectangles of the window, in pixels: left, top, width, height.
struct Wall {
    props: Props,
    close: Vec<u32>,
}

#[derive(Clone, Copy)]
struct Place {
    id: u32,
    kind: u32,
    at: [f32; 4],
}

fn colours(id: u32, at: [f32; 4]) -> Place {
    Place { id, kind: 0, at }
}

fn face() -> Mesh {
    let mut mesh = Mesh::default();
    mesh.face([
        vec3(-0.5, -0.5, 0.0),
        vec3(0.5, -0.5, 0.0),
        vec3(0.5, 0.5, 0.0),
        vec3(-0.5, 0.5, 0.0),
    ]);
    mesh
}

impl Wall {
    fn new(places: &[Place]) -> Self {
        let pixel = 2.0 * HALF / SIZE[1] as f32;
        let things = places.iter().map(|p| {
            let [left, top, wide, high] = p.at;
            let middle = vec2(left + wide / 2.0, top + high / 2.0) - vec2(300.0, 200.0);
            let by = Affine3A::from_scale_rotation_translation(
                vec3(wide * pixel, high * pixel, 1.0),
                Quat::IDENTITY,
                vec3(middle.x * pixel, -middle.y * pixel, -1.0),
            );
            Thing::new(by, Vec3::ONE)
                .kind(p.kind as f32)
                .seed(p.id as f32)
        });
        let mut props = Props::default();
        props.add(0, Layer::Bare, face(), things.collect());
        Self {
            props,
            close: Vec::new(),
        }
    }
}

impl Scene for Wall {
    fn shader(&self) -> Cow<'static, str> {
        SHADER.into()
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
            close: self.close.clone(),
            exposure: 1.0,
            bloom: 0.0,
            air: Default::default(),
        }
    }
}

struct Shown {
    gpu: Gpu,
    wall: Wall,
    stage: Stage,
}

fn shown(places: &[Place]) -> Option<Shown> {
    let gpu = gpu()?;
    let wall = Wall::new(places);
    let stage = Stage::new(&gpu, &wall, PLAINLY).unwrap_or_else(|why| panic!("{why}"));
    Some(Shown { gpu, wall, stage })
}

impl Shown {
    /// One frame.
    fn draw(&mut self) -> Vec<u8> {
        let sound = Ear::default().sound;
        let setting = self.wall.step(0.0, &sound);
        let now = Now {
            props: self.wall.props(),
            setting: &setting,
            sound: &sound,
            time: 0.0,
        };
        let view = View {
            at: Vec3::ZERO,
            turned: Quat::IDENTITY,
            lens: Lens::even(2.0 * HALF.atan(), SIZE[0] as f32 / SIZE[1] as f32),
        };
        still(&self.gpu, &mut self.stage, &[view], SIZE, &now)
            .expect("a picture")
            .remove(0)
    }

    /// Frames until all pictures are on the card.
    fn settled(&mut self) -> Vec<u8> {
        for _ in 0..100 {
            let frame = self.draw();
            if self.stage.queued() == 0 {
                return frame;
            }
        }
        panic!("{} pictures still wait", self.stage.queued());
    }

    fn put(&mut self, id: u32, picture: Picture) {
        self.stage.picture(id, picture).expect("room");
    }
}

// ---- reading a frame back -------------------------------------------------------------

/// A pixel of the picture without its darkened corners, linear light of the screen.
fn screen(frame: &[u8], x: u32, y: u32) -> [f32; 3] {
    let at = vec2(x as f32 + 0.5, y as f32 + 0.5) / vec2(SIZE[0] as f32, SIZE[1] as f32);
    let dim = 1.0 - (at - 0.5).length_squared() * 0.55;
    let i = ((y * SIZE[0] + x) * 4) as usize;
    [0, 1, 2].map(|c| decode((f32::from(frame[i + c]) / 255.0 / dim).min(1.0)))
}

/// The light a thing gave off at a pixel, as sRGB bytes: the development undone. Good for
/// greys alone: of other colours the curve loses too much.
fn given(frame: &[u8], x: u32, y: u32) -> [f32; 3] {
    let light = unmapped(Vec3::from(screen(frame, x, y)));
    light.to_array().map(|v| encode(v.clamp(0.0, 1.0)) * 255.0)
}

/// Levels of the screen a colour may be off: grain and rounding.
const OFF: f32 = 4.0;

/// Whether the pixel shows a thing that gives off the sRGB colour `want`: both as the
/// screen has them. Only its grain is left, a level or two.
fn shows(frame: &[u8], x: u32, y: u32, want: [u8; 3]) -> bool {
    let got = screen(frame, x, y).map(|v| encode(v) * 255.0);
    let light = want.map(|w| decode(f32::from(w) / 255.0));
    let wanted = developed(Vec3::from(light));
    got.iter().zip(wanted).all(|(g, w)| (g - w).abs() <= OFF)
}

/// Magenta: the scene's own stand-in.
fn missing(frame: &[u8], x: u32, y: u32) -> bool {
    shows(frame, x, y, [255, 0, 255])
}

#[track_caller]
fn expect(frame: &[u8], x: u32, y: u32, want: [u8; 3]) {
    let i = ((y * SIZE[0] + x) * 4) as usize;
    let got = &frame[i..i + 3];
    assert!(
        shows(frame, x, y, want),
        "at {x},{y}: {got:?} is not {want:?} developed"
    );
}

/// Every pixel of a rectangle, its very edges included.
#[track_caller]
fn filled(frame: &[u8], at: [f32; 4], want: [u8; 3]) {
    let [left, top, wide, high] = at.map(|v| v as u32);
    for y in top..top + high {
        for x in left..left + wide {
            expect(frame, x, y, want);
        }
    }
}

// ---- pictures -------------------------------------------------------------------------

fn flat(width: u32, height: u32, colour: [u8; 3]) -> Picture {
    painted(width, height, |_, _| colour)
}

fn painted(width: u32, height: u32, colour: impl Fn(u32, u32) -> [u8; 3]) -> Picture {
    let pixels: Vec<u8> = (0..height)
        .flat_map(|y| (0..width).map(move |x| (x, y)))
        .flat_map(|(x, y)| {
            let [r, g, b] = colour(x, y);
            [r, g, b, 255]
        })
        .collect();
    Picture::colour(width, height, &pixels).expect("a picture")
}

fn letters(width: u32, height: u32, covered: impl Fn(u32, u32) -> u8) -> Picture {
    let pixels: Vec<u8> = (0..height)
        .flat_map(|y| (0..width).map(move |x| (x, y)))
        .map(|(x, y)| covered(x, y))
        .collect();
    Picture::ink(width, height, &pixels).expect("a picture")
}

/// A colour of its own for each of 729 pictures.
fn own_colour(id: u32) -> [u8; 3] {
    [id / 81, id / 9 % 9, id % 9].map(|level| (40 + 22 * level) as u8)
}

// ---- tests ----------------------------------------------------------------------------

#[test]
fn every_thing_shows_its_own_picture_of_six_hundred() {
    let places: Vec<_> = (0..600)
        .map(|i| colours(i, [(i % 30 * 20) as f32, (i / 30 * 20) as f32, 20.0, 20.0]))
        .collect();
    let Some(mut s) = shown(&places) else { return };
    // Ids in no order of the things, some close and most not.
    s.wall.close = vec![599, 0, 77];
    for i in (0..600).rev() {
        s.put(i, flat(16, 16, own_colour(i)));
    }
    let frame = s.settled();
    for i in 0..600 {
        expect(&frame, i % 30 * 20 + 10, i / 30 * 20 + 10, own_colour(i));
    }
}

#[test]
fn a_missing_picture_is_the_scenes_to_show() {
    let at = [100.0, 100.0, 200.0, 200.0];
    let beside = [320.0, 100.0, 200.0, 200.0];
    let Some(mut s) = shown(&[colours(5, at), colours(6, beside)]) else {
        return;
    };
    let bare = s.draw();
    assert!(missing(&bare, 200, 200) && missing(&bare, 420, 200));
    // Only the other one is there: nothing of it shows on the first.
    s.put(6, flat(300, 300, [40, 200, 90]));
    let frame = s.settled();
    assert!(missing(&frame, 200, 200));
    expect(&frame, 420, 200, [40, 200, 90]);
}

#[test]
fn a_replaced_or_removed_picture_leaves_nothing() {
    // Magnified, about as large, and far smaller than it is kept.
    let places = [
        colours(1, [20.0, 20.0, 320.0, 320.0]),
        colours(1, [360.0, 20.0, 90.0, 90.0]),
        colours(1, [480.0, 20.0, 11.0, 11.0]),
        colours(1, [360.0, 200.0, 200.0, 60.0]),
    ];
    let Some(mut s) = shown(&places) else { return };
    s.wall.close = vec![1];
    s.put(1, flat(900, 900, [200, 40, 40]));
    let first = s.settled();
    for p in places {
        filled(&first, p.at, [200, 40, 40]);
    }

    // Smaller and of another shape: the old one's rest must not show along its edges.
    s.put(1, flat(70, 30, [40, 90, 200]));
    let second = s.settled();
    for p in places {
        filled(&second, p.at, [40, 90, 200]);
    }

    s.stage.forget(1);
    let gone = s.draw();
    for p in places {
        assert!(missing(&gone, p.at[0] as u32 + 4, p.at[1] as u32 + 4));
    }

    // Its room goes to another, whose edges are its own.
    s.put(1, flat(5, 9, [90, 200, 40]));
    let third = s.settled();
    for p in places {
        filled(&third, p.at, [90, 200, 40]);
    }
}

#[test]
fn a_neighbours_colour_does_not_bleed_in() {
    let places: Vec<_> = (0..8)
        .map(|i| colours(i, [(i * 30) as f32, 10.0, 25.0, 25.0]))
        .collect();
    let Some(mut s) = shown(&places) else { return };
    for i in 0..8 {
        s.put(
            i,
            flat(
                200,
                120,
                if i % 2 == 0 {
                    [220, 40, 40]
                } else {
                    [40, 220, 40]
                },
            ),
        );
    }
    let frame = s.settled();
    for i in 0..8 {
        let want = if i % 2 == 0 {
            [220, 40, 40]
        } else {
            [40, 220, 40]
        };
        filled(&frame, places[i as usize].at, want);
    }
}

#[test]
fn shrinking_keeps_the_brightness() {
    // A board of black and white squares: half the light, which is 188 in sRGB.
    let sizes = [400.0, 130.0, 40.0, 6.0];
    let places = [
        colours(3, [0.0, 0.0, sizes[1], sizes[1]]),
        colours(3, [140.0, 0.0, sizes[2], sizes[2]]),
        colours(3, [200.0, 0.0, sizes[3], sizes[3]]),
    ];
    let Some(mut s) = shown(&places) else { return };
    for close in [vec![3], Vec::new()] {
        s.wall.close = close;
        s.put(
            3,
            painted(512, 512, |x, y| [if (x + y) % 2 == 0 { 255 } else { 0 }; 3]),
        );
        let frame = s.settled();
        for p in places {
            let [left, top, wide, high] = p.at.map(|v| v as u32);
            let mut sum = 0.0;
            for y in top..top + high {
                for x in left..left + wide {
                    sum += decode(given(&frame, x, y)[1] / 255.0);
                }
            }
            let mean = sum / (wide * high) as f32;
            assert!(
                (mean - 0.5).abs() < 0.04,
                "{wide} wide: {mean} of the light"
            );
        }
    }
}

/// What the pictures may take of the card at most: 200 MB.
const BUDGET: u64 = 200_000_000;

#[test]
fn a_scene_without_pictures_pays_nothing() {
    let Some(mut s) = shown(&[]) else { return };
    s.draw();
    assert_eq!(s.stage.picture_bytes(), 0);
}

#[test]
fn a_thousand_covers_and_their_titles_stay_in_budget() {
    let places = [colours(999, [0.0, 0.0, 50.0, 50.0])];
    let Some(mut s) = shown(&places) else { return };
    s.wall.close = (0..100).collect();
    for i in 0..1000 {
        s.put(i, flat(8, 8, own_colour(i % 729)));
    }
    let mut titles = 0;
    while titles < 1000 && s.stage.picture(2000 + titles, letters(8, 8, |_, _| 255)) == Ok(()) {
        titles += 1;
    }
    assert!(titles >= 100, "only {titles} titles");
    let frame = s.settled();
    expect(&frame, 25, 25, own_colour(999 % 729));
    let bytes = s.stage.picture_bytes();
    assert!(bytes > 0 && bytes < BUDGET, "{bytes} bytes");

    // Full: the next one is refused, one that goes makes room.
    let mut id = 1000;
    while id < 2000 && s.stage.picture(id, flat(8, 8, [90; 3])) == Ok(()) {
        id += 1;
    }
    assert_eq!(s.stage.picture(id, flat(8, 8, [90; 3])), Err(Refused::Full));
    assert!(id < 2000, "no end to it");
    s.stage.forget(0);
    s.put(id, flat(8, 8, [90; 3]));
    assert_eq!(
        s.stage.picture(IDS, flat(8, 8, [90; 3])),
        Err(Refused::BadId)
    );
    s.settled();
    assert!(s.stage.picture_bytes() < BUDGET);
}

#[test]
fn what_is_close_is_wanted_until_it_is_fine() {
    let Some(mut s) = shown(&[colours(0, [0.0, 0.0, 300.0, 300.0])]) else {
        return;
    };
    let quality = PLAINLY.close;
    for i in 0..quality + 2 {
        s.put(i, flat(8, 8, [90; 3]));
    }
    s.settled();
    assert!(s.stage.wanted().is_empty());
    // Two that found no fine room, and one that is not there at all.
    s.wall.close = vec![quality, quality + 1, 900];
    s.draw();
    assert_eq!(s.stage.wanted(), vec![quality, quality + 1, 900]);
    for i in s.stage.wanted() {
        s.put(i, flat(8, 8, [90; 3]));
    }
    s.settled();
    assert!(s.stage.wanted().is_empty(), "{:?}", s.stage.wanted());
}

#[test]
fn another_quality_loses_no_picture() {
    let places: Vec<_> = (0..12)
        .map(|i| colours(i, [(i * 50) as f32, 100.0, 45.0, 45.0]))
        .collect();
    let Some(mut s) = shown(&places) else { return };
    s.wall.close = (0..12).rev().collect();
    for i in 0..12 {
        s.put(i, flat(600, 600, own_colour(i * 50)));
    }
    s.settled();
    for quality in [Quality::PLAIN, PLAINLY, Quality::LOW, PLAINLY] {
        s.stage.refine(&s.gpu, quality);
        s.settled();
    }
    let frame = s.draw();
    for i in 0..12 {
        expect(&frame, i * 50 + 22, 122, own_colour(i * 50));
    }
}

#[test]
fn fine_copies_that_change_places_stay_with_their_things() {
    // Large enough to be shown from the fine copies, and few enough to fit the fewer of them.
    let places = [
        colours(0, [0.0, 0.0, 280.0, 280.0]),
        colours(1, [300.0, 0.0, 280.0, 280.0]),
    ];
    let Some(mut s) = shown(&places) else { return };
    s.wall.close = vec![1, 0];
    let halves = |id: u32| painted(600, 600, move |_, _| own_colour(id * 300 + 40));
    s.put(0, halves(0));
    s.put(1, halves(1));
    s.settled();
    s.stage.refine(
        &s.gpu,
        Quality {
            close: 4,
            ..PLAINLY
        },
    );
    let frame = s.draw();
    expect(&frame, 140, 140, own_colour(40));
    expect(&frame, 440, 140, own_colour(340));
    // What is written afterwards lands where its own thing looks.
    s.put(0, halves(2));
    let frame = s.settled();
    expect(&frame, 140, 140, own_colour(640));
    expect(&frame, 440, 140, own_colour(340));
}

#[test]
fn uploads_are_spread_over_frames() {
    let places: Vec<_> = (0..30)
        .map(|i| colours(i, [(i * 20) as f32, 0.0, 20.0, 20.0]))
        .collect();
    let Some(mut s) = shown(&places) else { return };
    s.wall.close = (0..8).collect();
    for i in 0..400 {
        s.put(i, flat(600, 600, own_colour(i)));
    }
    let mut waiting = vec![s.stage.queued()];
    let first = s.draw();
    waiting.push(s.stage.queued());
    // Not all of it in one go, and what has not come yet is missing, not black.
    assert!(missing(&first, 29 * 20 + 10, 10) || waiting[1] == 0);
    while s.stage.queued() > 0 {
        s.draw();
        waiting.push(s.stage.queued());
        assert!(waiting.len() < 100, "{waiting:?}");
    }
    assert!(waiting.len() > 3, "all at once: {waiting:?}");
    assert!(waiting.windows(2).all(|w| w[1] < w[0]), "{waiting:?}");
}

#[test]
fn the_same_input_is_the_same_picture() {
    let places = [
        colours(1, [10.0, 10.0, 301.0, 201.0]),
        Place {
            id: 2,
            kind: 1,
            at: [330.0, 10.0, 250.0, 33.0],
        },
    ];
    let twice = [(); 2].map(|()| {
        let mut s = shown(&places)?;
        s.wall.close = vec![1];
        s.put(
            1,
            painted(640, 480, |x, y| [(x % 251) as u8, (y % 241) as u8, 90]),
        );
        s.put(2, letters(200, 30, |x, _| if x % 7 < 3 { 255 } else { 0 }));
        Some(s.settled())
    });
    assert!(twice[0] == twice[1], "two stages, two pictures");
}

/// How many pixels an edge takes from a tenth to nine tenths, along a row.
fn edge(frame: &[u8], row: u32, from: u32, to: u32) -> usize {
    let values: Vec<f32> = (from..to)
        .map(|x| given(frame, x, row)[1] / 255.0)
        .collect();
    let lit = values.iter().map(|&v| decode(v));
    lit.filter(|v| (0.1..0.9).contains(v)).count()
}

#[test]
fn letters_stay_sharp_magnified_four_times() {
    // A stroke 16 wide in a picture 128 by 32, shown four times as large, and a slanted one.
    let places = [
        Place {
            id: 1,
            kind: 1,
            at: [20.0, 20.0, 512.0, 128.0],
        },
        Place {
            id: 2,
            kind: 1,
            at: [20.0, 200.0, 512.0, 128.0],
        },
    ];
    let Some(mut s) = shown(&places) else { return };
    s.put(
        1,
        letters(128, 32, |x, _| if (56..72).contains(&x) { 255 } else { 0 }),
    );
    s.put(
        2,
        letters(128, 32, |x, y| {
            let off = x as f32 + 0.5 - 56.0 - (y as f32 + 0.5) / 2.0;
            (off.min(16.0 - off) + 0.5)
                .clamp(0.0, 1.0)
                .mul_add(255.0, 0.0) as u8
        }),
    );
    let frame = s.settled();
    // Full inside, empty outside, and between them no more than a pixel or so.
    for (row, middle) in [(84, 276), (264, 308)] {
        expect(&frame, middle, row, [255; 3]);
        expect(&frame, middle - 90, row, [0; 3]);
        let soft = edge(&frame, row, middle - 90, middle);
        assert!((0..=2).contains(&soft), "row {row}: {soft} pixels of edge");
    }
}

#[test]
fn small_letters_are_even_not_torn() {
    // Strokes and gaps of 4 pixels, shown at an eighth: each pixel is half covered, however
    // the picture lies on the screen's pixels.
    let strokes = |id, left: f32| Place {
        id,
        kind: 1,
        at: [left, 20.0, 128.0, 16.0],
    };
    let places = [strokes(1, 20.0), strokes(1, 200.3), strokes(1, 380.6)];
    let Some(mut s) = shown(&places) else { return };
    s.put(
        1,
        letters(1024, 128, |x, _| if x % 8 < 4 { 255 } else { 0 }),
    );
    let frame = s.settled();
    for p in places {
        let left = p.at[0].ceil() as u32 + 2;
        let seen: Vec<f32> = (left..left + 120)
            .map(|x| decode(given(&frame, x, 28)[1] / 255.0))
            .collect();
        let (low, high) = seen
            .iter()
            .fold((1.0f32, 0.0f32), |(l, h), &v| (l.min(v), h.max(v)));
        assert!(low > 0.3 && high < 0.7, "at {}: {low} to {high}", p.at[0]);
    }
}

#[test]
fn a_scene_draws_an_outline_around_letters() {
    let places = [Place {
        id: 1,
        kind: 2,
        at: [20.0, 20.0, 400.0, 200.0],
    }];
    let Some(mut s) = shown(&places) else { return };
    // A square in the middle of a picture 100 by 50, shown four times as large.
    s.put(
        1,
        letters(100, 50, |x, y| {
            let inside = (40..60).contains(&x) && (15..35).contains(&y);
            if inside { 255 } else { 0 }
        }),
    );
    let frame = s.settled();
    // The square spans 180..260, the outline is .08 of 200 pixels wide.
    expect(&frame, 220, 120, [0; 3]);
    expect(&frame, 172, 120, [255; 3]);
    expect(&frame, 150, 120, [0; 3]);
}
