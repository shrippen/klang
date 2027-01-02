//! A tree that sprouts to the music, into PNG files: things that come, grow, move and go
//! while the stage runs.
//!
//!   cargo run --release -p klang-buehne --example tree -- <folder>

use std::borrow::Cow;
use std::f32::consts::TAU;
use std::path::Path;

use klang_buehne::air::{Air, Haze};
use klang_buehne::glam::{Affine3A, Quat, Vec3, Vec4, vec2, vec3};
use klang_buehne::gpu::Gpu;
use klang_buehne::light::{Lamp, Sun};
use klang_buehne::mesh::{self, hash};
use klang_buehne::props::{Id, Layer, Props, Thing};
use klang_buehne::quality::Quality;
use klang_buehne::scene::{OWN, Scene, Setting};
use klang_buehne::sound::{BANDS, Ear, Heard, Sound};
use klang_buehne::stage::{Now, Stage};
use klang_buehne::still::still;
use klang_buehne::view::{Lens, View};

const FRAME: f32 = 1.0 / 60.0;
const SIZE: [u32; 2] = [960, 720];
/// Twigs on each branch, and how often they fork again.
const FORKS: usize = 3;
const DEPTH: u32 = 4;
/// Branches that a beat wakes.
const PER_BEAT: usize = 4;
const LEAVES: usize = 9;
/// Seconds from a bud to its full size.
const GROWS: f32 = 1.2;
/// Metres a petal falls in a second.
const FALLS: f32 = 0.45;

const BARK: Vec3 = vec3(0.16, 0.085, 0.045);
const LEAF: Vec3 = vec3(0.12, 0.32, 0.05);
const BLOSSOM: Vec3 = vec3(0.85, 0.32, 0.42);

struct Branch {
    from: Vec3,
    way: Vec3,
    long: f32,
    thick: f32,
    depth: u32,
}

/// What is still growing: its age and how it looks at a size from 0 to 1.
struct Young {
    id: Id,
    age: f32,
    shape: Shape,
}

#[derive(Clone, Copy)]
enum Shape {
    Branch(usize),
    Leaf { at: Vec3, seed: f32 },
}

struct Tree {
    props: Props,
    /// Every branch to come, a parent before its twigs.
    plan: Vec<Branch>,
    wood: usize,
    /// Groups that come with the first leaf and the first petal.
    leaves: Option<usize>,
    petals: Option<usize>,
    young: Vec<Young>,
    /// Falling petals: where from, and for how long now.
    falling: Vec<(Id, Vec3, f32)>,
    tips: Vec<Vec3>,
    sprouted: usize,
    dropped: u32,
    beats: f32,
}

/// The branches breadth first: each forks `FORKS` times, turned about its parent.
fn plan() -> Vec<Branch> {
    let mut plan = vec![Branch {
        from: vec3(0.0, 0.32, 0.0),
        way: vec3(0.05, 1.0, 0.0).normalize(),
        long: 0.95,
        thick: 0.11,
        depth: 0,
    }];
    let mut at = 0;
    while at < plan.len() {
        let Branch {
            from,
            way,
            long,
            thick,
            depth,
        } = plan[at];
        at += 1;
        if depth == DEPTH {
            continue;
        }
        let side = way.any_orthonormal_vector();
        for i in 0..FORKS {
            let n = (plan.len() + i) as f32;
            let around = (i as f32 + hash(n) * 0.6) * TAU / FORKS as f32;
            let out = Quat::from_axis_angle(way, around) * side;
            let spread = 0.55 + hash(n + 0.5) * 0.5;
            let twig = way * spread.cos() + out * spread.sin() + Vec3::Y * 0.2;
            plan.push(Branch {
                from: from + way * long * (0.97 - 0.12 * i as f32),
                way: twig.normalize(),
                long: long * (0.7 + 0.15 * hash(n + 0.8)),
                thick: thick * 0.6,
                depth: depth + 1,
            });
        }
    }
    plan
}

fn put(at: Vec3, turn: Quat, size: Vec3, tint: Vec3) -> Thing {
    Thing::new(
        Affine3A::from_scale_rotation_translation(size, turn, at),
        tint,
    )
}

fn leaf(at: Vec3, seed: f32, size: f32) -> Thing {
    let turn = Quat::from_euler(
        klang_buehne::glam::EulerRot::YXZ,
        hash(seed) * TAU,
        hash(seed + 0.3) - 0.5,
        hash(seed + 0.6) - 0.5,
    );
    let tint = if hash(seed + 0.9) > 0.75 {
        BLOSSOM
    } else {
        LEAF * (0.7 + hash(seed + 0.1))
    };
    put(at, turn, vec3(0.13, 0.035, 0.085) * size, tint).rough(0.6)
}

impl Tree {
    fn new() -> Self {
        let mut props = Props::default();
        let flat = Quat::IDENTITY;
        let table = put(
            vec3(0.0, -0.1, 0.0),
            flat,
            vec3(14.0, 0.2, 9.0),
            vec3(0.2, 0.12, 0.08),
        );
        props.add(0, Layer::Solid, mesh::block(0.002), vec![table.rough(0.45)]);
        let bowl = [
            vec2(0.0, 0.0),
            vec2(0.55, 0.0),
            vec2(0.72, 0.32),
            vec2(0.64, 0.34),
            vec2(0.0, 0.3),
        ];
        let pot = put(Vec3::ZERO, flat, Vec3::ONE, vec3(0.04, 0.09, 0.13)).rough(0.25);
        props.add(0, Layer::Solid, mesh::lathe(&bowl, 48), vec![pot]);
        let wood = props.add(0, Layer::Solid, mesh::tube(0.33, 12), Vec::new());
        Self {
            props,
            plan: plan(),
            wood,
            leaves: None,
            petals: None,
            young: Vec::new(),
            falling: Vec::new(),
            tips: Vec::new(),
            sprouted: 0,
            dropped: 0,
            beats: 0.0,
        }
    }

    fn shaped(&self, shape: Shape, size: f32) -> Thing {
        match shape {
            Shape::Branch(i) => {
                let b = &self.plan[i];
                let long = b.long * size;
                let turn = Quat::from_rotation_arc(Vec3::Y, b.way);
                let across = b.thick * 2.0 * (0.4 + 0.6 * size);
                let middle = b.from + b.way * long * 0.5;
                put(middle, turn, vec3(across, long * 1.04, across), BARK).rough(0.9)
            }
            Shape::Leaf { at, seed } => leaf(at, seed, size),
        }
    }

    fn sprout(&mut self, group: usize, shape: Shape) {
        let id = self.props.insert(group, self.shaped(shape, 0.01));
        self.young.push(Young {
            id,
            age: 0.0,
            shape,
        });
    }

    /// The next branches bud, and a petal lets go.
    fn beat(&mut self) {
        let next = (self.sprouted + PER_BEAT).min(self.plan.len());
        // The trunk alone first.
        let next = if self.sprouted == 0 { 1 } else { next };
        for i in self.sprouted..next {
            self.sprout(self.wood, Shape::Branch(i));
        }
        self.sprouted = next;

        if self.tips.len() < 30 {
            return;
        }
        let group = *self
            .petals
            .get_or_insert_with(|| self.props.add(0, Layer::Solid, mesh::ball(6), Vec::new()));
        for _ in 0..2 {
            self.dropped += 1;
            let n = self.dropped as f32;
            let from = self.tips[(hash(n) * self.tips.len() as f32) as usize % self.tips.len()];
            let id = self.props.insert(group, leaf(from, n, 0.01));
            self.falling.push((id, from, 0.0));
        }
    }

    fn grow(&mut self, seconds: f32) {
        let mut grown = Vec::new();
        let mut young = std::mem::take(&mut self.young);
        young.retain_mut(|y| {
            y.age += seconds;
            let t = (y.age / GROWS).min(1.0);
            self.props
                .set(y.id, self.shaped(y.shape, t * t * (3.0 - 2.0 * t)));
            if t >= 1.0 {
                grown.push(y.shape);
            }
            t < 1.0
        });
        self.young = young;
        for shape in grown {
            self.leave(shape);
        }
    }

    /// Leaves open along the outer twigs once they are grown.
    fn leave(&mut self, shape: Shape) {
        let Shape::Branch(i) = shape else { return };
        let &Branch {
            from,
            way,
            long,
            depth,
            ..
        } = &self.plan[i];
        if depth + 1 < DEPTH {
            return;
        }
        let group = *self
            .leaves
            .get_or_insert_with(|| self.props.add(0, Layer::Solid, mesh::ball(6), Vec::new()));
        let end = from + way * long;
        if depth == DEPTH {
            self.tips.push(end);
        }
        for k in 0..LEAVES {
            let seed = (i * LEAVES + k) as f32;
            let off = vec3(hash(seed + 0.2), hash(seed + 0.4), hash(seed + 0.7)) - 0.5;
            let at = from + way * long * (0.4 + 0.6 * hash(seed)) + off * 0.22;
            self.sprout(group, Shape::Leaf { at, seed });
        }
    }

    /// Petals sway down and are gone where they land.
    fn fall(&mut self, seconds: f32) {
        let props = &mut self.props;
        self.falling.retain_mut(|(id, from, age)| {
            *age += seconds;
            let sway = vec3((*age * 2.3 + from.z * 7.0).sin(), 0.0, (*age * 1.7).cos()) * 0.12;
            let at = *from + sway + Vec3::NEG_Y * FALLS * *age;
            if at.y < 0.02 {
                props.remove(*id);
                return false;
            }
            let turn = Quat::from_rotation_x(*age * 3.0) * Quat::from_rotation_y(*age);
            let petal = put(at, turn, vec3(0.08, 0.015, 0.06), BLOSSOM);
            props.set(*id, petal.glow(0.15));
            true
        });
    }
}

impl Scene for Tree {
    fn shader(&self) -> Cow<'static, str> {
        "
        fn bend(at: vec3f, c: Corner) -> vec3f { return at; }
        fn surface(p: Point) -> Stuff {
            return Stuff(p.tint.rgb * p.paint, p.tint.w, p.stuff.x, p.tint.rgb * p.stuff.y, p.normal);
        }
        fn sheet(p: Point) -> vec4f { return vec4f(0.); }
        fn sky(way: vec3f) -> vec3f {
            return mix(vec3f(.09, .055, .05), vec3f(.012, .018, .045), saturate(way.y * 2.5 + .35));
        }
        fn glance(way: vec3f) -> vec3f { return sky(way); }
        fn spark(i: u32) -> Spark { return Spark(vec3f(0.), 0., vec3f(0.)); }
        "
        .into()
    }

    fn props(&self) -> &Props {
        &self.props
    }

    fn step(&mut self, seconds: f32, sound: &Sound) -> Setting {
        if sound.count.floor() > self.beats {
            self.beats = sound.count.floor();
            self.beat();
        }
        self.grow(seconds);
        self.fall(seconds);

        let glow = 4.0 + 3.0 * sound.low;
        Setting {
            sun: Sun {
                way: vec3(-0.55, 0.75, 0.5),
                colour: vec3(2.6, 2.1, 1.6),
                beams: 0.0,
                about: vec3(0.0, 1.0, 0.0),
                radius: 9.0,
            },
            sky: vec3(0.16, 0.2, 0.32),
            ground: vec3(0.12, 0.08, 0.05),
            lamps: vec![Lamp::bulb(
                vec3(2.2, 2.4, -1.2),
                9.0,
                vec3(1.0, 0.45, 0.3) * glow,
            )],
            own: [Vec4::ZERO; OWN],
            hidden: 0,
            dry: 0,
            sparks: 0,
            close: Vec::new(),
            exposure: 1.0,
            bloom: 0.05,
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

fn heard(time: f32) -> Heard {
    let beat = (time * 2.0).fract();
    Heard {
        level: 0.6,
        low: (1.0 - beat).powi(2),
        mid: 0.5,
        high: 0.3,
        beats: (time * 2.0) as i32,
        bands: [0.4; BANDS],
        running: true,
    }
}

fn save(path: &Path, pixels: &[u8]) {
    let file = std::fs::File::create(path).expect("a file");
    let mut png = png::Encoder::new(file, SIZE[0], SIZE[1]);
    png.set_color(png::ColorType::Rgba);
    png.set_depth(png::BitDepth::Eight);
    let mut png = png.write_header().expect("a header");
    png.write_image_data(pixels).expect("a picture");
}

fn main() {
    let folder = std::env::args().nth(1).expect("a folder");
    let gpu = Gpu::own().expect("a Vulkan driver");
    let mut tree = Tree::new();
    let mut stage = Stage::new(&gpu, &tree, Quality::HIGH).unwrap_or_else(|why| panic!("{why}"));
    let mut ear = Ear::default();
    let view = View {
        at: vec3(0.0, 2.0, 5.2),
        turned: Quat::from_rotation_x(-0.11),
        lens: Lens::even(1.0, SIZE[0] as f32 / SIZE[1] as f32),
    };

    let mut frame = 0;
    for (name, until) in [
        ("trieb", 3.0),
        ("aeste", 9.0),
        ("laub", 16.0),
        ("bluete", 24.0),
    ] {
        // The stage looks every sixth of a second and at the picture taken.
        let mut picture = Vec::new();
        while (frame as f32) * FRAME < until {
            frame += 1;
            ear.hear(&heard(frame as f32 * FRAME), FRAME);
            let setting = tree.step(FRAME, &ear.sound);
            let last = frame as f32 * FRAME >= until;
            if !last && frame % 10 != 0 {
                continue;
            }
            let now = Now {
                props: tree.props(),
                setting: &setting,
                sound: &ear.sound,
                time: frame as f32 * FRAME,
            };
            picture = still(&gpu, &mut stage, &[view], SIZE, &now)
                .expect("a picture")
                .remove(0);
        }
        save(&Path::new(&folder).join(format!("{name}.png")), &picture);
    }
}
