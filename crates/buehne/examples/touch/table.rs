//! A small table with records, sleeves, dice and a dancing figure, to be touched: what a ray
//! lies on lights up, is dragged over the table and let fall. Shows how a scene joins
//! picking, dragging and things that live. Shared by `touch.rs` and `tests/touch.rs`.
//!
//! ```text
//!  Ray + Button ─► Table::point ─► Picker (hover, take) ─► plane (drag) ─► let go
//!  Sound ────────► Table::step ──► fall, spin, dance, light ─► Props ─► Stage
//! ```

use std::borrow::Cow;
use std::f32::consts::TAU;
use std::sync::Arc;

use klang_buehne::air::{Air, Haze};
use klang_buehne::glam::{Affine3A, Quat, Vec2, Vec3, Vec4, vec2, vec3};
use klang_buehne::hands::{Hand, Touch};
use klang_buehne::light::{Lamp, Sun, kelvin};
use klang_buehne::mesh::{self, hash};
use klang_buehne::model::{Model, Pose};
use klang_buehne::pick::{Picker, Ray, Role};
use klang_buehne::picture::Picture;
use klang_buehne::props::{Id, Layer, Props, Thing};
use klang_buehne::scene::{OWN, Scene, Setting};
use klang_buehne::sound::Sound;
use klang_buehne::stage::Stage;
use klang_buehne::view::{Lens, View};

const FIGURE: &[u8] = include_bytes!("../../tests/models/figure.glb");

/// Parts (`Group::part`): what a ray may take, what only covers, and the pointer's mark.
const TABLE: u32 = 0;
const LOOSE: u32 = 1;
const MARK: u32 = 2;
/// Kinds of surface in the shader.
const WOOD: f32 = 0.0;
const SLEEVE: f32 = 1.0;
const DIE: f32 = 2.0;
const RECORD: f32 = 3.0;

/// Pictures of the sleeves and labels, from 0.
const SLEEVES: u32 = 3;
/// Radians of slack around the ray, for fingers and shaking hands.
const SLACK: f32 = 0.015;
/// Metres a held thing floats above where it rested.
const LIFT: f32 = 0.16;
/// How fast a held thing comes to the pointer, per second.
const FOLLOW: f32 = 14.0;
const GRAVITY: f32 = 6.0;
/// Speed kept at a bounce.
const BOUNCE: f32 = 0.35;
/// The figure's height on the table, as a share of a man's.
const DOLL: f32 = 0.27;
/// Beats a dance of the figure lasts (`figure.glb`).
const BEATS_A_DANCE: f32 = 4.0;

/// Whether the finger, mouse button or trigger is held.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Button {
    Up,
    Down,
}

/// How a thing looks and what it does.
#[derive(Clone, Copy)]
pub enum Kind {
    Sleeve(u32),
    Record(u32),
    Die,
    Doll,
}

/// Something on the table that can be taken.
pub struct Loose {
    pub id: Id,
    pub kind: Kind,
    pub at: Vec3,
    /// Height of its middle when it rests.
    pub rest: f32,
    turn: f32,
    fall: f32,
    /// How much it is lit up, 0..1.
    lit: f32,
    tilt: Vec3,
}

/// What the pointer holds: which thing, and where on it.
struct Held {
    thing: usize,
    off: Vec3,
}

pub struct Table {
    pub props: Props,
    pub things: Vec<Loose>,
    picker: Picker,
    figure: Arc<Model>,
    pose: Pose,
    mark: Id,
    /// Where a headset's hands are.
    palms: [Id; 2],
    /// What each of them points at, and what it carries from where.
    aimed: [Option<usize>; 2],
    carried: [Option<(usize, Vec3)>; 2],
    pointer: (Ray, Button),
    held: Option<Held>,
    over: Option<usize>,
    /// Where the ray touches what it lies on.
    spot: Option<Vec3>,
    beats: f32,
    spin: f32,
}

pub fn view(aspect: f32) -> View {
    View {
        at: vec3(0.0, 0.92, 1.02),
        turned: Quat::from_rotation_x(-0.68),
        lens: Lens::even(0.82, aspect),
    }
}

fn placed(at: Vec3, turn: Quat, size: Vec3, tint: Vec3) -> Thing {
    Thing::new(
        Affine3A::from_scale_rotation_translation(size, turn, at),
        tint,
    )
}

/// Three colours of each sleeve.
const COLOURS: [[[u8; 3]; 3]; SLEEVES as usize] = [
    [[232, 93, 60], [247, 207, 128], [44, 62, 80]],
    [[38, 128, 140], [236, 226, 198], [20, 36, 58]],
    [[196, 62, 110], [250, 180, 60], [52, 24, 62]],
];

/// The colour of sleeve `n` at `p`, from its middle (-0.5..0.5 each way).
fn inked(n: u32, p: Vec2) -> [u8; 3] {
    let [a, b, c] = COLOURS[n as usize % COLOURS.len()];
    let ring = ((p - vec2(0.12 * n as f32 - 0.12, -0.06)).length() * 9.0) as u32;
    // A plain stripe along the bottom; above it each sleeve has its own pattern.
    if p.y > 0.28 {
        return c;
    }
    let striped = |x: f32| x.rem_euclid(2.0) < 1.0;
    match (n, ring) {
        (0, 0..4) => [a, b][ring as usize % 2],
        (1, 0..5) if striped((p.x + p.y) * 8.0) => a,
        (2, 0..4) if striped(p.y * 14.0) => b,
        (2, 0..4) => a,
        _ => [c, b, c][n as usize % 3],
    }
}

/// Sleeve art, drawn here: rings and stripes in three colours.
fn art(n: u32) -> Picture {
    const SIDE: u32 = 256;
    let pixels: Vec<u8> = (0..SIDE * SIDE)
        .flat_map(|i| {
            let p = vec2((i % SIDE) as f32, (i / SIDE) as f32) / SIDE as f32 - 0.5;
            let [r, g, b] = inked(n, p);
            [r, g, b, 255]
        })
        .collect();
    Picture::colour(SIDE, SIDE, &pixels).expect("a picture that fits")
}

impl Table {
    pub fn new() -> Self {
        let mut props = Props::default();
        let flat = Quat::IDENTITY;
        let top = placed(
            vec3(0.0, -0.04, 0.0),
            flat,
            vec3(1.7, 0.08, 1.05),
            vec3(0.23, 0.11, 0.045),
        );
        let floor = placed(
            vec3(0.0, -0.8, 0.0),
            flat,
            vec3(9.0, 0.05, 9.0),
            vec3(0.035, 0.03, 0.035),
        );
        let top = vec![top.rough(0.38).kind(WOOD)];
        props.add(TABLE, Layer::Solid, mesh::block(0.004), top);
        // Bare: a floor that casts no shadow cannot shade itself.
        let floor = vec![floor.rough(0.9).kind(WOOD)];
        props.add(TABLE, Layer::Bare, mesh::block(0.004), floor);
        let dot = mesh::ball(8);
        let marks = props.add(MARK, Layer::Bare, dot, Vec::new());
        let mark = props.insert(marks, placed(Vec3::ZERO, flat, Vec3::ZERO, Vec3::ONE));

        let palms =
            [0, 1].map(|_| props.insert(marks, placed(Vec3::ZERO, flat, Vec3::ZERO, Vec3::ONE)));

        let figure = Arc::new(Model::from_glb(FIGURE).unwrap_or_else(|why| panic!("{why}")));
        let dance = figure.clip("dance").expect("a dance");
        let mut table = Self {
            picker: Picker::new(&props),
            props,
            things: Vec::new(),
            figure,
            pose: Pose::at(dance, 0.0),
            mark,
            palms,
            aimed: [None; 2],
            carried: [None; 2],
            pointer: (Ray::new(Vec3::Y, Vec3::Y), Button::Up),
            held: None,
            over: None,
            spot: None,
            beats: 0.0,
            spin: 0.0,
        };
        table.lay();
        table.picker.follow(&table.props);
        table
    }

    /// Puts the loose things onto the table.
    fn lay(&mut self) {
        let sleeves = self
            .props
            .add(LOOSE, Layer::Solid, mesh::block(0.008), Vec::new());
        let disc = [
            vec2(0.0, -0.5),
            vec2(0.485, -0.5),
            vec2(0.5, 0.0),
            vec2(0.485, 0.5),
            vec2(0.0, 0.5),
        ];
        let records = self
            .props
            .add(LOOSE, Layer::Solid, mesh::lathe(&disc, 64), Vec::new());
        let dice = self
            .props
            .add(LOOSE, Layer::Solid, mesh::block(0.09), Vec::new());
        let dolls = self
            .props
            .add_model(LOOSE, Layer::Solid, self.figure.clone(), Vec::new());

        let spots = [
            (sleeves, Kind::Sleeve(0), vec3(-0.47, 0.006, -0.17), 0.22),
            (sleeves, Kind::Sleeve(1), vec3(-0.43, 0.019, 0.04), -0.12),
            (sleeves, Kind::Sleeve(2), vec3(0.47, 0.006, -0.2), -0.3),
            (records, Kind::Record(0), vec3(0.4, 0.004, 0.14), 0.0),
            (records, Kind::Record(2), vec3(-0.1, 0.004, -0.27), 0.0),
            (dice, Kind::Die, vec3(-0.12, 0.04, 0.19), 0.5),
            (dice, Kind::Die, vec3(0.05, 0.04, 0.24), -0.3),
            (dolls, Kind::Doll, vec3(0.06, 0.0, -0.05), 0.15),
        ];
        for (group, kind, at, turn) in spots {
            let id = self
                .props
                .insert(group, placed(at, Quat::IDENTITY, Vec3::ONE, Vec3::ONE));
            self.things.push(Loose {
                id,
                kind,
                at,
                rest: at.y,
                turn,
                fall: 0.0,
                lit: 0.0,
                tilt: Vec3::ZERO,
            });
        }
        for i in 0..self.things.len() {
            self.show(i);
        }
    }

    /// The pictures the sleeves and records wear, to the stage.
    pub fn pictures(stage: &mut Stage) {
        for n in 0..SLEEVES {
            stage.picture(n, art(n)).expect("room");
        }
    }

    /// The pointer as it is now: where it aims and whether it is held down.
    pub fn point(&mut self, ray: Ray, button: Button) {
        let was = std::mem::replace(&mut self.pointer, (ray, button)).1;
        let under = self.under(ray);
        self.spot = under.map(|u| u.1);
        if button == Button::Up {
            self.held = None;
            self.over = under.map(|u| u.0);
            return;
        }
        if was == Button::Up {
            self.held = under.and_then(|(thing, at)| self.take(thing, at, ray));
        }
    }

    /// What a ray may take and what only covers.
    pub fn role(part: u32) -> Role {
        match part {
            LOOSE => Role::Grab,
            TABLE => Role::Cover,
            _ => Role::Pass,
        }
    }

    pub fn picker(&self) -> &Picker {
        &self.picker
    }

    /// A headset's two hands instead of the one pointer: what they take goes with them,
    /// never into the table, and falls when let go.
    pub fn grabbed(&mut self, hands: &[Option<Hand>; 2], touches: &[Touch; 2]) {
        for (i, (hand, touch)) in hands.iter().zip(touches).enumerate() {
            let at = hand.map_or(Vec3::ZERO, |h| h.at);
            let size = hand.map_or(0.0, |_| 0.02);
            let palm = placed(at, Quat::IDENTITY, Vec3::splat(size), vec3(1.0, 0.7, 0.3));
            self.props.set(self.palms[i], palm.glow(2.0));
            self.aimed[i] = touch.over.and_then(|hit| self.of(hit.id()));

            let thing = touch
                .held
                .and_then(|held| Some((self.of(held.id)?, held.moved)));
            let Some((thing, moved)) = thing else {
                self.carried[i] = None;
                continue;
            };
            let start = match self.carried[i] {
                Some((was, start)) if was == thing => start,
                _ => self.things[thing].at,
            };
            self.carried[i] = Some((thing, start));
            let carried = &mut self.things[thing];
            carried.at = moved.transform_point3(start);
            carried.at.y = carried.at.y.max(carried.rest);
            carried.fall = 0.0;
            let turn = Quat::from_mat3a(&moved.matrix3);
            carried.tilt = turn.to_scaled_axis().clamp_length_max(1.2);
        }
    }

    /// The number of the loose thing `id`.
    fn of(&self, id: Id) -> Option<usize> {
        self.things.iter().position(|t| t.id == id)
    }

    fn in_hand(&self, thing: usize) -> bool {
        let held = self.held.as_ref().is_some_and(|h| h.thing == thing);
        held || self.carried.iter().flatten().any(|c| c.0 == thing)
    }

    /// The loose thing under the ray, and where it is hit.
    fn under(&self, ray: Ray) -> Option<(usize, Vec3)> {
        let hit = self.picker.pick(ray, SLACK, Self::role)?;
        let thing = self.of(hit.id())?;
        Some((thing, hit.at()))
    }

    fn take(&mut self, thing: usize, at: Vec3, ray: Ray) -> Option<Held> {
        // Held where it was touched, on the level it will float on.
        let level = vec3(0.0, at.y + LIFT, 0.0);
        let aim = ray.on_plane(level, Vec3::Y)?;
        let off = vec3(
            self.things[thing].at.x - aim.x,
            level.y,
            self.things[thing].at.z - aim.z,
        );
        self.things[thing].fall = 0.0;
        self.over = Some(thing);
        Some(Held { thing, off })
    }

    /// What is held or under the pointer.
    pub fn touched(&self) -> Option<usize> {
        self.held.as_ref().map(|h| h.thing).or(self.over)
    }

    pub fn holding(&self) -> Option<usize> {
        self.held.as_ref().map(|h| h.thing)
    }

    fn carry(&mut self, seconds: f32) {
        let Some(Held { thing, off }) = self.held else {
            return;
        };
        let (ray, rest) = (self.pointer.0, self.things[thing].rest);
        let Some(aim) = ray.on_plane(vec3(0.0, off.y, 0.0), Vec3::Y) else {
            return;
        };
        let to = vec3(aim.x + off.x, rest + LIFT, aim.z + off.z);
        let held = &mut self.things[thing];
        let step = (to - held.at) * (1.0 - (-FOLLOW * seconds).exp());
        held.at += step;
        // It leans into the way it goes.
        let lean = vec3(step.z, 0.0, -step.x) / seconds.max(1e-3) * 0.25;
        held.tilt = held
            .tilt
            .lerp(lean.clamp_length_max(0.4), 1.0 - (-8.0 * seconds).exp());
    }

    fn fall(&mut self, seconds: f32) {
        let touched = self.touched();
        for i in 0..self.things.len() {
            let held = self.in_hand(i);
            let aimed = touched == Some(i) || self.aimed.contains(&Some(i));
            let want = if aimed || held { 1.0 } else { 0.0 };
            let thing = &mut self.things[i];
            thing.lit += (want - thing.lit) * (1.0 - (-14.0 * seconds).exp());
            if held {
                continue;
            }
            thing.tilt *= (-10.0 * seconds).exp();
            if thing.at.y <= thing.rest && thing.fall == 0.0 {
                continue;
            }
            thing.fall -= GRAVITY * seconds;
            thing.at.y += thing.fall * seconds;
            if thing.at.y <= thing.rest {
                thing.at.y = thing.rest;
                thing.fall = if thing.fall < -0.4 {
                    -thing.fall * BOUNCE
                } else {
                    0.0
                };
            }
        }
    }

    /// The figure dances to the beat; in the air it kicks, as if walking.
    fn live(&mut self, beats: f32) {
        let airborne = self
            .things
            .iter()
            .any(|t| matches!(t.kind, Kind::Doll) && t.at.y > t.rest + 0.02);
        let [dance, walk] = ["dance", "walk"].map(|n| self.figure.clip(n).unwrap_or_default());
        self.pose.change(if airborne { walk } else { dance }, 1.0);
        // Seconds of the clip a beat: a dance in four beats.
        let tempo = self.figure.length(dance) / BEATS_A_DANCE;
        self.pose.step(&self.figure, beats, tempo);
    }

    fn show(&mut self, i: usize) {
        let t = &self.things[i];
        let lit = t.lit * 0.6;
        let lean = Quat::from_scaled_axis(t.tilt);
        let turn = lean * Quat::from_rotation_y(t.turn);
        let thing = match t.kind {
            Kind::Sleeve(n) => placed(t.at, turn, vec3(0.25, 0.012, 0.25), Vec3::ONE)
                .rough(0.45)
                .kind(SLEEVE)
                .seed(n as f32)
                .glow(lit * 0.6),
            Kind::Record(n) => {
                let spun = lean * Quat::from_rotation_y(t.turn - self.spin);
                placed(
                    t.at,
                    spun,
                    vec3(0.27, 0.008, 0.27),
                    vec3(0.016, 0.016, 0.02),
                )
                .rough(0.22)
                .kind(RECORD)
                .seed(n as f32)
                .glow(lit * 2.0)
            }
            Kind::Die => placed(t.at, turn, Vec3::splat(0.08), vec3(0.8, 0.76, 0.66))
                .rough(0.3)
                .kind(DIE)
                .glow(lit * 0.5),
            Kind::Doll => placed(t.at, turn, Vec3::splat(DOLL), Vec3::ONE).glow(lit),
        };
        self.props.set(t.id, thing);
        if matches!(t.kind, Kind::Doll) {
            self.props.pose(t.id, self.pose);
        }
    }

    /// A small light where the pointer meets the things' level.
    fn mark(&mut self) {
        let (ray, button) = self.pointer;
        let level = self.held.as_ref().map_or(0.0, |h| h.off.y);
        // On what it touches, a little towards the eye; else on the table or the level held.
        let touch = self.spot.filter(|_| self.held.is_none());
        let at = touch
            .map(|at| at - ray.way() * 0.02)
            .or_else(|| ray.on_plane(vec3(0.0, level, 0.0), Vec3::Y));
        let size = match button {
            Button::Up => 0.022,
            Button::Down => 0.016,
        };
        let size = at.map_or(0.0, |_| size);
        let dot = placed(
            at.unwrap_or(Vec3::ZERO),
            Quat::IDENTITY,
            Vec3::splat(size),
            vec3(0.3, 0.85, 1.0),
        );
        self.props.set(self.mark, dot.glow(3.0));
    }
}

impl Scene for Table {
    fn shader(&self) -> Cow<'static, str> {
        include_str!("table.wgsl").into()
    }

    fn props(&self) -> &Props {
        &self.props
    }

    fn step(&mut self, seconds: f32, sound: &Sound) -> Setting {
        let beats = (sound.count - self.beats).clamp(0.0, 1.0);
        self.beats = sound.count;
        self.spin = (self.spin + beats * TAU / 6.0).rem_euclid(TAU);
        self.carry(seconds);
        self.fall(seconds);
        self.live(beats);
        for i in 0..self.things.len() {
            self.show(i);
        }
        self.mark();
        self.picker.follow(&self.props);

        let pulse = 0.75 + 0.5 * sound.low;
        let lamp = Lamp::spot(
            vec3(-0.75, 1.25, 0.2),
            5.0,
            kelvin(3000.0) * 3.2 * pulse,
            vec3(0.6, -1.0, -0.2),
            0.75,
        );
        let cool = Lamp::bulb(
            vec3(0.9, 0.45, -0.55),
            2.5,
            vec3(0.25, 0.45, 1.0) * (0.25 + 0.5 * sound.high),
        );
        let warm = Lamp::bulb(
            vec3(0.2 + 0.1 * hash(sound.count.floor()), 0.7, -0.8),
            2.5,
            vec3(1.0, 0.35, 0.55) * 0.35 * (0.4 + sound.beat),
        );
        Setting {
            sun: Sun {
                way: vec3(0.55, 0.75, 0.35).normalize(),
                colour: vec3(1.1, 1.0, 0.95),
                beams: 0.0,
                about: Vec3::ZERO,
                radius: 1.4,
            },
            sky: vec3(0.17, 0.19, 0.27),
            ground: vec3(0.1, 0.075, 0.06),
            lamps: vec![lamp, cool, warm],
            own: [Vec4::ZERO; OWN],
            hidden: 0,
            dry: 0,
            sparks: 0,
            close: (0..SLEEVES).collect(),
            exposure: 1.0,
            bloom: 0.06,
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

/// A moment of the script: seconds, what the pointer aims at, its button, and a name for the
/// picture taken then.
pub struct Cue {
    pub at: f32,
    pub aim: Vec3,
    pub button: Button,
    pub name: Option<&'static str>,
}

fn cue(at: f32, aim: Vec3, button: Button, name: Option<&'static str>) -> Cue {
    Cue {
        at,
        aim,
        button,
        name,
    }
}

/// A hand instead of a real one: it takes a die, then the figure, then a record.
pub fn script() -> Vec<Cue> {
    use Button::{Down, Up};
    let die = vec3(-0.12, 0.08, 0.19);
    let die_to = vec3(-0.25, 0.2, 0.31);
    let doll = vec3(0.06, 0.29, -0.05);
    let doll_to = vec3(0.32, 0.36, 0.08);
    let record = vec3(0.4, 0.008, 0.19);
    let record_to = vec3(0.2, 0.17, 0.38);
    vec![
        cue(0.0, vec3(-0.3, 0.02, 0.4), Up, None),
        cue(0.5, die, Up, None),
        cue(0.78, die, Up, Some("1-over-die")),
        cue(0.8, die, Down, None),
        cue(1.6, die_to, Down, Some("2-die-dragged")),
        cue(1.7, die_to, Up, None),
        cue(2.6, doll, Up, Some("3-die-fallen")),
        cue(2.8, doll, Down, None),
        cue(3.7, doll_to, Down, Some("4-figure-held")),
        cue(3.8, doll_to, Up, None),
        cue(3.93, doll_to, Up, Some("5-figure-falls")),
        cue(4.8, record, Up, None),
        cue(5.18, record, Up, Some("6-over-record")),
        cue(5.2, record, Down, None),
        cue(6.1, record_to, Down, Some("7-record-dragged")),
        cue(6.2, record_to, Up, None),
        cue(7.0, vec3(0.5, 0.02, 0.4), Up, Some("8-all-laid")),
    ]
}

/// Where the script's hand is at `time`: aim and button.
pub fn hand(script: &[Cue], time: f32) -> (Vec3, Button) {
    let next = script.iter().position(|c| c.at > time);
    let Some(next) = next else {
        let last = &script[script.len() - 1];
        return (last.aim, last.button);
    };
    let (from, to) = (&script[next.saturating_sub(1)], &script[next]);
    let share = ((time - from.at) / (to.at - from.at).max(1e-3)).clamp(0.0, 1.0);
    let soft = share * share * (3.0 - 2.0 * share);
    (from.aim.lerp(to.aim, soft), from.button)
}
