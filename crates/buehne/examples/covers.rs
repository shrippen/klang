//! A wall of a few hundred covers, one of them near, a crate seen at a slant and titles, all
//! painted here: for looking at pictures in a scene, and for measuring what they cost.
//!
//!   cargo run --release -p klang-buehne --example covers -- <folder>
// An example that reports numbers prints them.
#![allow(clippy::print_stdout)]

use std::borrow::Cow;
use std::path::Path;
use std::time::Instant;

use klang_buehne::air::{Air, Haze};
use klang_buehne::glam::{Affine3A, Quat, Vec2, Vec3, Vec4, vec2, vec3};
use klang_buehne::gpu::Gpu;
use klang_buehne::light::Sun;
use klang_buehne::mesh::{Mesh, hash};
use klang_buehne::picture::Picture;
use klang_buehne::props::{Layer, Props, Thing};
use klang_buehne::quality::Quality;
use klang_buehne::scene::{OWN, Scene, Setting};
use klang_buehne::sound::{Ear, Sound};
use klang_buehne::stage::{Now, Stage};
use klang_buehne::still::still;
use klang_buehne::view::{Lens, View};

const SIZE: [u32; 2] = [1600, 900];
/// Side of a generated cover, as the player's are.
const COVER: u32 = 600;
const COLUMNS: u32 = 24;
const ROWS: u32 = 12;
const WALL: u32 = COLUMNS * ROWS;
/// Records standing in the crate.
const CRATE: u32 = 14;
/// The cover pulled out, and one that never arrives.
const NEAR: u32 = 7;
const LOST: u32 = 67;
/// Titles come after the covers.
const TITLES: u32 = 1000;
const WORDS: [&str; 4] = [
    "NACHTZUG NACH WEIMAR",
    "QUIET HARBOUR",
    "KUPFER UND KOHLE",
    "STERNBILD DES FUCHSES",
];

/// What a thing is.
#[derive(Clone, Copy)]
enum Kind {
    Cover,
    Title,
}

struct Shelf {
    props: Props,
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

fn thing(kind: Kind, id: u32, at: Vec3, size: Vec2, tip: f32) -> Thing {
    let by =
        Affine3A::from_scale_rotation_translation(size.extend(1.0), Quat::from_rotation_x(tip), at);
    Thing::new(by, Vec3::ONE)
        .kind(kind as u32 as f32)
        .seed(id as f32)
}

impl Shelf {
    fn new() -> Self {
        let mut things = Vec::new();
        for i in 0..WALL {
            let (x, y) = ((i % COLUMNS) as f32, (i / COLUMNS) as f32);
            let at = vec3((x - 11.5) * 0.19, 1.16 - y * 0.19, -3.0);
            if i != NEAR {
                things.push(thing(Kind::Cover, i, at, Vec2::splat(0.17), 0.0));
            }
        }
        let near = vec3(-0.42, 0.07, -1.2);
        things.push(thing(Kind::Cover, NEAR, near, Vec2::splat(0.8), 0.0));
        for i in 0..CRATE {
            let at = vec3(0.62, -0.62 + i as f32 * 0.012, -1.5 - i as f32 * 0.07);
            let id = WALL + i;
            things.push(thing(Kind::Cover, id, at, Vec2::splat(0.55), -0.95));
        }
        let title =
            |i: u32, at, wide: f32| thing(Kind::Title, TITLES + i, at, vec2(wide, wide / 8.0), 0.0);
        things.push(title(0, vec3(-0.42, -0.43, -1.19), 0.95));
        things.push(title(1, vec3(0.55, 0.28, -1.4), 0.7));
        things.push(title(2, vec3(0.55, 0.14, -1.4), 0.35));
        things.push(title(3, vec3(0.55, 0.07, -1.4), 0.18));

        let mut props = Props::default();
        props.add(0, Layer::Bare, face(), things);
        Self { props }
    }
}

/// A missing cover shows a hatched card of the scene's own; titles get a dark outline and a
/// glow.
const SHADER: &str = "
    fn bend(at: vec3f, c: Corner) -> vec3f { return at; }
    fn surface(p: Point) -> Stuff {
        let id = u32(p.stuff.w + .5);
        let uv = vec2f(p.uv.x, 1. - p.uv.y);
        let cover = picture(id, uv);
        let fill = ink(id, uv, 0.);
        let rim = ink(id, uv, .06);
        let gap = ink_gap(id, uv);
        if p.stuff.z > .5 {
            let halo = exp(-max(gap, 0.) * 22.) * .25 * (1. - rim);
            let glow = vec3f(.95, .85, .6) * fill + vec3f(1., .25, .05) * halo;
            return Stuff(vec3f(0.), 1., 0., glow + vec3f(.012) * (1. - fill), p.normal);
        }
        let card = vec3f(.05 + .08 * step(.5, fract((uv.x + uv.y) * 8.)));
        let colour = select(card, cover.rgb, cover.a > 0.);
        return Stuff(colour * .5, .7, 0., colour * .35, p.normal);
    }
    fn sheet(p: Point) -> vec4f { return vec4f(0.); }
    fn sky(way: vec3f) -> vec3f { return vec3f(.004, .004, .007); }
    fn glance(way: vec3f) -> vec3f { return sky(way); }
    fn spark(i: u32) -> Spark { return Spark(vec3f(0.), 0., vec3f(0.)); }
";

impl Scene for Shelf {
    fn shader(&self) -> Cow<'static, str> {
        SHADER.into()
    }

    fn props(&self) -> &Props {
        &self.props
    }

    fn step(&mut self, _: f32, _: &Sound) -> Setting {
        Setting {
            sun: Sun {
                way: vec3(0.3, 0.6, 1.0),
                colour: Vec3::splat(1.2),
                beams: 0.0,
                about: vec3(0.0, 0.0, -2.0),
                radius: 4.0,
            },
            sky: Vec3::splat(0.3),
            ground: Vec3::splat(0.15),
            lamps: Vec::new(),
            own: [Vec4::ZERO; OWN],
            hidden: 0,
            dry: 0,
            sparks: 0,
            close: [NEAR].into_iter().chain(WALL..WALL + 7).collect(),
            exposure: 1.0,
            bloom: 0.04,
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

/// A pattern of its own for each id: ground, a sun or a disc, stripes, fine rings and lines.
fn cover(id: u32) -> Vec<u8> {
    let n = id as f32;
    let pick = |k: f32| {
        let hue = |shift: f32| (hash(n * k + shift) * 200.0 + 30.0) as u8;
        [hue(0.1), hue(0.4), hue(0.7)]
    };
    let [ground, disc, bar] = [pick(3.0), pick(5.0), pick(7.0)];
    let middle = vec2(0.3 + 0.4 * hash(n * 11.0), 0.3 + 0.4 * hash(n * 13.0));
    let slant = hash(n * 17.0) * 3.0 - 1.5;
    let mut out = Vec::with_capacity((COVER * COVER * 4) as usize);
    for y in 0..COVER {
        for x in 0..COVER {
            let p = vec2(x as f32, y as f32) / COVER as f32;
            let far = p.distance(middle);
            let mut colour = ground.map(|c| (f32::from(c) * (1.1 - 0.5 * p.y)) as u8);
            if far < 0.26 {
                colour = disc;
                // Grooves two pixels apart: they show whether the picture is sharp.
                if far < 0.2 && (far * COVER as f32) as u32 % 4 < 2 {
                    colour = colour.map(|c| c / 3);
                }
            }
            if (p.y - 0.72 - slant * (p.x - 0.5) * 0.2).abs() < 0.07 {
                colour = bar;
            }
            if x < 8 || y < 8 || x >= COVER - 8 || y >= COVER - 8 || (x % 50 == 0 && y < 90) {
                colour = [235, 230, 215];
            }
            out.extend([colour[0], colour[1], colour[2], 255]);
        }
    }
    out
}

/// Letters of a sign painter: strokes through points on a grid 4 wide and 6 high.
const GLYPHS: [&str; 26] = [
    "06 02 20 42 46,04 44",
    "00 06 36 45 44 33 03,00 30 41 42 33",
    "41 30 10 01 05 16 36 45",
    "00 06 26 44 42 20 00",
    "40 00 06 46,03 33",
    "40 00 06,03 33",
    "41 30 10 01 05 16 36 45 43 23",
    "00 06,40 46,03 43",
    "10 30,20 26,16 36",
    "40 45 36 16 05",
    "00 06,40 04,13 46",
    "00 06 46",
    "06 00 23 40 46",
    "06 00 46 40",
    "10 30 41 45 36 16 05 01 10",
    "06 00 30 41 42 33 03",
    "10 30 41 45 36 16 05 01 10,24 46",
    "06 00 30 41 42 33 03,23 46",
    "41 30 10 01 02 13 33 44 45 36 16 05",
    "00 40,20 26",
    "00 05 16 36 45 40",
    "00 26 40",
    "00 16 23 36 40",
    "00 46,40 06",
    "00 23 40,23 26",
    "00 40 06 46",
];

/// The strokes of `words`, in pixels of a picture `size`.
fn strokes(words: &str, size: [u32; 2]) -> Vec<[Vec2; 2]> {
    let [wide, high] = size.map(|n| n as f32);
    let step = ((wide - 40.0) / words.len() as f32).min(high * 0.55);
    let cell = vec2(step / 5.5, high * 0.6 / 6.0);
    let start = vec2((wide - step * words.len() as f32) / 2.0, high * 0.2);
    let mut out = Vec::new();
    for (i, letter) in words.bytes().enumerate() {
        let Some(glyph) = GLYPHS.get(usize::from(letter.wrapping_sub(b'A'))) else {
            continue;
        };
        let at = |point: &str| {
            let n: Vec<f32> = point.bytes().map(|b| f32::from(b - b'0')).collect();
            start + vec2(i as f32 * step, 0.0) + vec2(n[0], n[1]) * cell
        };
        for line in glyph.split(',') {
            let points: Vec<Vec2> = line.split(' ').map(at).collect();
            out.extend(points.windows(2).map(|w| [w[0], w[1]]));
        }
    }
    out
}

/// Coverage of `words` drawn with round strokes.
fn title(words: &str, size: [u32; 2]) -> Vec<u8> {
    let lines = strokes(words, size);
    let thick = size[1] as f32 * 0.045;
    let mut out = Vec::with_capacity((size[0] * size[1]) as usize);
    for y in 0..size[1] {
        for x in 0..size[0] {
            let p = vec2(x as f32 + 0.5, y as f32 + 0.5);
            let far = lines.iter().fold(f32::MAX, |best, [a, b]| {
                let along = ((p - *a).dot(*b - *a) / a.distance_squared(*b)).clamp(0.0, 1.0);
                best.min(p.distance(a.lerp(*b, along)))
            });
            out.push(((thick - far + 0.5).clamp(0.0, 1.0) * 255.0) as u8);
        }
    }
    out
}

fn save(path: &Path, pixels: &[u8]) {
    let file = std::fs::File::create(path).expect("a file");
    let mut png = png::Encoder::new(file, SIZE[0], SIZE[1]);
    png.set_color(png::ColorType::Rgba);
    png.set_depth(png::BitDepth::Eight);
    let mut png = png.write_header().expect("a header");
    png.write_image_data(pixels).expect("a picture");
}

fn ms(since: Instant) -> f32 {
    since.elapsed().as_secs_f32() * 1000.0
}

/// Mean milliseconds of `times` runs.
fn mean<T>(times: u32, mut run: impl FnMut() -> T) -> f32 {
    let since = Instant::now();
    for _ in 0..times {
        std::hint::black_box(run());
    }
    ms(since) / times as f32
}

fn draw(gpu: &Gpu, stage: &mut Stage, shelf: &mut Shelf, size: [u32; 2]) -> Vec<u8> {
    let sound = Ear::default().sound;
    let setting = shelf.step(0.0, &sound);
    let now = Now {
        props: shelf.props(),
        setting: &setting,
        sound: &sound,
        time: 0.0,
    };
    let view = View {
        at: Vec3::ZERO,
        turned: Quat::IDENTITY,
        lens: Lens::even(1.0, size[0] as f32 / size[1] as f32),
    };
    still(gpu, stage, &[view], size, &now)
        .expect("a picture")
        .remove(0)
}

/// Frames until nothing waits.
fn settle(gpu: &Gpu, stage: &mut Stage, shelf: &mut Shelf, size: [u32; 2]) -> Vec<u8> {
    let mut frame = draw(gpu, stage, shelf, size);
    while stage.queued() > 0 {
        frame = draw(gpu, stage, shelf, size);
    }
    frame
}

/// A target so small that a frame costs next to nothing.
const TINY: [u32; 2] = [8, 8];

/// What a cover and a title cost, and a thousand covers take. On a stage of its own.
fn measure(gpu: &Gpu) {
    let mut shelf = Shelf {
        props: Props::default(),
    };
    let mut stage = Stage::new(gpu, &shelf, Quality::HIGH).unwrap_or_else(|why| panic!("{why}"));
    let art = cover(1);
    let words = title(WORDS[0], [1024, 128]);
    let colour = || Picture::colour(COVER, COVER, &art).expect("a cover");
    let ink = || Picture::ink(1024, 128, &words).expect("a title");
    println!("cover 600x600 made ready: {:.1} ms", mean(20, colour));
    println!("title 1024x128 with its field: {:.1} ms", mean(20, ink));

    for (name, id, picture) in [("cover", NEAR, colour()), ("title", TITLES, ink())] {
        stage.picture(id, picture.clone()).expect("room");
        settle(gpu, &mut stage, &mut shelf, TINY);
        let idle = mean(30, || draw(gpu, &mut stage, &mut shelf, TINY));
        let upload = mean(30, || {
            stage.picture(id, picture.clone()).expect("room");
            draw(gpu, &mut stage, &mut shelf, TINY)
        });
        println!("{name} to the card: {:.1} ms a frame more", upload - idle);
    }

    let ready = colour();
    let mut taken = 0;
    while taken < 1000 && stage.picture(taken, ready.clone()).is_ok() {
        taken += 1;
    }
    let since = Instant::now();
    let mut frames = 0;
    while stage.queued() > 0 {
        draw(gpu, &mut stage, &mut shelf, TINY);
        frames += 1;
    }
    println!("{taken} covers: {frames} frames, {:.0} ms", ms(since));
    println!(
        "pictures on the card: {:.1} MB",
        stage.picture_bytes() as f64 / 1e6
    );
}

fn main() {
    let folder = std::env::args().nth(1).expect("a folder");
    let gpu = Gpu::own().expect("a Vulkan driver");
    let mut shelf = Shelf::new();
    let mut stage = Stage::new(&gpu, &shelf, Quality::HIGH).unwrap_or_else(|why| panic!("{why}"));
    for id in (0..WALL + CRATE).filter(|id| *id != LOST) {
        let picture = Picture::colour(COVER, COVER, &cover(id)).expect("a cover");
        stage.picture(id, picture).expect("room");
    }
    for (i, words) in (0..).zip(WORDS) {
        let picture = Picture::ink(1024, 128, &title(words, [1024, 128])).expect("a title");
        stage.picture(TITLES + i, picture).expect("room");
    }
    settle(&gpu, &mut stage, &mut shelf, SIZE);
    // What the stage wants fine, the app hands in again.
    for id in stage.wanted() {
        let picture = Picture::colour(COVER, COVER, &cover(id)).expect("a cover");
        stage.picture(id, picture).expect("room");
    }
    let frame = settle(&gpu, &mut stage, &mut shelf, SIZE);
    save(&Path::new(&folder).join("covers.png"), &frame);
    println!(
        "this wall: {:.1} MB, wanted {:?}",
        stage.picture_bytes() as f64 / 1e6,
        stage.wanted()
    );
    measure(&gpu);
}
