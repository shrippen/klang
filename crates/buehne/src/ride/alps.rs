//! An alpine pass in the last evening light (draft, #166): the track high above a snowed
//! valley, a village, a viaduct, firs, and a range of peaks still in the sun.
//!
//! ```text
//!   seen along the track
//!     eye o                                          /\ peaks, sun on them (FAR_*)
//!     ---\_  slope, firs (NEAR)             /\   /\/  \
//!           \__      viaduct      village  /  \_/      \
//!              \______|__|__|_______###___/             \
//!                     valley floor (FLOOR) . clouds beyond
//! ```
//!
//! Two lands: the near one repeats every `PERIOD`, the range every `WAY` metres. They meet
//! flat on the valley floor at `SEAM`.

use std::f32::consts::TAU;
use std::sync::LazyLock;

use glam::{Affine3A, Vec2, Vec3, vec2, vec3};

use super::WAY;
use super::build::{Look, Looks, along, at, turned};
use super::world::{Here, Kind, Mood, PERIOD, World};
use crate::light::{Fog, Lamp, kelvin, smoothstep};
use crate::mesh::{self, Mesh, hash};
use crate::props::{Layer, Props, Thing};
use crate::shape;

pub struct Alps;

const KIND: Kind = Kind::Alps;
/// The ground by the track, and the valley's floor.
const LEDGE: f32 = -2.05;
const FLOOR: f32 = -70.0;
/// Where the near land ends and the range begins.
const SEAM: f32 = -190.0;
const END: f32 = -760.0;
/// The range repeats every so many metres: `WAY`.
const RANGE: f32 = WAY as f32;
/// `SUN` of `alps.wgsl`: the low sun behind the passenger's right shoulder.
const SUN: Vec3 = vec3(0.86, 0.2, 0.42);

/// What `home.z` says to `alps_bend`.
const PROP: f32 = 0.0;
const GROUND: f32 = 1.0;
const FAR_GROUND: f32 = 2.0;
const TRAIN: f32 = 3.0;

/// The range's ridges: from a summit (place along, depth, height above the floor) down to
/// where the ridge ends, and how wide its flanks reach. Two great massifs, lesser ones of
/// unlike height between, running into depth so they overlap.
const RIDGES: [[f32; 7]; 24] = [
    // Wooded spurs that stand out of the clouds, before the great ones.
    [130.0, -300.0, 98.0, 250.0, -275.0, 50.0, 80.0],
    [520.0, -270.0, 80.0, 430.0, -300.0, 55.0, 70.0],
    [800.0, -290.0, 104.0, 920.0, -265.0, 52.0, 85.0],
    [1270.0, -285.0, 90.0, 1400.0, -300.0, 60.0, 80.0],
    [1760.0, -275.0, 100.0, 1900.0, -295.0, 50.0, 85.0],
    // The first massif and its arms.
    [330.0, -560.0, 250.0, 170.0, -430.0, 135.0, 200.0],
    [330.0, -560.0, 250.0, 500.0, -410.0, 120.0, 185.0],
    [330.0, -560.0, 236.0, 450.0, -690.0, 195.0, 170.0],
    [20.0, -450.0, 128.0, 150.0, -330.0, 55.0, 120.0],
    [590.0, -340.0, 92.0, 720.0, -440.0, 150.0, 115.0],
    [720.0, -440.0, 150.0, 660.0, -590.0, 120.0, 130.0],
    [850.0, -610.0, 215.0, 980.0, -430.0, 85.0, 170.0],
    [1010.0, -380.0, 80.0, 1150.0, -350.0, 120.0, 110.0],
    [1150.0, -350.0, 120.0, 1200.0, -600.0, 160.0, 135.0],
    // The second.
    [1370.0, -540.0, 240.0, 1230.0, -400.0, 125.0, 195.0],
    [1370.0, -540.0, 240.0, 1520.0, -420.0, 115.0, 180.0],
    [1370.0, -540.0, 224.0, 1330.0, -700.0, 170.0, 160.0],
    [1610.0, -640.0, 188.0, 1700.0, -390.0, 80.0, 150.0],
    [1850.0, -500.0, 205.0, 1970.0, -340.0, 75.0, 150.0],
    [1850.0, -500.0, 205.0, 1760.0, -380.0, 100.0, 120.0],
    [2040.0, -600.0, 165.0, 2210.0, -500.0, 115.0, 160.0],
    // Far behind.
    [620.0, -700.0, 190.0, 880.0, -710.0, 140.0, 170.0],
    [1760.0, -710.0, 196.0, 1560.0, -700.0, 135.0, 170.0],
    [80.0, -690.0, 170.0, 220.0, -700.0, 125.0, 160.0],
];

/// The height the ridges give a place, the higher one winning softly.
fn mass(x: f32, z: f32) -> f32 {
    RIDGES
        .iter()
        .map(|&[x0, z0, h0, x1, z1, h1, wide]| {
            let dx = (x - x0 + RANGE / 2.0).rem_euclid(RANGE) - RANGE / 2.0;
            let (off, way) = (vec2(dx, z - z0), vec2(x1 - x0, z1 - z0));
            let along = (off.dot(way) / way.length_squared()).clamp(0.0, 1.0);
            // Saddles sag between the two ends.
            let sag = 1.0 - 0.22 * (along * std::f32::consts::PI).sin();
            let high = (h0 + (h1 - h0) * along) * sag;
            let flank = (off - way * along).length() / (wide * (1.0 - 0.3 * along));
            (high * (1.0 - flank).max(0.0).powf(1.3)).powi(6)
        })
        .sum::<f32>()
        .powf(1.0 / 6.0)
}

/// Noise that repeats every `period` along x, a cell `long` metres.
fn rounded(period: f32, x: f32, z: f32, long: f32) -> f32 {
    let turn = x * TAU / period;
    let radius = period / TAU / long;
    mesh::noise(vec3(
        turn.cos() * radius + 7.0,
        turn.sin() * radius + 3.0,
        z / long,
    ))
}

/// Sharp crests, finer and finer: each rides on the last one's ridges. About 0..1.
fn crests(x: f32, z: f32) -> f32 {
    let (mut long, mut much, mut weight, mut sum) = (150.0, 0.5, 1.0_f32, 0.0);
    for _ in 0..6 {
        let ridge = 1.0 - (rounded(RANGE, x, z, long) * 2.0 - 1.0).abs();
        let ridge = ridge * ridge;
        sum += ridge * much * weight;
        weight = (ridge * 1.6).clamp(0.15, 1.0);
        long *= 0.47;
        much *= 0.52;
    }
    sum
}

/// The ribs run down towards the viewer, a little aslant.
fn py_skew(z: f32) -> f32 {
    z * 0.18
}

/// The range's height at `(x, z)`, z below `SEAM`.
fn far_height(x: f32, z: f32) -> f32 {
    let warp = vec2(
        rounded(RANGE, x, z, 90.0) - 0.5,
        rounded(RANGE, x + 33.0, z, 75.0) - 0.5,
    ) * 55.0
        + vec2(
            rounded(RANGE, x + 71.0, z, 34.0) - 0.5,
            rounded(RANGE, x + 12.0, z, 31.0) - 0.5,
        ) * 17.0;
    let (px, pz) = (x + warp.x, z + warp.y);
    let mass = mass(px, pz);
    let ridges = crests(px, pz);
    let spurs = (rounded(RANGE, px, pz, 42.0) - 0.5) * 16.0;
    let rise = smoothstep(-SEAM, -SEAM + 150.0, -z);
    // Ribs and gullies that run down the flanks.
    let ribs = 1.0 - (rounded(RANGE, px + py_skew(pz), pz * 0.3, 21.0) * 2.0 - 1.0).abs();
    let body = mass * (0.46 + 0.7 * ridges + 0.09 * ribs) + (ridges * 36.0 + spurs) * (mass / 60.0).min(1.0);
    FLOOR + body * rise
}

/// The slope from the track down to the floor.
fn near_height(x: f32, z: f32) -> f32 {
    // A steep shoulder right below the track, flattening into the floor.
    let off = ((-z - 3.6) / 150.0).clamp(0.0, 1.0);
    let drop = 1.0 - (1.0 - off).powf(2.6);
    let rough = |long: f32| rounded(PERIOD, x, z, long) - 0.5;
    let knolls = rough(34.0) * 16.0 + (1.0 - (rough(19.0) * 4.0).abs()).max(0.0) * 6.0;
    let lumps = rough(8.0) * 4.0 + rough(3.0) * 1.3;
    let free = smoothstep(12.0, 34.0, -z) * (1.0 - smoothstep(140.0, -SEAM - 2.0, -z));
    let ground = LEDGE + (FLOOR - LEDGE) * drop + (knolls + lumps) * free;
    // Beside the track the snow lies in drifts.
    let drift = smoothstep(2.4, 3.4, -z) * (1.0 - smoothstep(3.8, 6.0, -z));
    ground + drift * (rough(5.0) * 0.7 + rough(1.7) * 0.25)
}

/// The range's map: heights, then what the sun and the sky reach.
struct Range {
    wide: u32,
    depths: Vec<f32>,
    heights: Vec<f32>,
}

const COLUMNS: u32 = 840;
const ROWS: u32 = 190;

impl Range {
    fn new() -> Self {
        let depths: Vec<f32> = (0..=ROWS)
            .map(|r| SEAM + (END - SEAM) * (r as f32 / ROWS as f32).powf(1.15))
            .collect();
        let heights = crate::land::rows(ROWS + 1, |r| {
            (0..COLUMNS)
                .map(|c| far_height(c as f32 * RANGE / COLUMNS as f32, depths[r as usize]))
                .collect()
        });
        Self {
            wide: COLUMNS,
            depths,
            heights,
        }
    }

    fn at(&self, column: i64, row: u32) -> f32 {
        let c = column.rem_euclid(i64::from(self.wide)) as u32;
        self.heights[(row.min(ROWS) * self.wide + c) as usize]
    }

    /// The height at a place between the samples.
    fn height(&self, x: f32, z: f32) -> f32 {
        let fx = x / RANGE * self.wide as f32;
        let share = ((z - SEAM) / (END - SEAM))
            .clamp(0.0, 1.0)
            .powf(1.0 / 1.15);
        let fz = share * ROWS as f32;
        let (c, r) = (fx.floor(), fz.floor().min(ROWS as f32 - 1.0));
        let (a, b) = (fx - c, fz - r);
        let (c, r) = (c as i64, r as u32);
        let near = self.at(c, r) * (1.0 - a) + self.at(c + 1, r) * a;
        let far = self.at(c, r + 1) * (1.0 - a) + self.at(c + 1, r + 1) * a;
        near * (1.0 - b) + far * b
    }

    /// How much of the sun reaches `(x, y, z)`, soft at the shadow's edge.
    fn sunlit(&self, from: Vec3) -> f32 {
        let way = SUN.normalize();
        let (mut open, mut far) = (1.0_f32, 4.0);
        while far < 520.0 {
            let p = from + way * far;
            if p.z > SEAM {
                break;
            }
            open = open.min(((p.y - self.height(p.x, p.z)) / (far * 0.03 + 1.0) + 0.5).max(0.0));
            if open <= 0.0 {
                break;
            }
            far += 3.0 + far * 0.05;
        }
        open.min(1.0)
    }

    /// How steep it is over some metres (the normal's y), and how much of a gully it is:
    /// above 0 in a hollow across the fall line, below on a crest.
    fn form(&self, column: i64, row: u32) -> Vec2 {
        let step = RANGE / self.wide as f32;
        let (before, after) = (row.saturating_sub(3), (row + 3).min(ROWS));
        let dx = (self.at(column + 3, row) - self.at(column - 3, row)) / (6.0 * step);
        let deep = (self.depths[after as usize] - self.depths[before as usize]).abs();
        let dz = (self.at(column, after) - self.at(column, before)) / deep;
        let here = self.at(column, row);
        let across = |n: i64| (self.at(column - n, row) + self.at(column + n, row)) / 2.0 - here;
        let hollow = across(1) / 1.4 + across(3) / 5.0;
        vec2(1.0 / (1.0 + dx * dx + dz * dz).sqrt(), hollow.clamp(-1.0, 1.0))
    }

    /// How open a place lies to the sky: less between walls.
    fn open(&self, column: i64, row: u32) -> f32 {
        let here = self.at(column, row);
        let ring = |n: i64| {
            let m = n.unsigned_abs() as u32;
            (self.at(column - n, row) + self.at(column + n, row)) / 2.0 - here
                + (self.at(column, row.saturating_sub(m)) + self.at(column, row + m)) / 2.0
                - here
        };
        let hollow = ring(3) / 20.0 + ring(9) / 60.0;
        (1.0 - hollow.max(0.0) * 0.55).clamp(0.25, 1.0)
    }
}

/// A piece of the range, `from` to `to` columns. `uv`: the sun's and the sky's share.
fn range_piece(map: &Range, lit: &[f32], from: u32, to: u32) -> Mesh {
    let step = RANGE / COLUMNS as f32;
    let mut piece = Mesh::default();
    for row in 0..=ROWS {
        let z = map.depths[row as usize];
        for column in from..=to {
            let c = i64::from(column);
            let x = column as f32 * step;
            let across = map.at(c + 1, row) - map.at(c - 1, row);
            let back = map.at(c, (row + 1).min(ROWS)) - map.at(c, row.saturating_sub(1));
            let deep =
                map.depths[(row + 1).min(ROWS) as usize] - map.depths[row.saturating_sub(1) as usize];
            let normal = vec3(-across / (2.0 * step), 1.0, -back / deep).normalize();
            let shade = lit[(row * COLUMNS + column % COLUMNS) as usize];
            let at = vec3(x, map.at(c, row), z);
            let n = piece.corner(at, normal, vec2(shade, map.open(c, row)));
            let form = map.form(c, row);
            piece.corners[n as usize].paint = vec3(form.x, form.y * 0.5 + 0.5, 1.0);
        }
    }
    let wide = to - from + 1;
    mesh::grid(&mut piece, 0, wide, ROWS + 1);
    let middle = vec3((from + to) as f32 * step / 2.0, 0.0, 0.0);
    for corner in &mut piece.corners {
        corner.hub = middle;
    }
    upward(&mut piece);
    piece
}

/// `grid` winds for one side; land is seen from above.
fn upward(piece: &mut Mesh) {
    let [a, b, c] = [0, 1, 2].map(|i| piece.corners[piece.order[i] as usize].at);
    if (b - a).cross(c - a).y < 0.0 {
        piece.order.chunks_mut(3).for_each(|t| t.swap(1, 2));
    }
}

fn thing(by: Affine3A, tint: Vec3, more: [f32; 2]) -> Thing {
    along(KIND, by, tint, more)
}

fn range(props: &mut Props) {
    let map = Range::new();
    let lit = crate::land::rows(ROWS + 1, |row| {
        (0..COLUMNS)
            .map(|c| {
                let x = c as f32 * RANGE / COLUMNS as f32;
                let y = map.height(x, map.depths[row as usize]) + 0.6;
                map.sunlit(vec3(x, y, map.depths[row as usize]))
            })
            .collect()
    });
    const PIECES: u32 = 14;
    for i in 0..PIECES {
        let wide = COLUMNS / PIECES;
        let by = thing(at(Vec3::ZERO, Vec3::ONE), Vec3::ONE, [FAR_GROUND, 0.0]).look(Look::Peak);
        let piece = range_piece(&map, &lit, i * wide, (i + 1) * wide);
        props.add(KIND.part(), Layer::Solid, piece, vec![by]);
    }
}

/// Where the summits really are after all the noise: for the snow that blows off them.
pub static TIPS: LazyLock<Vec<Vec3>> = LazyLock::new(|| {
    let high = RIDGES.iter().filter(|ridge| ridge[2] >= BLOWN);
    high.map(|&[place, deep, ..]| {
        let around = (-12..=12)
            .flat_map(|i| (-8..=8).map(move |j| (i as f32 * 6.0, j as f32 * 6.0)))
            .map(|(dx, dz)| {
                let (x, z) = (place + dx, deep + dz);
                vec3(x, far_height(x, z), z)
            });
        around.fold(
            Vec3::Y * FLOOR,
            |top, p| if p.y > top.y { p } else { top },
        )
    })
    .collect()
});

/// Summits this high blow snow.
const BLOWN: f32 = 180.0;

/// Lines of WGSL the shader of this world needs from here.
pub fn measures() -> String {
    let tips: Vec<String> = TIPS
        .iter()
        .map(|t| format!("vec3f({:?}, {:?}, {:?})", t.x, t.y, t.z))
        .collect();
    format!(
        "const ALPS_PEAKS = {0}u;\nconst ALPS_TIPS = array<vec3f, {0}>({1});\n",
        tips.len(),
        tips.join(", ")
    )
}

fn near_piece(from: f32, wide: u32) -> Mesh {
    const DEEP: u32 = 130;
    let depth = |row: u32| -1.0 + (SEAM + 1.0) * (row as f32 / DEEP as f32).powf(1.3);
    let step = 1.2;
    let mut piece = Mesh::default();
    for row in 0..=DEEP {
        let z = depth(row);
        for i in 0..=wide {
            let x = from + i as f32 * step;
            let across = near_height(x + 0.8, z) - near_height(x - 0.8, z);
            let back = near_height(x, z + 0.8) - near_height(x, z - 0.8);
            let normal = vec3(-across / 1.6, 1.0, -back / 1.6).normalize();
            piece.corner(vec3(x, near_height(x, z), z), normal, vec2(x, z));
        }
    }
    mesh::grid(&mut piece, 0, wide + 1, DEEP + 1);
    for corner in &mut piece.corners {
        corner.hub = vec3(from + wide as f32 * step / 2.0, 0.0, 0.0);
    }
    upward(&mut piece);
    piece
}

fn slope(props: &mut Props) {
    const WIDE: u32 = 25;
    for i in 0..(PERIOD / 30.0) as u32 {
        let by = thing(at(Vec3::ZERO, Vec3::ONE), Vec3::ONE, [GROUND, 0.0]).look(Look::Snow);
        let piece = near_piece(i as f32 * 30.0, WIDE);
        props.add(KIND.part(), Layer::Solid, piece, vec![by]);
    }
}

/// A fir: `tiers` skirts of `spikes` jagged boughs round a trunk, one metre high.
fn fir(tiers: u32, spikes: u32) -> Mesh {
    let mut tree = Mesh::default();
    let trunk = mesh::tube(0.2, 6);
    tree.join(
        &trunk,
        at(vec3(0.0, 0.2, 0.0), vec3(0.07, 0.45, 0.07)),
        Vec3::splat(0.6),
    );
    for tier in 0..tiers {
        let up = tier as f32 / tiers as f32;
        let wide = (0.23 * (1.0 - up).powf(0.8) + 0.02) * (0.85 + 0.3 * hash(tier as f32 * 7.7));
        let (foot, head) = (0.14 + 0.8 * up, 0.14 + 0.8 * up + 1.55 / tiers as f32);
        let points = 2 * spikes;
        let apex = tree.corner(vec3(0.0, head, 0.0), Vec3::Y, vec2(0.0, 0.0));
        let under = tree.corner(vec3(0.0, foot + 0.04, 0.0), Vec3::NEG_Y, vec2(0.0, -1.0));
        let first = tree.corners.len() as u32;
        for p in 0..points {
            let n = (tier * 31 + p) as f32;
            let angle = (p as f32 + up * 3.0) / points as f32 * TAU;
            let out = wide
                * if p % 2 == 0 {
                    0.85 + 0.3 * hash(n)
                } else {
                    0.45
                };
            let droop = if p % 2 == 0 { -0.035 } else { 0.015 };
            let at = vec3(angle.cos() * out, foot + droop, angle.sin() * out);
            let normal = vec3(angle.cos(), 0.9, angle.sin()).normalize();
            tree.corner(at, normal, vec2(1.0, (p % 2) as f32));
        }
        for p in 0..points {
            let (a, b) = (first + p, first + (p + 1) % points);
            tree.order.extend([apex, b, a]);
            tree.order.extend([under, a, b]);
        }
    }
    tree
}

/// Places of firs on the slope: in woods, not on the walls.
fn woods(props: &mut Props) {
    let (mut close, mut far) = (Vec::new(), Vec::new());
    for i in 0..24000 {
        let n = i as f32 * 1.73;
        let x = hash(n) * PERIOD;
        let z = -9.0 - hash(n + 1.0).powf(1.15) * 176.0;
        let wood = rounded(PERIOD, x, z, 21.0) * 0.7 + rounded(PERIOD, x, z, 7.0) * 0.3;
        let y = near_height(x, z);
        let steep = (y - near_height(x, z - 1.5))
            .abs()
            .max((y - near_height(x + 1.5, z)).abs());
        // Nowhere the village stands.
        let clear = z < -150.0 && (x - VILLAGE).abs() < 55.0;
        // Near the track they stand in groups, with the valley between them.
        let open = z > -70.0 && rounded(PERIOD, x, 0.0, 26.0) < 0.56;
        if wood < 0.53 || steep > 1.9 || clear || open {
            continue;
        }
        // Old high trees on the steep shoulder, smaller ones down in the valley.
        let old = 1.0 - smoothstep(50.0, 130.0, -z);
        let tall = 2.0 + (4.5 + 9.0 * old) * hash(n + 2.0).powf(1.6) * smoothstep(0.52, 0.66, wood);
        // Their tips stay below the view into the valley.
        let tall = tall.min(-y - (-z * 0.2).max(1.2));
        if tall < 1.0 {
            continue;
        }
        let by = turned(
            vec3(x, y - 0.35, z),
            Vec3::splat(tall),
            vec3(0.0, hash(n + 3.0) * TAU, (hash(n + 4.0) - 0.5) * 0.07),
        );
        let green = vec3(0.016, 0.034, 0.026).lerp(vec3(0.03, 0.045, 0.022), hash(n + 5.0));
        let tree = thing(by, green, [PROP, hash(n + 6.0)])
            .look(Look::Fir)
            .rough(0.9);
        if z > -70.0 {
            close.push(tree);
        } else {
            far.push(tree);
        }
    }
    props.add(KIND.part(), Layer::Solid, fir(14, 13), close);
    props.add(KIND.part(), Layer::Solid, fir(7, 8), far);
}

/// Where the village lies along the track.
const VILLAGE: f32 = 150.0;

fn roof_mesh() -> Mesh {
    shape::push(&[vec2(-0.62, 0.0), vec2(0.62, 0.0), vec2(0.0, 0.55)], 1.18)
}

/// The chalets and their church, snow on every roof.
fn village(props: &mut Props) {
    let (mut walls, mut roofs, mut panes) = (Vec::new(), Vec::new(), Vec::new());
    let snow = vec3(0.62, 0.66, 0.78);
    for i in 0..46 {
        let n = i as f32 * 4.9;
        let x = VILLAGE + (hash(n) - 0.5) * (40.0 + 60.0 * hash(n + 9.0));
        let z = -158.0 - hash(n + 1.0) * 62.0;
        let ground = village_ground(x, z);
        let size = vec3(3.4 + 2.6 * hash(n + 2.0), 2.4 + 1.6 * hash(n + 3.0), 3.4);
        let turn = Vec3::Y * ((hash(n + 4.0) - 0.5) * 1.1);
        let wood = vec3(0.075, 0.04, 0.022).lerp(vec3(0.22, 0.18, 0.13), hash(n + 5.0).powi(3));
        let middle = vec3(x, ground + size.y / 2.0 - 0.2, z);
        walls.push(thing(turned(middle, size, turn), wood, [PROP, 0.0]).rough(0.85));
        // The shape is pushed from z 0 forward: back by half.
        let on = vec3(x, ground + size.y - 0.25, z);
        let spin = glam::Quat::from_rotation_y(turn.y);
        let roof = vec3(size.x, size.y * 0.85, size.z);
        let on = on - spin * (Vec3::Z * roof.z * 0.59);
        roofs.push(thing(turned(on, roof, turn), snow, [PROP, 0.0]).rough(0.85));
        for w in 0..3 {
            if hash(n + 6.0 + w as f32) < 0.25 {
                continue;
            }
            let off = vec3((w as f32 - 1.0) * size.x * 0.3, -0.15, size.z / 2.0 + 0.04);
            let by = turned(middle + spin * off, vec3(0.6, 0.75, 0.06), turn);
            let pane = thing(by, vec3(1.0, 0.56, 0.18), [PROP, 0.0])
                .glow(4.0)
                .seed(hash(n + 8.0 + w as f32))
                .look(Look::Window);
            panes.push(pane);
        }
    }
    church(&mut walls, &mut panes, props, snow);
    props.add(KIND.part(), Layer::Solid, mesh::block(0.02), walls);
    props.add(KIND.part(), Layer::Solid, roof_mesh(), roofs);
    props.add(KIND.part(), Layer::Bare, mesh::block(0.05), panes);
}

fn village_ground(x: f32, z: f32) -> f32 {
    if z < SEAM {
        FLOOR
    } else {
        near_height(x, z)
    }
}

fn church(walls: &mut Vec<Thing>, panes: &mut Vec<Thing>, props: &mut Props, snow: Vec3) {
    let (x, z) = (VILLAGE - 8.0, -178.0);
    let ground = village_ground(x, z);
    let white = vec3(0.55, 0.52, 0.48);
    walls.push(thing(
        at(vec3(x, ground + 6.0, z), vec3(4.6, 12.5, 4.6)),
        white,
        [PROP, 0.0],
    ));
    walls.push(thing(
        at(vec3(x + 7.0, ground + 3.0, z), vec3(10.0, 6.0, 6.0)),
        white,
        [PROP, 0.0],
    ));
    for y in [9.5, 5.0] {
        let by = at(vec3(x, ground + y, z + 2.34), vec3(0.8, 1.5, 0.06));
        panes.push(
            thing(by, vec3(1.0, 0.62, 0.25), [PROP, 0.0])
                .glow(5.0)
                .seed(0.1)
                .look(Look::Window),
        );
    }
    let spire = mesh::lathe(
        &[
            vec2(0.0, 0.0),
            vec2(3.2, 0.0),
            vec2(1.1, 2.0),
            vec2(0.0, 10.0),
        ],
        8,
    );
    let foot = at(vec3(x, ground + 12.2, z), Vec3::ONE);
    let spire_thing = thing(foot, vec3(0.14, 0.2, 0.24), [PROP, 0.0])
        .rough(0.5)
        .metal(0.4);
    props.add(KIND.part(), Layer::Solid, spire, vec![spire_thing]);
    let roof = at(vec3(x + 7.0, ground + 5.8, z - 3.54), vec3(10.0, 5.0, 6.0));
    props.add(
        KIND.part(),
        Layer::Solid,
        roof_mesh(),
        vec![thing(roof, snow, [PROP, 0.0])],
    );
}

/// The viaduct: from one pier to the next, how deep the deck lies, where it runs.
const BAY: f32 = 15.0;
const DECK: f32 = -38.0;
const VIADUCT: f32 = -112.0;
const BRIDGE: [f32; 2] = [228.0, 9.0];

/// One bay: the wall above an arch.
fn arch() -> Mesh {
    const PIECES: u32 = 14;
    let (half, pier, high) = (BAY / 2.0, 1.5, 8.0);
    let round = half - pier;
    let mut outline = vec![vec2(-half, -high), vec2(-round, -high)];
    outline.extend((1..PIECES).map(|i| {
        let angle = std::f32::consts::PI * (1.0 - i as f32 / PIECES as f32);
        vec2(angle.cos() * round, -high + angle.sin() * round)
    }));
    outline.extend([
        vec2(round, -high),
        vec2(half, -high),
        vec2(half, 0.0),
        vec2(-half, 0.0),
    ]);
    shape::push(&outline, 4.6)
}

fn viaduct(props: &mut Props) {
    let stone = vec3(0.2, 0.165, 0.14);
    let [from, bays] = BRIDGE;
    let (mut arches, mut blocks, mut snow) = (Vec::new(), Vec::new(), Vec::new());
    for i in 0..bays as u32 {
        let x = from + i as f32 * BAY;
        let by = at(vec3(x + BAY / 2.0, DECK, VIADUCT - 2.3), Vec3::ONE);
        arches.push(thing(by, stone, [PROP, 0.0]).look(Look::Stone).rough(0.9));
    }
    for i in 0..=bays as u32 {
        let x = from + i as f32 * BAY;
        let ground = near_height(x, VIADUCT) - 3.0;
        let top = DECK - 8.0;
        if ground >= top {
            continue;
        }
        let by = at(
            vec3(x, (top + ground) / 2.0, VIADUCT),
            vec3(3.0, top - ground + 0.3, 4.6),
        );
        blocks.push(
            thing(by, stone, [PROP, 0.0])
                .look(Look::Stone)
                .rough(0.9),
        );
    }
    let length = bays * BAY;
    let middle = from + length / 2.0;
    for z in [VIADUCT - 2.2, VIADUCT + 2.2] {
        let by = at(vec3(middle, DECK + 0.55, z), vec3(length, 1.1, 0.35));
        blocks.push(thing(by, stone, [PROP, 0.0]).look(Look::Stone));
        let cap = at(vec3(middle, DECK + 1.2, z), vec3(length, 0.22, 0.5));
        snow.push(thing(cap, vec3(0.65, 0.7, 0.82), [PROP, 0.0]).rough(0.85));
    }
    portals(props);
    props.add(KIND.part(), Layer::Solid, arch(), arches);
    props.add(KIND.part(), Layer::Solid, mesh::block(0.01), blocks);
    props.add(KIND.part(), Layer::Solid, mesh::block(0.1), snow);
    little_train(props);
}

/// Rock that swallows the little train at both ends of the bridge.
fn portals(props: &mut Props) {
    let [from, bays] = BRIDGE;
    let rocks = [from - 6.0, from + bays * BAY + 6.0]
        .into_iter()
        .enumerate()
        .map(|(i, x)| {
            let by = turned(
                vec3(x, DECK - 12.0, VIADUCT - 1.0),
                vec3(24.0, 30.0, 15.0),
                Vec3::Y * i as f32 * 2.0,
            );
            thing(by, vec3(0.13, 0.11, 0.11), [PROP, 0.0])
                .look(Look::Snow)
                .rough(0.9)
        });
    props.add(KIND.part(), Layer::Solid, mesh::boulder(5.0, 14), rocks.collect());
}

/// A train of lit windows crossing the valley.
fn little_train(props: &mut Props) {
    let (mut cars, mut panes) = (Vec::new(), Vec::new());
    for car in 0..5 {
        // Placed round x 0: `alps_bend` puts each car on its way over the bridge.
        let x = car as f32 * 7.4;
        let drive = |by: Affine3A, tint: Vec3| thing(by, tint, [TRAIN, x]);
        let body = at(vec3(x, DECK + 2.0, VIADUCT), vec3(7.0, 2.6, 2.6));
        cars.push(drive(body, vec3(0.24, 0.03, 0.02)).rough(0.5));
        for w in 0..5 {
            let place = vec3(x - 2.6 + w as f32 * 1.3, DECK + 2.3, VIADUCT + 1.33);
            let by = at(place, vec3(0.8, 0.8, 0.05));
            panes.push(drive(by, vec3(1.0, 0.7, 0.35)).glow(4.0).look(Look::Mid));
        }
    }
    props.add(KIND.part(), Layer::Solid, mesh::block(0.1), cars);
    props.add(KIND.part(), Layer::Bare, mesh::block(0.05), panes);
}

/// From one lantern beside the track to the next.
const LANTERNS: f32 = 14.0;
const LANTERN: Vec2 = vec2(-0.55, -4.15);

/// Posts with lanterns, and a snow fence here and there.
fn wayside(props: &mut Props) {
    let bar = mesh::block(0.06);
    let timber = vec3(0.07, 0.045, 0.03);
    let (mut wood, mut caps, mut glass) = (Vec::new(), Vec::new(), Vec::new());
    for i in 0..(PERIOD / LANTERNS) as u32 {
        let x = i as f32 * LANTERNS + LANTERNS / 2.0;
        let [from, count] = GALLERY;
        if (from - 1.0..from + count * PILLARS + 1.0).contains(&x) {
            continue;
        }
        let z = LANTERN.y;
        let post = at(vec3(x, -1.6, z), vec3(0.11, 2.1, 0.11));
        wood.push(thing(post, timber, [PROP, 0.0]));
        let lid = at(vec3(x, LANTERN.x + 0.2, z), vec3(0.3, 0.06, 0.3));
        wood.push(thing(lid, timber, [PROP, 0.0]));
        let cap = at(vec3(x, LANTERN.x + 0.27, z), vec3(0.34, 0.09, 0.34));
        caps.push(thing(cap, vec3(0.7, 0.74, 0.85), [PROP, 0.0]));
        let lamp = at(vec3(x, LANTERN.x, z), vec3(0.17, 0.26, 0.17));
        glass.push(
            thing(lamp, vec3(1.0, 0.55, 0.16), [PROP, 0.0])
                .glow(5.0)
                .look(Look::Low),
        );
    }
    for i in 0..420 {
        let x = i as f32 * 0.55 + 40.0;
        if !(x < 120.0 || (196.0..262.0).contains(&x)) {
            continue;
        }
        let n = x * 3.1;
        let z = -4.5 + (x * 0.11).sin() * 0.3;
        let slat = turned(
            vec3(x, near_height(x, z) + 0.45, z),
            vec3(0.13, 1.1 + 0.2 * hash(n), 0.04),
            Vec3::Z * (hash(n + 1.0) - 0.5) * 0.12,
        );
        wood.push(thing(slat, timber * (0.8 + 0.6 * hash(n + 2.0)), [PROP, 0.0]));
    }
    props.add(KIND.part(), Layer::Solid, bar.clone(), wood);
    props.add(KIND.part(), Layer::Solid, mesh::block(0.3), caps);
    props.add(KIND.part(), Layer::Bare, bar, glass);
}

/// A snow gallery over the track: pillars far enough apart that they pass calmly.
const GALLERY: [f32; 2] = [330.0, 5.0];
const PILLARS: f32 = 11.0;

fn gallery(props: &mut Props) {
    let [from, count] = GALLERY;
    let stone = vec3(0.17, 0.145, 0.125);
    let (mut blocks, mut snow) = (Vec::new(), Vec::new());
    for i in 0..=count as u32 {
        let x = from + i as f32 * PILLARS;
        let pillar = at(vec3(x, -0.4, -3.55), vec3(0.55, 4.4, 0.55));
        blocks.push(thing(pillar, stone, [PROP, 0.0]).look(Look::Stone));
        let knee = turned(
            vec3(x + 0.55, 1.15, -3.55),
            vec3(0.22, 1.5, 0.35),
            Vec3::Z * -0.75,
        );
        blocks.push(thing(knee, stone, [PROP, 0.0]).look(Look::Stone));
    }
    let length = count * PILLARS + 0.6;
    let middle = from + count * PILLARS / 2.0;
    let beam = at(vec3(middle, 1.82, -3.3), vec3(length, 0.42, 1.4));
    blocks.push(thing(beam, stone, [PROP, 0.0]).look(Look::Stone));
    let cap = at(vec3(middle, 2.14, -3.35), vec3(length, 0.3, 1.6));
    snow.push(thing(cap, vec3(0.65, 0.7, 0.82), [PROP, 0.0]));
    // Icicles under the beam.
    let ice = mesh::lathe(&[vec2(0.0, -1.0), vec2(0.5, 0.0), vec2(0.0, 0.0)], 6);
    let icicles = (0..230).map(|i| {
        let n = i as f32 * 2.7;
        let x = from + hash(n) * count * PILLARS;
        let long = 0.08 + 0.34 * hash(n + 1.0).powi(3);
        let by = at(vec3(x, 1.62, -2.66), vec3(0.04, long, 0.04));
        thing(by, vec3(0.6, 0.75, 0.95), [PROP, 0.0])
            .rough(0.1)
            .glow(0.12)
    });
    props.add(KIND.part(), Layer::Bare, ice, icicles.collect());
    props.add(KIND.part(), Layer::Solid, mesh::block(0.03), blocks);
    props.add(KIND.part(), Layer::Solid, mesh::block(0.12), snow);
}

impl World for Alps {
    fn props(&self, props: &mut Props) {
        range(props);
        slope(props);
        woods(props);
        village(props);
        viaduct(props);
        wayside(props);
        gallery(props);
    }

    fn mood(&self, here: &Here) -> Mood {
        let swell = here.sound.swell;
        Mood {
            // Not the sun: it has left the valley. What the high snow throws down.
            sun: vec3(0.2, 0.13, 0.2),
            way: vec3(0.7, 0.5, -0.3),
            beams: 0.0,
            sky: vec3(0.11, 0.17, 0.38) * (1.0 + 0.2 * here.glory),
            ground: vec3(0.07, 0.08, 0.14),
            fog: Fog {
                colour: vec3(0.1, 0.12, 0.25),
                density: 0.00085 * (1.0 + 0.35 * swell),
                height: 75.0,
            },
            glow: vec3(0.16, 0.09, 0.12) * (1.0 + 0.5 * here.glory),
            spill: 0.0,
        }
    }

    fn lamps(&self, here: &Here, weight: &dyn Fn(f32) -> f32, lamps: &mut Vec<Lamp>) {
        let flame = kelvin(2100.0);
        let bass = here.sound.low;
        for x in here.every(LANTERNS / 2.0, LANTERNS, 6) {
            let hit = here.sound.onset[0]
                * if here.takes_turn((here.along(x) / LANTERNS).floor()) {
                    1.0
                } else {
                    -0.6
                };
            let far = 1.0 - smoothstep(26.0, 40.0, x.abs());
            let much = weight(x) * far * (5.0 + 3.0 * bass + 3.0 * hit);
            let place = vec3(x, LANTERN.x, LANTERN.y);
            lamps.push(Lamp::bulb(place, 9.0, flame * much).halo(0.1 + 0.06 * bass));
        }
        let x = here.nearest(VILLAGE);
        let much = weight(x.clamp(-200.0, 200.0)) * (260.0 + 160.0 * bass);
        for dx in [-18.0, 14.0] {
            let place = vec3(x + dx, FLOOR + 5.0, -180.0);
            lamps.push(Lamp::bulb(place, 30.0, flame * much).halo(0.02));
        }
    }
}
