//! The alps: the train on the way planned for one song (`route`), through a land that
//! wanders with it, seen out of the carriage's window or from outside.
//!
//! ```text
//!  Leg ─► Way (nodes, what is at each) ─┬─► terrain ─► Land::roaming (ground, plants)
//!                                       ├─► track ───► rails, bridges, tunnels ─┐
//!  seek(t) ──► where the train is ──────┴─► carriage and train moved there ─────┴─► Props
//! ```
//! The way is kept in f64. What is drawn counts from an origin that moves along, in steps
//! of `GRID`: some kilometres out, f32 would step in millimetres, and hidden faces of
//! the carriage would pierce what covers them.

mod grains;
mod terrain;
#[cfg(test)]
mod tests;
mod track;
mod train;
mod way;

use std::borrow::Cow;
use std::sync::Arc;

use glam::{
    Affine3A, DVec3, EulerRot, IVec2, Mat3, Quat, Vec2, Vec3, Vec4, dvec3, vec2, vec3, vec4,
};

use self::train::Train;
use self::way::Way;
use super::carriage;
use super::shader::looks;
use super::world::CARRIAGE;
use crate::air::{Air, Mist, Over};
use crate::grain::Grain;
use crate::land::Land;
use crate::light::{Fog, Lamp, Sun, kelvin, smoothstep};
use crate::props::{Id, Props, Thing};
use crate::route::{Kind, Leg};
use crate::scene::{OWN, Scene, Setting};
use crate::sound::{self, Sound};
use crate::view::{Lens, View};

/// Metres the eyes of a seated rider are above the rails.
const EYE: f32 = 2.62;
/// The picture on the carriage's wall (none here).
const COVER: u32 = super::COVER;
/// The origin lies on multiples of this, metres, and moves on only once the train is
/// `STRAY` off: so it does not go to and fro.
const GRID: f64 = 512.0;
const STRAY: f64 = 640.0;
/// Seconds the light outside a tunnel dazzles.
const GLARE: f32 = 2.5;
/// A quarter stop up: else the sunlit snow and the mist's crests come out grey.
const DAYLIGHT: f32 = 1.19;
/// Where the sun stands: low, to the side and a little before the window. It rakes over the
/// slopes, and mist and leaves shine against it.
const SUN: Vec3 = vec3(0.85, 0.36, -0.34);
/// Nodes before and behind the train whose valley says how high the mist lies.
const MISTY: usize = 200;
/// Metres around the carriage within which trees throw shadows (`Scene::far_shade`).
const FAR_SHADE: f32 = 160.0;
/// Metres to which the air is lit (`Scene::air`): beyond the last ridge.
const AIR: f32 = 14000.0;

/// The surfaces of what is built outside (`Thing::kind`, `alps.wgsl`).
#[derive(Clone, Copy, Debug)]
enum Surface {
    Plain = 60,
    Gravel = 61,
    Stone = 62,
    Rock = 63,
    Glow = 64,
    Lining = 65,
    Paint = 66,
    Boulder = 67,
}

/// Where the ride is looked at from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Camera {
    /// Out of the passenger's window.
    Seat,
    /// From beside the way, at a place that suits what is going on.
    Outside,
}

/// Where an outside eye stands from the passenger's coach, metres, and where it looks.
#[derive(Clone, Copy)]
struct Stand {
    /// Ahead, to the right, up.
    at: Vec3,
    /// Ahead and up of the coach.
    to: Vec2,
}

const fn stand(ahead: f32, right: f32, up: f32, to_ahead: f32, to_up: f32) -> Stand {
    Stand {
        at: vec3(ahead, right, up),
        to: vec2(to_ahead, to_up),
    }
}

pub struct Alps {
    leg: Leg,
    way: Arc<Way>,
    land: Land,
    props: Props,
    /// The world's place that is zero to the picture; y is never moved.
    origin: DVec3,
    built: track::Built,
    /// The carriage's things as it was built, around the passenger's eyes.
    cabin: Vec<(Id, Thing)>,
    train: Train,
    camera: Camera,
    /// How much of the way's lean and slope the window shows, 0..1.
    tilt: f32,
    /// Seconds into the song. f64: f32 would lose time, a step at a time, late in a song.
    t: f64,
    /// Seconds ridden, for what shakes and blows.
    clock: f32,
    gusts: f64,
}

impl Alps {
    /// The ride of one song along `leg`. `tilt`: how much of the way's lean and slope the
    /// passenger sees, 0 (a level head) to 1.
    pub fn new(leg: Leg, tilt: f32) -> Self {
        let way = Arc::new(Way::new(&leg));
        let mut props = Props::default();
        carriage::props(&mut props);
        let cabin = props
            .groups()
            .iter()
            .enumerate()
            .flat_map(|(g, group)| {
                let things = group.things().iter().enumerate();
                things.map(move |(i, t)| (Id::new(g, group.number(i)), *t))
            })
            .collect();
        let built = track::props(&mut props, &way);
        let train = Train::new(&mut props);
        built.place(&mut props, DVec3::ZERO);
        let mut alps = Self {
            built,
            origin: DVec3::ZERO,
            land: terrain::land(&way),
            way,
            leg,
            props,
            cabin,
            train,
            camera: Camera::Seat,
            tilt: tilt.clamp(0.0, 1.0),
            t: 0.0,
            clock: 0.0,
            gusts: 0.0,
        };
        alps.follow();
        alps
    }

    /// Metres of the world that are zero to views, lamps and things.
    pub fn origin(&self) -> DVec3 {
        self.origin
    }

    /// Moves the origin after the train, if it has strayed.
    fn follow(&mut self) {
        let off = self.leg.at(self.t).at - self.origin;
        if off.x.abs().max(off.z.abs()) <= STRAY {
            return;
        }
        let at = self.origin + off;
        let grid = |v: f64| (v / GRID).round() * GRID;
        self.rebase(dvec3(grid(at.x), 0.0, grid(at.z)));
    }

    fn rebase(&mut self, origin: DVec3) {
        self.origin = origin;
        self.land
            .shift(IVec2::new(origin.x as i32, origin.z as i32));
        self.built.place(&mut self.props, origin);
    }

    pub fn seconds(&self) -> f32 {
        self.way.seconds
    }

    pub fn camera(&mut self, camera: Camera) {
        self.camera = camera;
    }

    /// Goes to `t` seconds into the song; the next step says how it looks there.
    pub fn seek(&mut self, t: f32) {
        // Not `sound::sane`: that bounds a step, and a song is longer.
        if t.is_finite() {
            self.t = f64::from(t.clamp(0.0, self.way.seconds));
        }
    }

    /// The top of the rails where the passenger is, full lean and slope, from the origin.
    fn rails(&self) -> (Vec3, f32, f32, f32) {
        let now = self.leg.at(self.t);
        let at = (now.at - self.origin).as_vec3();
        (at, now.heading, now.pitch, now.bank)
    }

    /// The carriage around the eyes, leaning only as far as `tilt` says.
    fn carriage_frame(&self) -> Affine3A {
        let (at, heading, pitch, bank) = self.rails();
        let car = track::frame(at, heading, pitch * self.tilt, bank * self.tilt);
        let eyes = car.transform_point3(vec3(0.0, EYE, 0.0));
        // The carriage's own axes are those of the track's frame: x ahead, z to the right.
        Affine3A::from_mat3_translation(Mat3::from(car.matrix3), eyes)
    }

    fn jolt(&self) -> f32 {
        let shake = (self.leg.at(self.t).speed / 14.0).min(1.5);
        ((self.clock * 9.3).sin() * 0.0014 + (self.clock * 5.1).sin() * 0.0018) * shake
    }

    fn event(&self) -> Option<Kind> {
        let t = self.t;
        let during = |e: &&crate::route::Event| (e.from..e.to).contains(&t);
        // Where two are under way, the one the leg lists first.
        let mut all = self.leg.events().iter().filter(during);
        all.next().map(|e| e.kind)
    }

    /// An outside eye: `spot` taken along the rails, so that it follows their curves and
    /// stays where no trees stand.
    fn outside(&self, aspect: f32) -> View {
        let here = self.way.arc(self.t as f32);
        let spot = match self.event() {
            Some(Kind::Gorge) => stand(-42.0, 0.0, 15.0, 30.0, 0.0),
            Some(Kind::Turn { .. }) => stand(-38.0, 12.0, 14.0, 25.0, 6.0),
            Some(Kind::Plateau) => stand(30.0, 15.0, 5.0, -10.0, 2.5),
            Some(Kind::Leap) => stand(6.0, 55.0, 2.0, 0.0, 0.0),
            Some(Kind::Lookout) => stand(-46.0, 12.0, 20.0, 30.0, -4.0),
            Some(Kind::Tunnel) => stand(38.0, -7.0, 6.0, 0.0, 4.5),
            Some(Kind::Bridge) => stand(10.0, 70.0, -4.0, -6.0, -8.0),
            None => stand(-40.0, 16.0, 12.0, 12.0, 2.0),
        };
        // A tunnel is watched from before its way out.
        let from = match self.way_out() {
            Some(out) if self.event() == Some(Kind::Tunnel) => self.way.arc(out),
            _ => here,
        };
        let node = self.way.on(from + f64::from(spot.at.x));
        let right = node.ahead().perp();
        let beside = vec3(right.x, 0.0, right.y);
        let here = (node.at - self.origin).as_vec3();
        let mut eye = here + beside * spot.at.y + Vec3::Y * spot.at.z;
        let over = node.at + (beside * spot.at.y).as_dvec3();
        let floor = terrain::ground(&self.way, vec2(over.x as f32, over.z as f32)).y + 2.5;
        eye.y = eye.y.max(floor);
        let ahead = self.way.on(from + f64::from(spot.to.x)).at - self.origin;
        let mut target = ahead.as_vec3() + Vec3::Y * spot.to.y;
        if matches!(self.event(), Some(Kind::Turn { .. })) {
            // Towards the rock the way turns about.
            target -= beside * 30.0;
        }
        let look = (target - eye).normalize_or(Vec3::X);
        let side = look.cross(Vec3::Y).normalize_or(Vec3::Z);
        let turned = Quat::from_mat3(&Mat3::from_cols(side, side.cross(look), -look));
        View {
            at: eye,
            turned,
            lens: Lens::even(0.85, aspect),
        }
    }

    fn seat(&self, aspect: f32) -> View {
        let car = self.carriage_frame();
        let jolt = self.jolt();
        // The whole window is seen, or as many of them as fit beside each other.
        let half = (1.12_f32).max(1.95 / aspect);
        let turned = Quat::from_mat3a(&car.matrix3)
            * Quat::from_euler(EulerRot::YXZ, 0.0, -0.045, jolt * 0.5);
        View {
            at: car.transform_point3(vec3(0.0, 0.04 + jolt, 0.0)),
            turned,
            lens: Lens::even(2.0 * (half / -carriage::WALL).atan(), aspect),
        }
    }

    pub fn view(&self, aspect: f32) -> View {
        match self.camera {
            Camera::Seat => self.seat(aspect),
            Camera::Outside => self.outside(aspect),
        }
    }

    /// 0 in the open, 1 deep in a tunnel.
    fn dark(&self) -> f32 {
        let (i, _) = self.way.at_time(self.t as f32);
        let around = i.saturating_sub(6)..(i + 7).min(self.way.nodes().len());
        let inside = self.way.nodes()[around.clone()]
            .iter()
            .filter(|n| n.tunnel)
            .count();
        inside as f32 / around.len().max(1) as f32
    }

    /// The tunnel's lamps near the train.
    fn tunnel_lamps(&self, lamps: &mut Vec<Lamp>) {
        let (i, _) = self.way.at_time(self.t as f32);
        let from = i.saturating_sub(10) / track::LAMPS * track::LAMPS;
        let nodes = self.way.nodes().iter().enumerate().skip(from).take(30);
        for (_, node) in nodes.filter(|(k, n)| n.tunnel && k % track::LAMPS == 0) {
            let at = (node.at - self.origin).as_vec3();
            let at = track::frame(at, node.heading, node.pitch, node.bank);
            // On the window's side, a little off the wall.
            let place = vec3(0.0, track::LAMP_HIGH, 0.7 - track::BORE);
            let lamp = Lamp::bulb(at.transform_point3(place), 11.0, kelvin(2300.0) * 5.0);
            lamps.push(lamp);
        }
    }

    /// When the train leaves the tunnel it is in or has just left.
    fn way_out(&self) -> Option<f32> {
        let t = self.t;
        let near = |e: &&crate::route::Event| (e.from..e.to + f64::from(GLARE)).contains(&t);
        let mut all = self.leg.events().iter().filter(near);
        all.find(|e| e.kind == Kind::Tunnel).map(|e| e.to as f32)
    }

    /// How the eye fares in a tunnel: the dark, the light growing from the way out, and
    /// the glare as it leaves, each 0..1.
    fn adapted(&self) -> (f32, f32, f32) {
        if self.camera == Camera::Outside {
            return (0.0, 0.0, 0.0);
        }
        let dark = self.dark();
        let Some(out) = self.way_out() else {
            return (dark, 0.0, 0.0);
        };
        let t = self.t as f32;
        let growing = smoothstep(out - 2.5, out, t);
        let glare = smoothstep(out - 0.8, out, t) * (1.0 - smoothstep(out + 0.3, out + GLARE, t));
        (dark, growing, glare)
    }

    /// Metres up to which mist lies in the valley by the way.
    fn mist(&self) -> f32 {
        let (i, _) = self.way.at_time(self.t as f32);
        let around = i.saturating_sub(MISTY)..(i + MISTY).min(self.way.nodes().len());
        let nodes = self.way.nodes()[around].iter().step_by(4);
        let (mut sum, mut count) = (0.0, 0.0);
        for node in nodes {
            let [deep, ..] = node.form;
            sum += node.at.y as f32 - deep * 1.05 - 6.0;
            count += 1.0;
        }
        sum / f32::max(count, 1.0)
    }

    /// What hangs in the air: a sea of mist in the valley, the breath of the woods close over
    /// the ground, and thin veils higher up. `share`: less in a tunnel.
    fn mists(&self, car: Affine3A, swell: f32, share: f32) -> Air {
        let level = self.mist();
        // Thicker as the music swells, slowly.
        let dense = share * (0.9 + 0.25 * swell);
        let mist = |over, low: f32, high: f32, density: f32, billow| Mist {
            over,
            low,
            high,
            density: density * dense,
            ragged: 0.9,
            billow,
            colour: vec3(0.93, 0.95, 1.0),
            reach: 0.0,
        };
        let indoors = match self.camera {
            Camera::Seat => {
                let out = car.transform_vector3(Vec3::Z);
                let wall = car.transform_point3(vec3(0.0, 0.0, carriage::WALL));
                out.extend(-out.dot(wall))
            }
            Camera::Outside => Vec4::ZERO,
        };
        let wind = DVec3::new(0.8, 0.0, 0.3) * self.gusts;
        Air {
            mists: vec![
                mist(Over::World, level - 25.0, level + 65.0, 0.008, 300.0),
                mist(Over::Ground, -4.0, 22.0, 0.0006, 80.0),
                mist(Over::World, level + 110.0, level + 140.0, 0.00012, 300.0),
            ],
            origin: DVec3::new(self.origin.x, 0.0, self.origin.z),
            drift: wind,
            indoors,
        }
    }

    /// Puts the carriage around the eyes and the train on the rails.
    fn place(&mut self) {
        self.follow();
        let car = self.carriage_frame();
        for &(id, thing) in &self.cabin {
            self.props.set(id, thing.moved(car));
        }
        self.train
            .place(&mut self.props, &self.way, self.t as f32, self.origin);
    }
}

/// What the shader shares with Rust.
fn measures() -> String {
    use Surface::*;
    let cup = carriage::CUP;
    let mut code = format!(
        "const CUP = vec3f({:?}, {:?}, {:?});\nconst COVER = {COVER}u;\n",
        cup.x, cup.y, cup.z
    );
    code.push_str(&looks());
    for (i, name) in grains::NAMES.iter().enumerate() {
        code.push_str(&format!("const GRAIN_{name} = {i}u;\n"));
    }
    for surface in [Plain, Gravel, Stone, Rock, Glow, Lining, Paint, Boulder] {
        let name = format!("{surface:?}").to_uppercase();
        code.push_str(&format!("const ALPS_{name} = {}u;\n", surface as u32));
    }
    code
}

impl Scene for Alps {
    fn shader(&self) -> Cow<'static, str> {
        [
            include_str!("../../../shaders/aboard.wgsl"),
            include_str!("../../../shaders/alps.wgsl"),
            &measures(),
        ]
        .join("\n")
        .into()
    }

    fn props(&self) -> &Props {
        &self.props
    }

    fn land(&self) -> Option<&Land> {
        Some(&self.land)
    }

    fn grains(&self) -> &[Grain] {
        &grains::GRAINS
    }

    fn far_shade(&self) -> f32 {
        FAR_SHADE
    }

    fn air(&self) -> f32 {
        AIR
    }

    fn step(&mut self, seconds: f32, sound: &Sound) -> Setting {
        let seconds = sound::sane(seconds);
        self.clock = (self.clock + seconds) % 3600.0;
        self.gusts += f64::from(seconds * (2.0 + 6.0 * sound.level));
        self.t = (self.t + f64::from(seconds)).min(f64::from(self.way.seconds));
        self.place();

        let car = self.carriage_frame();
        let (dark, growing, glare) = self.adapted();
        let open = 1.0 - (0.93 - 0.55 * growing) * dark;
        let mut lamps = Vec::new();
        // In the tunnel the windows' own light falls on the wall that flits past.
        carriage::lamps(
            sound,
            0.0,
            kelvin(5200.0) * 0.5 * open,
            0.6 * dark,
            &mut lamps,
        );
        for lamp in &mut lamps {
            lamp.at = car.transform_point3(lamp.at);
            lamp.way = car.transform_vector3(lamp.way);
        }
        self.tunnel_lamps(&mut lamps);

        let mut own = [Vec4::ZERO; OWN];
        own[0] = vec4(self.clock, self.gusts as f32, sound.low, sound.high);
        own[1] = vec4(sound.beat, sound.swell, sound.mid, sound.count);
        // For the grain of things, which stays with the world (`alps.wgsl`).
        own[2] = vec4(
            self.origin.x as f32,
            self.origin.z as f32,
            self.mist(),
            open,
        );
        let hidden = match self.camera {
            Camera::Seat => 1 << train::PART,
            Camera::Outside => 1 << CARRIAGE,
        };
        let air = self.mists(car, sound.swell, open);
        Setting {
            sun: Sun {
                way: SUN.normalize(),
                colour: kelvin(4400.0) * vec3(11.5, 11.8, 9.6),
                beams: 0.0,
                about: car.translation.into(),
                radius: 30.0,
            },
            sky: vec3(0.15, 0.27, 0.42) * open,
            ground: vec3(0.13, 0.115, 0.085) * open,
            // The air out there is the shader's (`veil`); this is the tunnel's.
            fog: Fog {
                colour: vec3(0.6, 0.63, 0.73) * (0.1 + 0.9 * open),
                density: 0.00002,
                height: 160.0,
            },
            lamps,
            own,
            hidden,
            dry: 0,
            sparks: 0,
            close: Vec::new(),
            exposure: DAYLIGHT * (1.0 + 0.25 * dark + 1.3 * glare),
            bloom: 0.16 + 0.35 * glare,
            air,
        }
    }
}
