//! The range behind the valley: its ridges, the shadows they throw, its mesh.

use std::sync::LazyLock;

use glam::{Vec2, Vec3, vec2, vec3};

use super::{END, FAR_GROUND, FLOOR, KIND, RANGE, SEAM, SUN, rounded, thing, upward};
use crate::light::smoothstep;
use crate::mesh::{self, Mesh};
use crate::props::{Layer, Props};
use crate::ride::build::{Look, Looks, at};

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

pub(super) fn build(props: &mut Props) {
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
static TIPS: LazyLock<Vec<Vec3>> = LazyLock::new(|| {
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
