//! Throwaway: one song's way through its own land.
//!   route still <window|ahead> <width> <height> <out> <second>...
//!   route video <window|ahead> <from> <seconds> <width> <height> <fps>    raw RGBA to stdout
#![allow(clippy::print_stdout)]

#[path = "route/world.rs"]
mod world;

use std::borrow::Cow;
use std::io::Write;

use klang_buehne::glam::{Affine3A, Mat3, Quat, Vec2, Vec3, Vec4, vec2, vec3, vec4};
use klang_buehne::gpu::Gpu;
use klang_buehne::land::Land;
use klang_buehne::light::{Fog, Lamp, Sun, kelvin};
use klang_buehne::mesh::{self, Mesh};
use klang_buehne::props::{Id, Layer, Props, Thing};
use klang_buehne::quality::Quality;
use klang_buehne::ride;
use klang_buehne::scene::{OWN, Scene, Setting};
use klang_buehne::sound::{BANDS, Ear, Heard, Sound};
use klang_buehne::stage::{Now, Stage};
use klang_buehne::still::still;
use klang_buehne::view::{Lens, View};
use world::{Post, Way, rise};

const FPS: f32 = 60.0;
const RAIL: f32 = -2.62;
const OUTSIDE: u32 = 5;

fn table<const N: usize>(name: &str) -> Vec<[f32; N]> {
    let dir = std::env::var("ROUTE").expect("ROUTE");
    let bytes = std::fs::read(format!("{dir}/{name}")).expect("a table");
    let all: Vec<f32> = bytes
        .as_chunks::<4>()
        .0
        .iter()
        .map(|b| f32::from_le_bytes(*b))
        .collect();
    all.as_chunks::<N>().0.to_vec()
}

#[derive(Clone, Copy, PartialEq)]
enum Eye {
    Window,
    Ahead,
}

struct Route {
    frames: Vec<[f32; 16]>,
    feed: Vec<[f32; 36]>,
    land: Land,
    props: Props,
    cabin: Vec<(Id, Thing, Affine3A)>,
    chapels: Vec<Vec3>,
    eye: Eye,
    at: usize,
    clock: f32,
    travel: f32,
    bass: f32,
}

fn thing(by: Affine3A, colour: Vec3, look: f32) -> Thing {
    Thing::new(by, colour).rough(0.85).kind(look)
}
fn put(at: Vec3, turn: f32, size: Vec3) -> Affine3A {
    Affine3A::from_scale_rotation_translation(size, Quat::from_rotation_y(-turn), at)
}

/// A band along the way: `(left, up)` edges, outside upwards.
fn band(posts: &[Post], edges: &[(f32, f32)]) -> Mesh {
    let mut mesh = Mesh::default();
    for p in posts {
        let left = vec3(p[3].sin(), 0.0, -p[3].cos());
        for (i, (l, u)) in edges.iter().enumerate() {
            let at = vec3(p[0], p[1] + u, p[2]) + left * *l;
            mesh.corner(at, Vec3::Y, vec2(i as f32, p[9]));
        }
    }
    mesh::grid(&mut mesh, 0, edges.len() as u32, posts.len() as u32);
    mesh.smooth();
    if mesh.corners.iter().map(|c| c.normal.y).sum::<f32>() < 0.0 {
        mesh.order
            .as_chunks_mut::<3>()
            .0
            .iter_mut()
            .for_each(|f| f.swap(1, 2));
        mesh.smooth();
    }
    mesh
}

fn chapel() -> Mesh {
    let mut m = Mesh::default();
    let b = mesh::block(0.01);
    let at = |x, y, z, a, h, c| {
        Affine3A::from_scale_rotation_translation(vec3(a, h, c), Quat::IDENTITY, vec3(x, y, z))
    };
    let (wall, roof) = (vec3(0.62, 0.58, 0.5), vec3(0.09, 0.05, 0.045));
    m.join(&b, at(0.0, 2.2, 0.0, 8.0, 5.0, 5.0), wall);
    let tilt = |s: f32| {
        Affine3A::from_scale_rotation_translation(
            vec3(8.6, 0.25, 4.3),
            Quat::from_rotation_x(s * 0.86),
            vec3(0.0, 5.9, s * 1.35),
        )
    };
    m.join(&b, tilt(1.0), roof).join(&b, tilt(-1.0), roof);
    m.join(&b, at(4.6, 5.0, 0.0, 3.0, 11.0, 3.0), wall);
    m.join(&mesh::tube(0.0, 4), at(4.6, 13.6, 0.0, 4.4, 6.4, 4.4), roof);
    m
}

fn furnish(props: &mut Props, land: &Land, way: &Way, things: &[[f32; 8]]) -> Vec<Vec3> {
    let steel = vec3(0.3, 0.27, 0.25);
    let (stone, wood, warm) = (
        vec3(0.33, 0.31, 0.28),
        vec3(0.06, 0.04, 0.028),
        kelvin(2200.0),
    );
    let whole = |colour: Vec3, look: f32| vec![thing(Affine3A::IDENTITY, colour, look)];
    let (mid, dir, half) = way.leap;
    let over = |p: &Post| {
        (vec2(p[0], p[2]) - mid).dot(dir).abs() < half && vec2(p[0], p[2]).distance(mid) < 60.0
    };
    let (mut sleepers, mut chapels) = (Vec::new(), Vec::new());
    let runs = way.posts.split(over).flat_map(|run| {
        (0..run.len().saturating_sub(1))
            .step_by(30)
            .map(move |i| &run[i..(i + 31).min(run.len())])
    });
    for run in runs {
        let bed = [
            (3.3, -EDGE),
            (1.9, RAIL - 0.16),
            (-1.9, RAIL - 0.16),
            (-3.3, -EDGE),
        ];
        props.add(
            OUTSIDE,
            Layer::Solid,
            band(run, &bed),
            whole(vec3(0.21, 0.19, 0.17), 50.0),
        );
        for side in [0.72, -0.72] {
            let rail = [
                (side + 0.04, RAIL - 0.14),
                (side + 0.035, RAIL),
                (side - 0.035, RAIL),
                (side - 0.04, RAIL - 0.14),
            ];
            let shiny = thing(Affine3A::IDENTITY, steel, 0.0).metal(1.0).rough(0.3);
            props.add(OUTSIDE, Layer::Bare, band(run, &rail), vec![shiny]);
        }
        for pair in run.windows(2) {
            for k in 0..3 {
                let f = k as f32 / 3.0;
                let p: [f32; 4] =
                    std::array::from_fn(|i| pair[0][i] + (pair[1][i] - pair[0][i]) * f);
                sleepers.push(thing(
                    put(
                        vec3(p[0], p[1] + RAIL - 0.17, p[2]),
                        p[3],
                        vec3(0.24, 0.16, 2.5),
                    ),
                    wood * 1.3,
                    50.0,
                ));
            }
        }
    }
    props.add(OUTSIDE, Layer::Bare, mesh::block(0.02), sleepers);

    let left = |a: f32| vec3(a.sin(), 0.0, -a.cos());
    let (mut pillars, mut roofs, mut poles, mut lanterns, mut posts) =
        (vec![], vec![], vec![], vec![], vec![]);
    let mut lines: Vec<(usize, Vec3)> = Vec::new();
    let galleries: Vec<_> = things.iter().filter(|r| r[0] == 3.0).collect();
    for pair in galleries.windows(2) {
        let (a, b) = (
            vec3(pair[0][1], pair[0][2], pair[0][3]),
            vec3(pair[1][1], pair[1][2], pair[1][3]),
        );
        if a.distance(b) > 14.0 {
            continue;
        }
        let turn = pair[0][4];
        pillars.push(thing(
            put(
                a + left(turn) * 4.6 + Vec3::Y * 0.2,
                turn,
                vec3(0.8, 7.0, 0.9),
            ),
            stone,
            50.0,
        ));
        let along = (b - a).normalize();
        let right = along.cross(Vec3::Y).normalize();
        let frame = Mat3::from_cols(along, right.cross(along), right);
        let m = (a + b) * 0.5 + Vec3::Y * 3.75 - left(turn) * 0.6;
        roofs.push(thing(
            Affine3A::from_scale_rotation_translation(
                vec3(a.distance(b) + 0.3, 0.7, 12.0),
                Quat::from_mat3(&frame),
                m,
            ),
            stone * 0.85,
            50.0,
        ));
    }
    for r in things {
        let (at, turn) = (vec3(r[1], r[2], r[3]), r[4]);
        let ground = |p: Vec3| land.height(vec2(p.x, p.z));
        match r[0] as i32 {
            1 => {
                let foot = vec3(at.x, ground(at), at.z);
                chapels.push(foot);
            }
            2 => {
                let g = ground(at);
                let size = 0.5 * r[5];
                lanterns.push(
                    thing(
                        put(vec3(at.x, g + 3.6, at.z), 0.0, Vec3::splat(size * 1.3)),
                        warm,
                        51.0,
                    )
                    .glow(1.0)
                    .seed(r[6]),
                );
                posts.push(thing(
                    put(vec3(at.x, g + 1.4, at.z), 0.0, vec3(0.2, 4.4, 0.2)),
                    wood,
                    50.0,
                ));
            }
            4 if r[6] as i32 % 2 == 0 => {
                let p = at + left(turn) * 6.6;
                let foot = p.y - world::EYES;
                poles.push(thing(
                    put(vec3(p.x, foot + 2.7, p.z), turn, vec3(0.2, 6.6, 0.2)),
                    wood * 1.4,
                    50.0,
                ));
                poles.push(thing(
                    put(vec3(p.x, foot + 5.5, p.z), turn, vec3(0.13, 0.13, 1.7)),
                    wood * 1.4,
                    50.0,
                ));
                lines.push((r[6] as usize, vec3(p.x, foot + 5.65, p.z)));
            }
            _ => {}
        }
    }
    let mut wires = Mesh::default();
    for pair in lines.windows(2) {
        if pair[1].0 - pair[0].0 != 2 {
            continue;
        }
        let (a, b) = (pair[0].1, pair[1].1);
        let right = (b - a).cross(Vec3::Y).normalize();
        for side in [-0.75, 0.75] {
            let line: Vec<Vec3> = (0..=10)
                .map(|i| {
                    let f = i as f32 / 10.0;
                    a.lerp(b, f) + right * side - Vec3::Y * (1.0 - (2.0 * f - 1.0).powi(2)) * 0.8
                })
                .collect();
            wires.join(&mesh::rod(&line, 0.03, 4), Affine3A::IDENTITY, Vec3::ONE);
        }
    }
    props.add(
        OUTSIDE,
        Layer::Bare,
        wires,
        whole(vec3(0.02, 0.02, 0.022), 0.0),
    );
    props.add(
        OUTSIDE,
        Layer::Solid,
        mesh::block(0.03),
        [pillars, roofs, poles, posts].concat(),
    );
    props.add(OUTSIDE, Layer::Bare, mesh::ball(8), lanterns);
    let houses = chapels
        .iter()
        .enumerate()
        .map(|(i, at)| thing(put(*at, i as f32 * 1.7, Vec3::splat(1.0)), Vec3::ONE, 50.0));
    props.add(OUTSIDE, Layer::Solid, chapel(), houses.collect());
    let panes = chapels.iter().enumerate().flat_map(|(i, at)| {
        let turn = Quat::from_rotation_y(-(i as f32) * 1.7);
        [-2.4, 0.0, 2.4].map(move |x| {
            let by = Affine3A::from_scale_rotation_translation(
                vec3(0.9, 2.3, 5.1),
                turn,
                *at + turn * vec3(x - 0.4, 2.5, 0.0),
            );
            thing(by, warm, 52.0).glow(5.0)
        })
    });
    props.add(OUTSIDE, Layer::Bare, mesh::block(0.0), panes.collect());
    chapels
}
const EDGE: f32 = world::EYES - 0.05;

impl Route {
    fn new(eye: Eye) -> Self {
        let things = table::<8>("things.bin");
        let posts = table::<10>("way.bin");
        let leap = things.iter().find(|r| r[0] == 5.0).expect("a leap");
        let leap = (
            vec2(leap[1], leap[3]),
            Vec2::from_angle(leap[4]),
            leap[5] * 0.5 - 1.0,
        );
        let marks = things
            .iter()
            .filter(|r| r[0] == 1.0)
            .map(|r| (vec2(r[1], r[3]), r[2] - 45.0, 0.8 + 0.8 * (r[5] - 1.0)));
        let way: &'static Way = Box::leak(Box::new(Way::new(posts, leap, marks.collect())));
        let begun = std::time::Instant::now();
        let land = world::land(way);
        eprintln!("land in {:?}", begun.elapsed());
        let (mut props, cabin) = ride::cabin();
        let chapels = furnish(&mut props, &land, way, &things);
        Self {
            frames: table("frames.bin"),
            feed: table("feed.bin"),
            land,
            props,
            cabin,
            chapels,
            eye,
            at: 0,
            clock: 0.0,
            travel: 0.0,
            bass: 0.0,
        }
    }

    fn now(&self) -> &[f32; 16] {
        &self.frames[self.at.min(self.frames.len() - 1)]
    }

    fn pose(&self) -> Affine3A {
        let f = self.now();
        let (yaw, pitch, bank) = (f[3], f[4], f[5] * 0.85);
        let ahead = vec3(
            yaw.cos() * pitch.cos(),
            pitch.sin(),
            yaw.sin() * pitch.cos(),
        );
        let right = vec3(-yaw.sin(), 0.0, yaw.cos());
        let up = right.cross(ahead);
        let (up, right) = (
            up * bank.cos() + right * bank.sin(),
            right * bank.cos() - up * bank.sin(),
        );
        Affine3A::from_mat3_translation(
            Mat3::from_cols(ahead, up, right),
            vec3(f[0], f[1] + f[9], f[2]),
        )
    }

    fn view(&self, aspect: f32) -> View {
        let f = self.now();
        let pose = self.pose();
        let turned = Quat::from_mat3a(&pose.matrix3);
        let shake = (f[6] / 22.0).min(1.2);
        let jolt = ((self.clock * 9.3).sin() * 0.0014 + (self.clock * 5.1).sin() * 0.0018) * shake;
        if self.eye == Eye::Ahead {
            let head =
                Quat::from_rotation_y(-std::f32::consts::FRAC_PI_2) * Quat::from_rotation_x(-0.09);
            return View {
                at: pose.transform_point3(vec3(0.0, 0.6 + jolt, 0.0)),
                turned: turned * head,
                lens: Lens::even(1.05, aspect),
            };
        }
        // The head holds itself a little against the lean, and lags behind a jolt.
        let head = Quat::from_rotation_y(-0.05)
            * Quat::from_rotation_x(-0.05 - 0.2 * f[5].min(0.0))
            * Quat::from_rotation_z(-0.25 * f[4] + jolt * 0.5);
        let half = (1.12_f32).max(1.95 / aspect);
        View {
            at: pose.transform_point3(vec3(
                0.0,
                0.04 + jolt - f[9] * 0.45 + 0.05 * (f[8] * 8.0).min(1.0),
                0.0,
            )),
            turned: turned * head,
            lens: Lens::even(2.0 * (half / 1.8).atan(), aspect),
        }
    }

    fn heard(&self) -> Heard {
        let f = self.feed[self.at.min(self.feed.len() - 1)];
        let mut bands = [0.0; BANDS];
        bands.copy_from_slice(&f[4..]);
        Heard {
            level: f[0],
            low: f[1],
            mid: f[2],
            high: f[3],
            beats: self.now()[14] as i32,
            bands,
            running: true,
        }
    }
}

/// Between the colours of `stops` (share of the song, value).
fn along(stops: &[(f32, Vec3)], x: f32) -> Vec3 {
    let i = stops
        .iter()
        .rposition(|s| s.0 <= x)
        .unwrap_or(0)
        .min(stops.len() - 2);
    stops[i]
        .1
        .lerp(stops[i + 1].1, rise(stops[i].0, stops[i + 1].0, x))
}

impl Scene for Route {
    fn shader(&self) -> Cow<'static, str> {
        include_str!("route/route.wgsl").into()
    }
    fn props(&self) -> &Props {
        &self.props
    }
    fn land(&self) -> Option<&Land> {
        Some(&self.land)
    }

    fn step(&mut self, seconds: f32, sound: &Sound) -> Setting {
        self.at += 1;
        let f = *self.now();
        let pose = self.pose();
        for (id, thing, by) in self.cabin.clone() {
            self.props.set(id, thing.placed(pose * by));
        }
        self.bass += (sound.low - self.bass) * (1.0 - (-seconds / 0.35).exp());
        self.clock += seconds;
        self.travel += seconds * (1.5 + 6.0 * self.bass);
        let (time, hush, gallery, flying) = (f[15], f[11], f[12], f[13]);

        // One day: mist at dawn, a clear morning, a grey hush, gold, the last light at the leap.
        let v = |r: f32, g: f32, b: f32| vec3(r, g, b);
        let day = [0.0, 60.0, 150.0, 230.0, 262.0, 318.0, 333.0, 370.0, 407.0];
        let mix = |c: [Vec3; 9]| along(&std::array::from_fn::<_, 9, _>(|i| (day[i], c[i])), time);
        let sun = mix([
            v(1.6, 0.8, 0.5),
            v(4.6, 3.3, 2.1),
            v(5.6, 4.8, 3.9),
            v(5.2, 4.2, 3.2),
            v(5.2, 3.4, 1.7),
            v(4.6, 2.4, 1.0),
            v(6.0, 2.3, 0.75),
            v(3.6, 1.0, 0.3),
            v(0.7, 0.15, 0.09),
        ]);
        let sun = sun * (1.0 - 0.62 * hush) * (0.93 + 0.12 * sound.swell);
        let sky = mix([
            v(0.2, 0.24, 0.36),
            v(0.26, 0.36, 0.58),
            v(0.3, 0.44, 0.72),
            v(0.3, 0.42, 0.68),
            v(0.3, 0.36, 0.56),
            v(0.28, 0.3, 0.46),
            v(0.32, 0.28, 0.42),
            v(0.2, 0.18, 0.32),
            v(0.07, 0.08, 0.17),
        ]);
        let top = mix([
            v(0.09, 0.13, 0.28),
            v(0.1, 0.22, 0.52),
            v(0.08, 0.22, 0.6),
            v(0.09, 0.22, 0.56),
            v(0.12, 0.22, 0.48),
            v(0.13, 0.18, 0.4),
            v(0.13, 0.14, 0.36),
            v(0.08, 0.08, 0.26),
            v(0.02, 0.03, 0.1),
        ]);
        let rim = mix([
            v(0.42, 0.36, 0.42),
            v(0.7, 0.62, 0.62),
            v(0.62, 0.7, 0.82),
            v(0.66, 0.68, 0.76),
            v(0.85, 0.66, 0.5),
            v(0.9, 0.55, 0.36),
            v(1.05, 0.5, 0.26),
            v(0.72, 0.28, 0.2),
            v(0.16, 0.1, 0.17),
        ]);
        let grey = v(0.4, 0.45, 0.54);
        let (rim, top) = (
            rim.lerp(grey, 0.6 * hush),
            top.lerp(grey * 0.7, 0.55 * hush),
        );
        let high = along(
            &[
                (0.0, v(0.09, 0.0, 0.0)),
                (60.0, v(0.3, 0.0, 0.0)),
                (170.0, v(0.62, 0.0, 0.0)),
                (262.0, v(0.4, 0.0, 0.0)),
                (331.0, v(0.2, 0.0, 0.0)),
                (407.0, v(0.035, 0.0, 0.0)),
            ],
            time,
        )
        .x;
        let round = 0.9 + time * 0.0062;
        let way = vec3(round.cos(), high, round.sin()).normalize();
        let mist = along(
            &[
                (0.0, v(0.0021, 0.0, 0.0)),
                (70.0, v(0.0008, 0.0, 0.0)),
                (200.0, v(0.0005, 0.0, 0.0)),
                (331.0, v(0.0007, 0.0, 0.0)),
                (407.0, v(0.0012, 0.0, 0.0)),
            ],
            time,
        )
        .x;

        let snow = (rise(178.0, 215.0, f[1]) * (0.35 + 0.65 * hush)).min(1.0)
            * (1.0 - 0.6 * rise(333.0, 350.0, time));
        let mut own = [Vec4::ZERO; OWN];
        own[0] = vec4(self.clock, self.travel, self.bass, sound.high);
        own[1] = vec4(sound.beat, sound.swell, sound.mid, f[14]);
        own[2] = vec4(0.0, snow, hush, f[8]);
        own[3] = vec4(f[7], gallery, flying, time / 407.0);
        own[4] = top.extend(0.0);
        own[5] = rim.extend(0.0);
        own[6] = (rim * 0.75 + sky * 0.35).extend(0.56 - 0.3 * hush);
        own[7] = vec3(f[0], f[1], f[2]).extend(0.0);
        let back = pose.inverse();
        let m = back.matrix3.transpose();
        for (i, (row, t)) in [m.x_axis, m.y_axis, m.z_axis]
            .into_iter()
            .zip(back.translation.to_array())
            .enumerate()
        {
            own[8 + i] = Vec3::from(row).extend(t);
        }

        let mut lamps = Vec::new();
        if self.eye == Eye::Window {
            let dusk = 1.0 - rise(0.05, 0.3, high);
            let glow = sky * 0.22 * (1.0 - 0.75 * gallery);
            lamps = ride::cabin_lamps(sound, glow, 0.03 + 0.5 * gallery + 0.5 * dusk);
            for lamp in &mut lamps {
                lamp.at = pose.transform_point3(lamp.at);
                lamp.way = pose.transform_vector3(lamp.way);
            }
        }
        for at in &self.chapels {
            lamps.push(
                Lamp::bulb(
                    *at + Vec3::Y * 4.0,
                    42.0,
                    kelvin(2300.0) * (30.0 + 60.0 * (1.0 - high)),
                )
                .halo(0.03),
            );
        }
        let thick = (f[1] / 90.0).exp();
        Setting {
            sun: Sun {
                way,
                colour: sun,
                beams: 0.045,
                about: pose.transform_point3(if self.eye == Eye::Window {
                    vec3(0.0, -4.0, -26.0)
                } else {
                    vec3(34.0, -2.0, 0.0)
                }),
                radius: 48.0,
            },
            sky,
            ground: (sky * 0.25 + sun * 0.035) * 0.9,
            fog: Fog {
                colour: rim * 0.9,
                density: mist * thick * 0.5,
                height: 90.0,
            },
            lamps,
            own,
            hidden: if self.eye == Eye::Window { 0 } else { 1 },
            dry: 0,
            sparks: 2600,
            close: Vec::new(),
            exposure: 1.0,
            bloom: 0.12,
        }
    }
}

fn save(path: &str, size: [u32; 2], pixels: &[u8]) {
    let file = std::fs::File::create(path).expect("a file");
    let mut png = png::Encoder::new(file, size[0], size[1]);
    png.set_color(png::ColorType::Rgba);
    png.set_depth(png::BitDepth::Eight);
    png.write_header()
        .expect("a header")
        .write_image_data(pixels)
        .expect("a picture");
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let number = |i: usize| args[i].parse::<f32>().expect("a number");
    let eye = if args[1] == "ahead" {
        Eye::Ahead
    } else {
        Eye::Window
    };
    let gpu = Gpu::own().expect("a Vulkan driver");
    let mut route = Route::new(eye);
    let mut stage = Stage::new(&gpu, &route, Quality::HIGH).unwrap_or_else(|why| panic!("{why}"));
    let mut ear = Ear::default();
    let mut go = |route: &mut Route,
                  to: f32,
                  draw: Option<[u32; 2]>,
                  every: usize,
                  out: &mut dyn FnMut(Vec<u8>)| {
        let last = (to * FPS) as usize;
        while route.at < last {
            ear.hear(&route.heard(), 1.0 / FPS);
            let setting = route.step(1.0 / FPS, &ear.sound);
            let wanted = if every == 0 {
                route.at == last
            } else {
                route.at % every == 0
            };
            let Some(size) = draw.filter(|_| wanted) else {
                continue;
            };
            let view = route.view(size[0] as f32 / size[1] as f32);
            let now = Now {
                props: route.props(),
                setting: &setting,
                sound: &ear.sound,
                time: route.clock,
            };
            out(still(&gpu, &mut stage, &[view], size, &now)
                .expect("a picture")
                .swap_remove(0));
        }
    };
    if args[0] == "still" {
        let size = [number(2) as u32, number(3) as u32];
        for second in &args[5..] {
            go(
                &mut route,
                second.parse().expect("a second"),
                Some(size),
                0,
                &mut |p| save(&format!("{}-{second}.png", args[4]), size, &p),
            );
        }
        return;
    }
    let (from, long, size) = (number(2), number(3), [number(4) as u32, number(5) as u32]);
    go(&mut route, from, None, 0, &mut |_| {});
    let mut pipe = std::io::stdout().lock();
    go(
        &mut route,
        from + long,
        Some(size),
        (FPS / number(6)) as usize,
        &mut |p| pipe.write_all(&p).expect("a pipe"),
    );
}
