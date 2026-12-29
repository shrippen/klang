//! The land built around the way of one song.

use std::sync::OnceLock;

use klang_buehne::glam::{Vec2, vec2};
use klang_buehne::land::{Form, Land, Plant, Spot};
use klang_buehne::mesh::hash;

pub const HALF: f32 = 2400.0;
/// The eyes are this high over the ground at the track.
pub const EYES: f32 = 2.95;
const BLOCK: usize = 16;
const GRID: f32 = 6.0;

/// x y z heading, left depth, wall away, wall height, right rise, woods, time
pub type Post = [f32; 10];

pub struct Way {
    pub posts: Vec<Post>,
    blocks: Vec<(Vec2, f32)>,
    /// Middle, direction, half length of the leap.
    pub leap: (Vec2, Vec2, f32),
    /// Middle, foot height, how large.
    pub marks: Vec<(Vec2, f32, f32)>,
}

struct Near {
    y: f32,
    par: [f32; 5],
    side: f32,
    far: f32,
}

fn noise(at: Vec2) -> f32 {
    let cell = at.floor();
    let f = at - cell;
    let f = f * f * (Vec2::splat(3.0) - 2.0 * f);
    let h = |dx: f32, dz: f32| hash((cell.x + dx) * 57.31 + (cell.y + dz) * 113.97);
    let near = h(0.0, 0.0) + (h(1.0, 0.0) - h(0.0, 0.0)) * f.x;
    let far = h(0.0, 1.0) + (h(1.0, 1.0) - h(0.0, 1.0)) * f.x;
    near + (far - near) * f.y
}
fn rolling(at: Vec2, octaves: i32) -> f32 {
    let (mut sum, mut share, mut p) = (0.0, 0.5, at);
    for _ in 0..octaves {
        sum += noise(p) * share;
        p = vec2(p.x * 1.6 - p.y * 1.2, p.x * 1.2 + p.y * 1.6) + 17.3;
        share *= 0.5;
    }
    sum
}
fn ridged(at: Vec2, octaves: i32) -> f32 {
    let (mut sum, mut share, mut p, mut carry) = (0.0, 0.5, at, 1.0);
    for _ in 0..octaves {
        let crest = 1.0 - (noise(p) * 2.0 - 1.0).abs();
        let crest = crest * crest * carry;
        sum += crest * share;
        carry = (crest * 1.6).min(1.0);
        p = vec2(p.x * 1.7 - p.y * 1.1, p.x * 1.1 + p.y * 1.7) + 9.1;
        share *= 0.5;
    }
    sum
}
pub fn rise(from: f32, to: f32, x: f32) -> f32 {
    let t = ((x - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

impl Way {
    pub fn new(posts: Vec<Post>, leap: (Vec2, Vec2, f32), marks: Vec<(Vec2, f32, f32)>) -> Self {
        let blocks = posts
            .chunks(BLOCK)
            .map(|c| {
                let mid = c.iter().map(|p| vec2(p[0], p[2])).sum::<Vec2>() / c.len() as f32;
                let r = c.iter().map(|p| vec2(p[0], p[2]).distance(mid));
                (mid, r.fold(0.0, f32::max))
            })
            .collect();
        Self {
            posts,
            blocks,
            leap,
            marks,
        }
    }

    /// What the posts around say of a place, the nearer the louder.
    fn near(&self, at: Vec2) -> Near {
        let far = self.blocks.iter().map(|(m, r)| m.distance(at) + r);
        let far = far.fold(f32::MAX, f32::min);
        let (mut sum, mut y, mut side, mut par, mut least) = (0.0, 0.0, 0.0, [0.0; 5], f32::MAX);
        for (i, (mid, r)) in self.blocks.iter().enumerate() {
            if mid.distance(at) - r > far * 2.6 {
                continue;
            }
            for p in &self.posts[i * BLOCK..((i + 1) * BLOCK).min(self.posts.len())] {
                let to = at - vec2(p[0], p[2]);
                let d2 = to.length_squared();
                least = least.min(d2);
                let w = (1.0 / (d2 + 1.5)).powi(4);
                let left = to.x * p[3].sin() - to.y * p[3].cos();
                sum += w;
                y += w * p[1];
                side += w * left / d2.sqrt().max(0.01);
                for (a, b) in par.iter_mut().zip(&p[4..9]) {
                    *a += w * b;
                }
            }
        }
        Near {
            y: y / sum,
            par: par.map(|v| v / sum),
            side: side / sum,
            far: least.sqrt(),
        }
    }

    pub fn height(&self, at: Vec2) -> f32 {
        let n = self.near(at);
        let [deep, away, wall, right, _] = n.par;
        let d = n.far + (rolling(at / 23.0, 3) - 0.45) * 9.0 * rise(7.0, 30.0, n.far);
        let foot = (away * 0.55).min(24.0 + deep * 1.05).max(5.5);
        // A ridge keeps a shoulder before the window: one sees it end.
        let bank = 3.4 + 15.0 * rise(-10.0, -100.0, right);
        let fall = 1.0 - (1.0 - ((d - bank) / (foot - 3.4)).clamp(0.0, 1.0)).powi(2);
        let left = -deep * fall
            + (wall + deep) * rise(away, away + 8.0 + wall.max(0.0) * 0.55 + away * 0.25, d);
        let up = right * rise(3.2, 9.0 + right.abs() * 0.75, d);
        let share = rise(-0.45, 0.45, n.side);
        let from = 150.0 + (away + 40.0 - 150.0).max(0.0) * share;
        let peaks = rise(from, from + 900.0, n.far) * (70.0 + 640.0 * ridged(at / 560.0 + 3.0, 7));
        // Crags in every wall, none on the bed.
        let steep = (wall.max(right).max(deep) / 60.0).clamp(0.3, 1.6);
        let lumps = (ridged(at / 34.0, 5) - 0.42)
            * 15.0
            * steep
            * rise(
                if away > 700.0 { 26.0 } else { 7.0 },
                if away > 700.0 { 90.0 } else { 34.0 },
                n.far,
            )
            + (rolling(at / 8.0, 3) - 0.45) * 1.6 * rise(3.4, 9.0, n.far);
        let mut h = n.y - EYES + up + (left - up) * share + peaks + lumps;

        // The leap: the land breaks off and goes on.
        let (mid, way, half) = self.leap;
        let to = at - mid;
        let (along, beside) = (to.dot(way).abs(), to.perp_dot(way).abs());
        let edge =
            half - 1.0 - 9.0 * (rolling(at / 9.0, 4) - 0.3).max(0.0) * rise(2.5, 12.0, beside);
        let gone = rise(edge, edge - 5.0, along) * (1.0 - rise(80.0, 230.0, beside));
        h -= gone * (125.0 + 22.0 * ridged(at / 26.0, 4));

        // The rock in the middle of each great turn.
        for &(mid, foot, large) in &self.marks {
            let r = mid.distance(at) / large;
            if r < 90.0 {
                let r = r * (0.82 + 0.5 * rolling(at / 17.0, 4));
                let top = foot + 46.0 * large;
                let cone = top - 150.0 * (((r - 6.0).max(0.0)) / 46.0).powf(0.8);
                let around = (at - mid).to_angle();
                let flutes = ridged(vec2(around * 4.5, r * 0.012 + large), 4) - 0.45;
                h = h.max(
                    cone + ((ridged(at / 13.0, 4) - 0.4) * 10.0 + flutes * 26.0)
                        * rise(8.0, 24.0, r),
                );
            }
        }
        h
    }
}

/// Far, side, woods and height of the way, every `GRID` metres: for what grows.
struct Map {
    side: usize,
    all: Vec<[f32; 3]>,
}
static MAP: OnceLock<Map> = OnceLock::new();
fn known(s: Spot) -> [f32; 3] {
    let map = MAP.get().expect("a map");
    let p = ((vec2(s.at.x, s.at.z) + HALF) / GRID)
        .clamp(Vec2::ZERO, Vec2::splat(map.side as f32 - 1.01));
    let c = p.floor();
    let f = p - c;
    let i = c.y as usize * map.side + c.x as usize;
    let at = |k: usize, n: usize| map.all[k][n];
    [0, 1, 2].map(|n| {
        let a = at(i, n) + (at(i + 1, n) - at(i, n)) * f.x;
        let b = at(i + map.side, n) + (at(i + map.side + 1, n) - at(i + map.side, n)) * f.x;
        a + (b - a) * f.y
    })
}

fn thick(s: Spot, size: f32, from: f32, seed: f32) -> f32 {
    rise(
        from - 0.08,
        from + 0.08,
        noise(vec2(s.at.x, s.at.z) / size + seed),
    )
}
fn grass(s: Spot) -> f32 {
    let [far, ..] = known(s);
    rise(2.6, 4.2, far) * (1.0 - rise(0.25, 0.4, s.slope)) * (1.0 - rise(165.0, 205.0, s.at.y))
}
fn flower(s: Spot) -> f32 {
    grass(s) * thick(s, 7.0, 0.58, 4.0) * 0.8
}
fn heath(s: Spot) -> f32 {
    grass(s) * thick(s, 5.0, 0.6, 9.0) * rise(70.0, 120.0, s.at.y) * 0.8
}
fn fir(s: Spot) -> f32 {
    let [far, side, woods] = known(s);
    // Towards the window the near bank stays open, but for a few.
    let clear = if side > 0.0 {
        rise(16.0, 60.0, far)
    } else {
        rise(7.0, 12.0, far)
    };
    let wood = thick(s, 70.0, 0.46, 11.0) + 0.05;
    wood * clear * woods * (1.0 - rise(0.45, 0.62, s.slope)) * (1.0 - rise(150.0, 205.0, s.at.y))
}
fn shrub(s: Spot) -> f32 {
    let [far, ..] = known(s);
    thick(s, 11.0, 0.66, 2.0)
        * rise(4.5, 7.0, far)
        * (1.0 - rise(0.3, 0.5, s.slope))
        * (1.0 - rise(180.0, 210.0, s.at.y))
}

fn plant(
    form: Form,
    sizes: [f32; 3],
    colour: [f32; 3],
    stem: [f32; 3],
    grows: fn(Spot) -> f32,
) -> Plant {
    let [apart, tall, reach] = sizes;
    Plant {
        form,
        apart,
        tall,
        reach,
        colour: colour.into(),
        stem: stem.into(),
        grows,
    }
}

pub fn land(way: &'static Way) -> Land {
    let side = (2.0 * HALF / GRID) as usize + 2;
    let mut all = vec![[0.0; 3]; side * side];
    std::thread::scope(|scope| {
        for (rows, part) in all.chunks_mut(side * 26).enumerate() {
            scope.spawn(move || {
                for (i, to) in part.iter_mut().enumerate() {
                    let (x, z) = (i % side, i / side + rows * 26);
                    let n = way.near(vec2(x as f32, z as f32) * GRID - HALF);
                    *to = [n.far, n.side, n.par[4]];
                }
            });
        }
    });
    let _ = MAP.set(Map { side, all });
    let (bark, stalk) = ([0.07, 0.045, 0.03], [0.05, 0.13, 0.025]);
    let plants = vec![
        plant(
            Form::Grass,
            [0.27, 0.36, 70.0],
            [0.19, 0.27, 0.05],
            stalk,
            grass,
        ),
        plant(
            Form::Flower,
            [0.42, 0.34, 60.0],
            [0.8, 0.72, 0.85],
            stalk,
            flower,
        ),
        plant(
            Form::Conifer,
            [5.2, 12.0, 1200.0],
            [0.045, 0.12, 0.07],
            bark,
            fir,
        ),
        plant(
            Form::Bush,
            [2.4, 0.8, 110.0],
            [0.12, 0.17, 0.05],
            bark,
            shrub,
        ),
        plant(
            Form::Flower,
            [0.4, 0.3, 60.0],
            [0.5, 0.09, 0.22],
            [0.1, 0.07, 0.03],
            heath,
        ),
    ];
    Land::new(HALF, 1.2, |at| way.height(at), plants)
}
