//! City at night: rows of houses, each showing one band of the sound as a column of light, a
//! wet street with cars below the viaduct.

use glam::{Vec3, vec3};

use super::build::{Look, Looks, Place, along, at};
use super::world::{Here, Kind, Mood, PERIOD, World, layer};
use crate::air::{Haze, Mist};
use crate::light::{Lamp, kelvin, smoothstep};
use crate::mesh::{self, Mesh, hash};
use crate::props::{Layer, Props, Thing};
use crate::shape;

pub struct City;

const KIND: Kind = Kind::City;
/// The street lies this far below the train.
pub const STREET: f32 = -7.0;
/// How far out the street goes.
pub(super) const STREET_REACH: f32 = 170.0;
pub(super) const LAMPS: f32 = 21.0;
const LAMP_Z: f32 = -12.2;

/// `home.w` of what stands on a roof: `home.z` then leads from it to its house's middle,
/// by which both sink.
const ON_TOP: f32 = -1.0;

/// Rows of houses: how far off, how wide, how high, how far apart.
const ROWS: [[f32; 4]; 4] = [
    [-21.0, 11.0, 19.0, 1.6],
    [-39.0, 14.0, 32.0, 2.5],
    [-66.0, 19.0, 52.0, 3.0],
    [-112.0, 30.0, 84.0, 5.0],
];

impl World for City {
    /// Wet haze drifting low over the street: it catches the headlights and lanterns.
    fn mists(&self) -> Vec<Mist> {
        vec![Mist {
            colour: vec3(3.8, 3.8, 4.8),
            reach: 60.0,
            ..layer(STREET - 0.5, STREET + 5.0, 0.011, 1.0, 6.0)
        }]
    }

    fn props(&self, props: &mut Props) {
        houses(props);
        street(props);
        cars(props);
    }

    fn mood(&self, here: &Here) -> Mood {
        let low = here.sound.low;
        Mood {
            sun: vec3(0.11, 0.15, 0.3),
            way: vec3(0.5, 0.42, -0.75),
            beams: 0.1,
            sky: vec3(0.022, 0.028, 0.07),
            ground: vec3(0.04, 0.019, 0.01) * (0.9 + 0.2 * low + 0.6 * here.glory),
            haze: Haze {
                colour: vec3(0.015, 0.01, 0.028) * (0.9 + 0.2 * low),
                density: 0.007,
                height: 34.0,
            },
            glow: vec3(0.07, 0.07, 0.2) * (0.85 + 0.2 * low),
            spill: 0.3,
        }
    }

    fn lamps(&self, here: &Here, weight: &dyn Fn(f32) -> f32, lamps: &mut Vec<Lamp>) {
        let sodium = kelvin(2100.0);
        for x in here.every(LAMPS / 2.0, LAMPS, 5) {
            // A hit of the bass jumps in every second lantern while the others duck, and
            // the other way round on the next beat: the street moves, its light in sum
            // hardly does.
            let answers = here.takes_turn((here.along(x) / LAMPS).floor());
            let hit = here.sound.onset[0] * if answers { 1.0 } else { -0.6 };
            let bass = 4.0 * here.sound.low + 24.0 * hit;
            let much = weight(x) * (34.0 + bass);
            let place = vec3(x, STREET + 6.0, LAMP_Z + 1.2);
            let cone = Lamp::spot(place, 13.0, sodium * much, Vec3::NEG_Y, 1.0);
            lamps.push(
                Lamp {
                    shadow: false,
                    ..cone
                }
                // Their cones in the hazy air swell with the hit.
                .halo(0.12 + 0.11 * hit),
            );
        }
        headlights(here, weight, lamps);
    }
}

pub(super) const CARS: usize = 18;
/// Cars are drawn larger than life: the street is far below.
const CAR_SIZE: f32 = 1.35;
/// Where the two lanes run.
pub(super) const LANES: [f32; 2] = [-15.6, -18.3];
/// Metres a second of the near lane, and how much faster the far one is.
pub(super) const CAR_SPEED: f32 = 8.0;
pub(super) const LANE_FASTER: f32 = 1.5;
/// How unevenly the cars of a lane stand: `JITTER` of a place at most, picked by the car's
/// number (the far lane's numbers from `LANE_SHIFT` on) times `JITTER_STEP`.
pub(super) const JITTER: f32 = 0.7;
pub(super) const JITTER_STEP: f32 = 0.618;
pub(super) const LANE_SHIFT: f32 = 40.0;

/// The `i`-th car of a lane: where it starts, and its metres a second (below 0 leftwards).
/// `street` in `city.wgsl` places their mirror images by the same rule.
fn driver(lane: usize, i: usize) -> (Vec3, f32) {
    let n = i as f32 + lane as f32 * LANE_SHIFT;
    let way = if lane == 0 { 1.0 } else { -1.0 };
    let jitter = JITTER * (n * JITTER_STEP).fract();
    let place = vec3(
        (i as f32 + jitter) * PERIOD / CARS as f32,
        STREET,
        LANES[lane],
    );
    (place, way * (CAR_SPEED + lane as f32 * LANE_FASTER))
}

/// What the cars near the window throw on the wet road ahead of them.
fn headlights(here: &Here, weight: &dyn Fn(f32) -> f32, lamps: &mut Vec<Lamp>) {
    for (place, speed) in (0..2).flat_map(|lane| (0..CARS).map(move |i| driver(lane, i))) {
        let x = here.nearest(place.x + speed * here.time);
        // Fades before it is left out.
        let near = 1.0 - smoothstep(16.0, 24.0, x.abs());
        if near <= 0.0 {
            continue;
        }
        let way = speed.signum();
        let at = vec3(x + way * 3.0, STREET + 1.1, place.z);
        let beam = Lamp::spot(
            at,
            13.0,
            vec3(1.0, 0.86, 0.62) * (30.0 * near * weight(x)),
            vec3(way, -0.22, 0.0),
            0.6,
        );
        lamps.push(Lamp {
            shadow: false,
            ..beam
        });
    }
}

fn houses(props: &mut Props) {
    let (mut bodies, mut tops, mut masts) = (Vec::new(), Vec::new(), Vec::new());
    for [z, wide, high, gap] in ROWS {
        let mut x = 0.0;
        while x < PERIOD - wide * 0.6 {
            let n = x * 1.7 + z;
            let w = (wide * (0.75 + 0.5 * hash(n))).min(PERIOD - x - gap);
            let h = high * (0.42 + 0.75 * hash(n + 1.0));
            let deep = wide * 0.8;
            let place = vec3(
                x + w / 2.0,
                STREET + h / 2.0,
                z - deep / 2.0 - hash(n + 2.0) * 3.0,
            );
            let tint = Vec3::splat(0.05).lerp(vec3(0.13, 0.07, 0.05), hash(n + 3.0));
            let seed = hash(n + 4.0);
            let house = along(KIND, at(place, vec3(w, h, deep)), tint, [w, h]).rough(0.55);
            bodies.push(house.look(Look::House).seed(seed));

            let roof = place.y + h / 2.0;
            for i in 0..3 {
                let m = n + 10.0 + i as f32;
                let size = vec3(
                    w * (0.12 + 0.2 * hash(m)),
                    0.8 + 2.4 * hash(m + 5.0),
                    deep * 0.3,
                );
                let on = vec3(
                    place.x + (hash(m + 7.0) - 0.5) * w * 0.7,
                    roof + size.y / 2.0,
                    place.z + deep * 0.2,
                );
                let more = [place.x - on.x, ON_TOP];
                tops.push(along(KIND, at(on, size), tint * 0.8, more).rough(0.8));
            }
            if seed > 0.55 {
                let tall = 3.0 + 6.0 * hash(n + 6.0);
                let on = vec3(place.x, roof + tall / 2.0, place.z);
                masts.push(along(
                    KIND,
                    at(on, vec3(0.12, tall, 0.12)),
                    Vec3::splat(0.04),
                    [w, h],
                ));
                let red = at(on + Vec3::Y * (tall / 2.0), Vec3::splat(0.4));
                masts.push(
                    along(KIND, red, vec3(1.0, 0.05, 0.03), [w, h])
                        .glow(5.0)
                        .look(Look::Low),
                );
            }
            x += w + gap * (0.6 + 0.8 * hash(n + 8.0));
        }
    }
    props.add(KIND.part(), Layer::Solid, mesh::block(0.0), bodies);
    tops.append(&mut masts);
    props.add(KIND.part(), Layer::Bare, mesh::block(0.02), tops);
}

fn street(props: &mut Props) {
    // Rides along with the train; its pattern is pulled through under it.
    let mut ground = Mesh::default();
    const PIECES: i32 = 44;
    for i in 0..PIECES {
        let (a, b) = (i - PIECES / 2, i + 1 - PIECES / 2);
        let x = [a as f32 * 10.0, b as f32 * 10.0];
        ground.face([
            vec3(x[0], 0.0, 4.0),
            vec3(x[1], 0.0, 4.0),
            vec3(x[1], 0.0, -STREET_REACH),
            vec3(x[0], 0.0, -STREET_REACH),
        ]);
    }
    weld_flat(&mut ground);
    let plane = Thing::new(at(vec3(0.0, STREET, 0.0), Vec3::ONE), Vec3::splat(0.035));
    let plane =
        plane
            .rough(0.35)
            .look(Look::Street)
            .home(glam::vec4(0.0, KIND as i32 as f32, 0.0, 0.0));
    props.add(KIND.part(), Layer::Bare, ground, vec![plane]);

    let mut post = Mesh::default();
    let bar = mesh::block(0.1);
    post.join(
        &mesh::tube(0.32, 10),
        at(vec3(0.0, 3.1, 0.0), vec3(0.16, 6.2, 0.16)),
        Vec3::ONE,
    )
    .join(
        &bar,
        at(vec3(0.0, 6.2, 0.6), vec3(0.09, 0.09, 1.4)),
        Vec3::ONE,
    )
    .join(
        &bar,
        at(vec3(0.0, 6.2, 1.2), vec3(0.34, 0.12, 0.7)),
        Vec3::ONE,
    );
    let places = || (0..(PERIOD / LAMPS) as i32).map(|i| (i as f32 + 0.5) * LAMPS);
    let posts = places().map(|x| {
        let by = at(vec3(x, STREET, LAMP_Z), Vec3::ONE);
        along(KIND, by, vec3(0.06, 0.065, 0.075), [0.0, 6.0])
            .rough(0.4)
            .metal(0.7)
    });
    props.add(KIND.part(), Layer::Solid, post, posts.collect());
    let bulbs = places().map(|x| {
        let by = at(vec3(x, STREET + 6.12, LAMP_Z + 1.2), vec3(0.28, 0.07, 0.6));
        along(KIND, by, vec3(1.0, 0.5, 0.16), [0.0, 6.0])
            .glow(9.0)
            .look(Look::Low)
    });
    props.add(KIND.part(), Layer::Bare, mesh::block(0.1), bulbs.collect());
    let walls = [(-0.35, -3.05, 0.9, 0.22), (-1.1, -3.0, 0.14, 0.5)].map(|(y, z, high, deep)| {
        // The viaduct's parapet, under the window's edge.
        let by = at(vec3(0.0, STREET + 5.1 + y, z), vec3(420.0, high, deep));
        Thing::new(by, vec3(0.1, 0.09, 0.085))
            .rough(0.8)
            .look(Look::Concrete)
            .home(glam::vec4(0.0, KIND as i32 as f32, 0.0, 0.0))
    });
    props.add(KIND.part(), Layer::Bare, mesh::block(0.0), walls.to_vec());
}

/// One plane instead of pieces, so it can sink evenly.
fn weld_flat(mesh: &mut Mesh) {
    mesh::weld(mesh);
    mesh.smooth();
}

/// A car's body, its head lights and its tail lights.
fn car_meshes() -> [Mesh; 3] {
    let side = [
        (-2.1, 0.25),
        (2.1, 0.25),
        (2.15, 0.62),
        (1.25, 0.8),
        (0.62, 1.28),
        (-0.95, 1.3),
        (-1.75, 0.86),
        (-2.12, 0.78),
    ];
    let side: Vec<_> = side.iter().map(|p| glam::vec2(p.0, p.1)).collect();
    let mut car = shape::push(&side, 1.7);
    for corner in &mut car.corners {
        corner.at.z -= 0.85;
        // The cabin is narrower than the body.
        corner.at.z *= 1.0 - 0.22 * ((corner.at.y - 0.8) / 0.5).clamp(0.0, 1.0);
        let glassy = corner.normal.z == 0.0
            && corner.normal.y > 0.2
            && corner.normal.y < 0.95
            && corner.at.y > 0.79;
        corner.paint = if glassy { Vec3::splat(0.15) } else { Vec3::ONE };
        // The flat sides bulge for the light alone: the street's mirror sweeps over the
        // lacquer, from the wet road up into the sky.
        if corner.normal.z.abs() > 0.9 {
            let bulge = vec3(corner.at.x * 0.16, (corner.at.y - 0.75) * 0.9, 0.0);
            corner.normal = (corner.normal + bulge).normalize_or(Vec3::Z);
        }
    }
    let wheel = mesh::tube(0.5, 18);
    for (x, z) in [(-1.3, 0.8), (1.3, 0.8), (-1.3, -0.8), (1.3, -0.8)] {
        let by = super::build::turned(
            vec3(x, 0.32, z),
            vec3(0.64, 0.2, 0.64),
            Vec3::X * std::f32::consts::FRAC_PI_2,
        );
        car.join(&wheel, by, Vec3::splat(0.05));
    }
    let mut lights = [Mesh::default(), Mesh::default()];
    for z in [-0.6, 0.6] {
        lights[0].join(
            &mesh::block(0.1),
            at(vec3(2.16, 0.55, z), vec3(0.06, 0.14, 0.36)),
            Vec3::ONE,
        );
        lights[1].join(
            &mesh::block(0.1),
            at(vec3(-2.13, 0.66, z), vec3(0.06, 0.12, 0.4)),
            Vec3::ONE,
        );
    }
    let [heads, tails] = lights;
    [car, heads, tails]
}

fn cars(props: &mut Props) {
    let paints = [
        vec3(0.5, 0.03, 0.03),
        vec3(0.04, 0.12, 0.35),
        vec3(0.45, 0.45, 0.48),
        vec3(0.03, 0.3, 0.28),
        vec3(0.55, 0.34, 0.03),
    ];
    let mut things = [Vec::new(), Vec::new(), Vec::new()];
    for lane in 0..2 {
        for i in 0..CARS {
            let (place, speed) = driver(lane, i);
            let by = super::build::turned(
                place,
                Vec3::splat(CAR_SIZE),
                Vec3::Y
                    * if speed < 0.0 {
                        std::f32::consts::PI
                    } else {
                        0.0
                    },
            );
            let home = glam::vec4(Place::Road as i32 as f32, KIND as i32 as f32, speed, 1.5);
            things[0].push(
                Thing::new(by, paints[i % paints.len()])
                    .rough(0.14)
                    .metal(0.55)
                    // A little of their own light: the paint reads in the dark street.
                    .glow(0.035)
                    .home(home),
            );
            things[1].push(Thing::new(by, vec3(1.0, 0.9, 0.7)).glow(16.0).home(home));
            things[2].push(
                Thing::new(by, vec3(1.0, 0.025, 0.012))
                    .glow(9.0)
                    .look(Look::Low)
                    .home(home),
            );
        }
    }
    let [bodies, front, back] = things;
    let [car, heads, tails] = car_meshes();
    props.add(KIND.part(), Layer::Bare, car, bodies);
    props.add(KIND.part(), Layer::Bare, heads, front);
    props.add(KIND.part(), Layer::Bare, tails, back);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A flat side mirrors one colour all over; lacquer on a bulging side sweeps from the
    /// wet street up into the sky.
    #[test]
    fn a_cars_side_bulges_for_the_mirror() {
        let [car, ..] = car_meshes();
        let side = car
            .corners
            .iter()
            .filter(|c| c.normal.z > 0.5 && c.at.z > 0.5);
        let ups: Vec<f32> = side.map(|c| c.normal.y).collect();
        let (low, high) = ups
            .iter()
            .fold((1.0f32, -1.0f32), |(l, h), &y| (l.min(y), h.max(y)));
        assert!(
            low < -0.2 && high > 0.2,
            "the side mirrors from {low} to {high}"
        );
    }
}
