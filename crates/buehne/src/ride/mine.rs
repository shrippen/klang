//! Mine: a tunnel that opens into caverns, timber and lanterns, crystals, a track with carts.
//! At its borders the rock breaks into pieces that drift apart.

use glam::{Vec3, vec2, vec3};

use super::build::{Look, Looks, along, at, turned};
use super::world::{Here, Kind, Mood, PERIOD, World};
use crate::air::{Mist, Over};
use crate::light::{Fog, Lamp, kelvin, smoothstep};
use crate::mesh::{self, Mesh, fbm, hash, noise};
use crate::props::{Layer, Props};
use crate::sound::Sound;

pub struct Mine;

const KIND: Kind = Kind::Mine;
/// From one timber frame to the next; `PERIOD` holds a whole number of them.
const FRAMES: f32 = 14.0;
/// Lamps standing every `step` metres, of which the `count` nearest are looked at: each
/// fades before it leaves them.
fn fading(x: f32, step: f32, count: i32) -> f32 {
    let edge = count as f32 / 2.0 * step;
    1.0 - smoothstep(edge * 0.65, edge, x.abs())
}

const LANTERN: Vec3 = vec3(0.0, 1.85, -6.3);
const FLOOR: f32 = -3.0;

/// Damp over the floor and dust in the tunnel, as far as the mine is here (`much`).
pub(super) fn mists(much: f32, sound: &Sound) -> Vec<Mist> {
    if much <= 0.0 {
        return Vec::new();
    }
    // A little thicker as the music swells, slowly.
    let dense = much * (0.85 + 0.3 * sound.swell);
    let mist = |low, high, density: f32, ragged, billow, colour| Mist {
        over: Over::World,
        low,
        high,
        density: density * dense,
        ragged,
        billow,
        colour,
    };
    let damp = vec3(0.7, 0.8, 0.95);
    let dust = vec3(0.95, 0.85, 0.7);
    vec![
        mist(FLOOR - 0.6, FLOOR + 1.6, 0.12, 1.0, 5.0, damp),
        mist(FLOOR, 7.0, 0.0004, 0.3, 14.0, dust),
    ]
}

impl World for Mine {
    fn props(&self, props: &mut Props) {
        rock(props);
        timber(props);
        lanterns(props);
        crystals(props);
        rails(props);
        rubble(props);
    }

    fn mood(&self, here: &Here) -> Mood {
        Mood {
            sun: Vec3::ZERO,
            way: vec3(0.2, 1.0, -0.3),
            beams: 0.0,
            // A drop: the cavern is wide and bright, its air clears.
            sky: vec3(0.003, 0.0055, 0.012) + vec3(0.022, 0.033, 0.052) * here.glory,
            ground: vec3(0.004, 0.003, 0.004) + vec3(0.026, 0.019, 0.015) * here.glory,
            fog: Fog {
                colour: vec3(0.0025, 0.003, 0.005),
                density: 0.012 * (1.0 - 0.5 * here.glory),
                height: 60.0,
            },
            glow: vec3(0.16, 0.065, 0.012) * (0.8 + 0.2 * here.sound.low),
            spill: 0.02,
        }
    }

    fn lamps(&self, here: &Here, weight: &dyn Fn(f32) -> f32, lamps: &mut Vec<Lamp>) {
        let flame = kelvin(2200.0);
        let sound = here.sound;
        // Low in a calm part, far up at a drop. What the beat adds comes on top and is not
        // multiplied by the drop: a cavern lit up wide must not flash with every hit.
        let steady = 1.0 - 0.35 * sound.calm;
        let course = steady * (1.0 + 0.25 * here.glory);
        // Bass in every lamp; a hit of it in the lanterns alone.
        let bass = sound.low;
        // A hit of it flares every second lantern while the others duck, the other way round
        // on the next beat: the tunnel's light moves, in sum it hardly does.
        // Islands of light, dark rock between them.
        for x in here.every(FRAMES / 2.0, FRAMES, 3) {
            let hit = sound.onset[0]
                * if here.takes_turn((here.along(x) / FRAMES).floor()) {
                    1.8
                } else {
                    -1.6
                };
            let struck = 0.2 * bass + hit;
            let much = fading(x, FRAMES, 3) * weight(x) * (50.0 * course + 5.0 * struck * steady);
            // A little before and behind in turn: the light grazes the rock and its timber.
            lamps.push(
                Lamp::bulb(
                    vec3(x + 0.7, LANTERN.y - 0.3, LANTERN.z - 1.9),
                    17.0,
                    flame * much,
                )
                .halo(0.02),
            );
        }
        // Lamps out of sight under the roof: light falls steeply down the walls and draws
        // every edge of the rock.
        for x in here.every(0.0, FRAMES, 3) {
            let much = fading(x, FRAMES, 3) * weight(x) * (22.0 * course + 2.0 * bass * steady);
            lamps.push(Lamp::bulb(vec3(x, 5.6, -13.5), 14.0, kelvin(3200.0) * much));
        }
        // Low lamps close under the rock: their light creeps up it and draws the relief.
        for x in here.every(2.0, FRAMES * 0.75, 5) {
            let along = here.along(x);
            let lit = 30.0 * course + 2.0 * bass * steady;
            let much = fading(x, FRAMES * 0.75, 5) * weight(x) * lit;
            let place = wall(along, -0.3) + vec3(x - along, -0.2, 1.3);
            lamps.push(Lamp::bulb(place, 14.0, kelvin(2900.0) * much));
        }
        crystal_lamps(here, weight, course, lamps);
        // Light through a shaft in the roof of each cavern, thrown down with the mids.
        for x in here.every(CAVERN, PERIOD / 3.0, 2) {
            // A shaft out of sight would only take a place from a lamp that is seen.
            let near = 1.0 - smoothstep(35.0, 45.0, x.abs());
            if near <= 0.0 {
                continue;
            }
            let much = near * weight(x) * (220.0 * course + 30.0 * sound.mid * steady);
            let place = vec3(x, 17.0, -19.0);
            let cold = vec3(0.45, 0.8, 1.0);
            lamps.push(Lamp::spot(place, 44.0, cold * much, vec3(0.08, -1.0, 0.12), 0.3).halo(0.6));
        }
    }
}

/// The crystals light the rock behind them in their own colours. `course`: how far up the
/// song's course has the cavern.
fn crystal_lamps(here: &Here, weight: &dyn Fn(f32) -> f32, course: f32, lamps: &mut Vec<Lamp>) {
    let sound = here.sound;
    let steady = 1.0 - 0.35 * sound.calm;
    let near = (here.along(0.0) / PERIOD * CLUSTERS as f32) as usize;
    for n in (near + CLUSTERS - 5..near + CLUSTERS + 6).map(|n| n % CLUSTERS) {
        let cluster = Cluster::new(n);
        let x = here.nearest(cluster.x);
        // Fades before its cluster leaves the ones looked at.
        let near = 1.0 - smoothstep(20.0, 28.0, x.abs());
        // A build lights them one after another, from the left.
        let turn = smoothstep(-20.0, 16.0, x);
        let built = smoothstep(turn, turn + 0.15, sound.build * 1.15);
        let hit = if here.takes_turn(n as f32) {
            4.0 * sound.onset[1]
        } else {
            0.0
        };
        let mids = 5.0 * sound.mid + hit;
        let lit = 26.0 * course * (1.0 + 0.3 * built) + mids * steady;
        let much = near * weight(x) * lit;
        let place = vec3(x, cluster.floor + 1.6, cluster.z - 0.8);
        // Bright sound, colder light.
        let colour = cluster.tint.lerp(vec3(0.3, 0.45, 0.6), 0.5 * sound.bright);
        lamps.push(Lamp::bulb(place, 11.0, colour * much));
    }
}

const CLUSTERS: usize = 64;

/// Where a cluster of crystals grows.
struct Cluster {
    x: f32,
    z: f32,
    /// The height of the rock it stands on.
    floor: f32,
    /// How wide the cavern is there, 0..1.
    wide: f32,
    tint: Vec3,
}

impl Cluster {
    fn new(n: usize) -> Self {
        let n = n as f32;
        let x = n / CLUSTERS as f32 * PERIOD + hash(n) * 4.0;
        let wide = cavern(x);
        let teal = hash(n * 5.0) > 0.45;
        Self {
            x,
            // Near the wall, so that their colours fall on it.
            z: wall(x.rem_euclid(PERIOD), -0.35).z + 1.4 + hash(n * 3.0) * (1.5 + 6.0 * wide),
            floor: FLOOR - 0.6 - 2.2 * wide,
            wide,
            tint: if teal {
                vec3(0.02, 0.5, 0.45)
            } else {
                vec3(0.36, 0.05, 0.75)
            },
        }
    }
}

/// Where the first of the three caverns is widest.
const CAVERN: f32 = 70.0;

/// How far the walls are, 0 a tunnel, 1 a cavern. Meets itself after `PERIOD`.
fn cavern(x: f32) -> f32 {
    let wave = (x - CAVERN) / PERIOD * 3.0 * std::f32::consts::TAU;
    smoothstep(0.22, 0.82, 0.5 + 0.5 * wave.cos())
}

/// Where the rock is, `x` metres along and `a` radians up from the back wall's middle.
fn wall(x: f32, a: f32) -> Vec3 {
    // Noise that meets itself after `PERIOD`: taken from a circle.
    let (sin, cos) = (x / PERIOD * std::f32::consts::TAU).sin_cos();
    let ring = |many: f32, off: f32, up: f32| vec3(cos * many + off, sin * many + off, up);
    let big = fbm(ring(14.0, 40.0, a * 1.6 + 9.0)) - 0.45;
    let small = fbm(ring(50.0, 90.0, a * 5.0 + 3.0)) - 0.45;
    // Sharp ledges where this noise folds, upright ribs where the other does.
    let ledge = (noise(ring(24.0, 20.0, a * 4.5)) - 0.5).abs();
    let rib = (noise(ring(75.0, 60.0, a * 0.7)) - 0.5).abs();
    let rough = big * 8.0 + small * 3.6 - ledge * 6.5 - rib * 5.0 + 2.0;

    let wide = cavern(x);
    let r = 8.6 + wide * 17.0 + rough * (0.4 + 0.5 * wide);
    let floor = FLOOR - 1.2 - 2.5 * wide + 0.3 * (rough * 0.5).max(-2.0);
    let y = (2.0 + a.sin() * r * 0.74).max(floor);
    vec3(x, y, -7.4 - a.cos() * r * 1.05)
}

fn rock(props: &mut Props) {
    const LONG: usize = 420;
    const ROUND: usize = 48;
    let point = |i: usize, j: usize| {
        let a = -2.1 + j as f32 / ROUND as f32 * 4.0;
        let at = wall((i % LONG) as f32 / LONG as f32 * PERIOD, a);
        vec3(i as f32 / LONG as f32 * PERIOD, at.y, at.z)
    };
    let mut shell = Mesh::default();
    for i in 0..LONG {
        for j in 0..ROUND {
            let first = shell.corners.len();
            let four = [
                point(i, j),
                point(i + 1, j),
                point(i + 1, j + 1),
                point(i, j + 1),
            ];
            shell.face(four);
            let hub = (four[0] + four[2]) / 2.0;
            let shade = 0.9 + 0.2 * hash(i as f32 * 1.3 + j as f32 * 57.0);
            for corner in &mut shell.corners[first..] {
                corner.hub = hub;
                corner.paint = Vec3::splat(shade);
            }
        }
    }
    smooth_shell(&mut shell);
    let stone = along(
        KIND,
        at(Vec3::ZERO, Vec3::ONE),
        vec3(0.25, 0.2, 0.17),
        [1.0, 0.0],
    );
    props.add(
        KIND.part(),
        Layer::Solid,
        shell,
        vec![stone.rough(0.82).look(Look::Rock)],
    );
}

/// Normals across the pieces, which stay apart: each keeps its own hub.
fn smooth_shell(shell: &mut Mesh) {
    let mut sums = std::collections::HashMap::new();
    let key = |p: Vec3| {
        (
            (p.x.rem_euclid(PERIOD) * 500.0) as i32,
            (p.y * 500.0) as i32,
            (p.z * 500.0) as i32,
        )
    };
    for corner in &shell.corners {
        *sums.entry(key(corner.at)).or_insert(Vec3::ZERO) += corner.normal;
    }
    for corner in &mut shell.corners {
        let sum = sums[&key(corner.at)].normalize_or(corner.normal);
        // Mostly flat: rock has edges.
        corner.normal = (sum + corner.normal * 1.4).normalize();
    }
}

fn timber(props: &mut Props) {
    let mut frame = Mesh::default();
    let beam = mesh::block(0.05);
    frame
        .join(
            &beam,
            at(vec3(0.0, 0.6, -7.6), vec3(0.5, 8.8, 0.5)),
            Vec3::ONE,
        )
        .join(
            &beam,
            at(vec3(0.0, 4.7, -4.6), vec3(0.55, 0.5, 7.4)),
            Vec3::splat(0.9),
        )
        .join(
            &beam,
            turned(vec3(0.0, 3.8, -6.8), vec3(0.28, 2.6, 0.28), Vec3::X * 0.75),
            Vec3::splat(1.1),
        )
        .join(
            &beam,
            at(vec3(0.0, 1.2, -7.55), vec3(0.62, 0.3, 0.62)),
            Vec3::splat(0.3),
        );
    let places = || (0..(PERIOD / FRAMES) as i32).map(|i| (i as f32 + 0.5) * FRAMES);
    let frames = places().map(|x| {
        let lean = (hash(x) - 0.5) * 0.06;
        let by = turned(vec3(x, 0.0, 0.0), Vec3::ONE, vec3(0.0, lean, lean));
        along(KIND, by, vec3(0.2, 0.105, 0.05), [0.0, 0.0])
            .rough(0.8)
            .look(Look::Wood)
            .seed(hash(x + 1.0))
    });
    props.add(KIND.part(), Layer::Solid, frame, frames.collect());
    gallery(props);
}

/// A second row of timbering deeper in: posts, a cap over them and their braces, where the
/// tunnel is narrow.
fn gallery(props: &mut Props) {
    let beam = mesh::block(0.05);
    let mut set = Mesh::default();
    for x in [-3.5, 3.5] {
        let post = at(vec3(x, -0.9, 0.0), vec3(0.34, 6.6, 0.34));
        set.join(&beam, post, Vec3::ONE);
        let side = f32::signum(x);
        let brace = turned(
            vec3(x - side * 0.8, 1.6, 0.0),
            vec3(0.2, 2.3, 0.2),
            Vec3::Z * side * 0.75,
        );
        set.join(&beam, brace, Vec3::splat(0.8));
    }
    let cap = at(vec3(0.0, 2.5, 0.0), vec3(8.2, 0.42, 0.45));
    set.join(&beam, cap, Vec3::splat(1.15));
    let places = (0..(PERIOD / FRAMES) as i32).map(|i| i as f32 * FRAMES);
    let sets = places.filter(|x| cavern(*x) < 0.6).map(|x| {
        let by = at(vec3(x, 0.0, -12.6), Vec3::ONE);
        along(KIND, by, vec3(0.24, 0.13, 0.06), [0.0, 0.0])
            .rough(0.75)
            .look(Look::Wood)
            .seed(hash(x + 2.0))
    });
    props.add(KIND.part(), Layer::Solid, set, sets.collect());
}

/// Broken stone beside the track: dark shapes before the lit wall.
fn rubble(props: &mut Props) {
    let stones = (0..260).map(|i| {
        let n = i as f32;
        let size = 0.25 + 1.1 * hash(n * 3.0).powi(3);
        let place = vec3(
            n / 260.0 * PERIOD + hash(n) * 2.0,
            FLOOR - 0.7 + size * 0.25,
            -7.0 - hash(n * 7.0) * 3.0,
        );
        let turn = vec3(hash(n * 5.0) * 0.6, hash(n * 9.0) * 6.0, 0.0);
        let by = turned(place, vec3(size, size * 0.7, size), turn);
        along(KIND, by, vec3(0.17, 0.13, 0.11), [0.0, 0.0])
            .rough(0.6)
            .look(Look::Rock)
    });
    let stone = mesh::boulder(7.0, 8);
    props.add(KIND.part(), Layer::Solid, stone, stones.collect());
}

/// One lantern at each timber frame: a cage and its flame.
fn lanterns(props: &mut Props) {
    let beam = mesh::block(0.05);
    let places = || (0..(PERIOD / FRAMES) as i32).map(|i| (i as f32 + 0.5) * FRAMES);

    let iron = |points: &[(f32, f32)]| {
        mesh::lathe(
            &points.iter().map(|p| vec2(p.0, p.1)).collect::<Vec<_>>(),
            12,
        )
    };
    let mut cage = iron(&[
        (0.0, 0.2),
        (0.24, 0.2),
        (0.1, 0.36),
        (0.03, 0.4),
        (0.02, 2.6),
        (0.0, 2.6),
    ]);
    cage.join(
        &iron(&[(0.0, -0.32), (0.2, -0.32), (0.2, -0.24), (0.0, -0.24)]),
        at(Vec3::ZERO, Vec3::ONE),
        Vec3::ONE,
    );
    for i in 0..4 {
        let (sin, cos) = (i as f32 * std::f32::consts::FRAC_PI_2).sin_cos();
        cage.join(
            &beam,
            at(vec3(cos * 0.17, -0.03, sin * 0.17), vec3(0.03, 0.5, 0.03)),
            Vec3::ONE,
        );
    }
    let hang = |x: f32| at(vec3(x, LANTERN.y, LANTERN.z), Vec3::ONE);
    let cages = places().map(|x| {
        along(KIND, hang(x), vec3(0.06, 0.05, 0.045), [2.0, x])
            .rough(0.5)
            .metal(0.8)
    });
    props.add(KIND.part(), Layer::Bare, cage, cages.collect());
    let flames = places().map(|x| {
        along(KIND, hang(x), vec3(1.0, 0.42, 0.1), [2.0, x])
            .glow(8.0)
            .look(Look::Low)
    });
    props.add(
        KIND.part(),
        Layer::Bare,
        iron(&[
            (0.0, -0.22),
            (0.12, -0.2),
            (0.13, 0.08),
            (0.05, 0.18),
            (0.0, 0.18),
        ]),
        flames.collect(),
    );
}

fn crystals(props: &mut Props) {
    let long = mesh::lathe(
        &[
            vec2(0.0, -0.5),
            vec2(0.36, -0.5),
            vec2(0.5, 0.18),
            vec2(0.0, 0.5),
        ],
        6,
    );
    let mut faceted = Mesh::default();
    for f in long.order.as_chunks::<3>().0 {
        let [a, b, c] = [0, 1, 2].map(|i| long.corners[f[i] as usize].at);
        let normal = (b - a).cross(c - a).normalize_or(Vec3::Y);
        let first = faceted.corners.len() as u32;
        for at in [a, b, c] {
            faceted.corner(at, normal, vec2(at.x, at.y));
        }
        faceted.order.extend([first, first + 1, first + 2]);
    }
    let mut grown = Vec::new();
    for cluster in 0..CLUSTERS {
        let n = cluster as f32;
        let Cluster {
            x,
            z,
            floor,
            wide,
            tint,
        } = Cluster::new(cluster);
        for i in 0..6 {
            let m = n * 9.0 + i as f32;
            let tall = (0.7 + 2.6 * hash(m).powi(2)) * (0.6 + wide);
            let lean = vec3(
                (hash(m + 1.0) - 0.5) * 1.1,
                hash(m + 2.0) * 3.0,
                (hash(m + 3.0) - 0.5) * 1.1,
            );
            let place = vec3(
                x + (hash(m + 4.0) - 0.5) * 1.6,
                floor + tall * 0.42,
                z + (hash(m + 5.0) - 0.5) * 1.4,
            );
            let by = turned(place, vec3(0.24 * tall, tall, 0.24 * tall), lean);
            grown.push(
                along(KIND, by, tint, [0.0, 0.0])
                    .rough(0.12)
                    .look(Look::Crystal)
                    .seed(hash(n * 11.0)),
            );
        }
    }
    props.add(KIND.part(), Layer::Solid, faceted, grown);
}

fn rails(props: &mut Props) {
    let mut iron = Vec::new();
    for i in 0..42 {
        for z in [-5.3, -6.3] {
            let by = at(
                vec3((i as f32 + 0.5) * 10.0, FLOOR + 0.28, z),
                vec3(10.0, 0.13, 0.08),
            );
            iron.push(
                along(KIND, by, vec3(0.34, 0.27, 0.2), [0.0, 0.0])
                    .rough(0.35)
                    .metal(0.9),
            );
        }
    }
    props.add(KIND.part(), Layer::Bare, mesh::block(0.0), iron);
    let ties = (0..350).map(|i| {
        let by = turned(
            vec3(i as f32 * 1.2, FLOOR + 0.12, -5.8),
            vec3(0.26, 0.16, 1.9),
            Vec3::Y * (hash(i as f32) - 0.5) * 0.1,
        );
        along(KIND, by, vec3(0.13, 0.075, 0.04), [0.0, 0.0]).rough(0.9)
    });
    props.add(KIND.part(), Layer::Bare, mesh::block(0.05), ties.collect());

    let mut cart = Mesh::default();
    let plate = mesh::block(0.03);
    cart.join(
        &plate,
        at(vec3(0.0, 0.62, 0.0), vec3(1.9, 0.1, 1.1)),
        Vec3::ONE,
    );
    for side in [-1.0, 1.0] {
        cart.join(
            &plate,
            turned(
                vec3(0.0, 1.1, side * 0.62),
                vec3(2.0, 1.0, 0.07),
                Vec3::X * side * 0.16,
            ),
            Vec3::ONE,
        )
        .join(
            &plate,
            turned(
                vec3(side * 1.0, 1.1, 0.0),
                vec3(0.07, 1.0, 1.24),
                Vec3::Z * -side * 0.1,
            ),
            Vec3::ONE,
        );
        for x in [-0.6, 0.6] {
            let by = turned(
                vec3(x, 0.4, side * 0.5),
                vec3(0.42, 0.09, 0.42),
                Vec3::X * std::f32::consts::FRAC_PI_2,
            );
            cart.join(&mesh::tube(0.5, 14), by, Vec3::splat(0.5));
        }
    }
    cart.join(
        &mesh::boulder(3.0, 10),
        at(vec3(0.1, 1.4, 0.0), vec3(1.7, 0.9, 1.1)),
        vec3(0.5, 0.4, 0.33),
    );
    let carts = [30.0, 32.4, 34.8, 150.0, 152.4, 262.0, 264.4, 266.8, 380.0].map(|x| {
        along(
            KIND,
            at(vec3(x, FLOOR, -5.8), Vec3::ONE),
            vec3(0.19, 0.1, 0.07),
            [0.0, 0.0],
        )
        .rough(0.5)
        .metal(0.6)
    });
    props.add(KIND.part(), Layer::Solid, cart, carts.to_vec());
}
