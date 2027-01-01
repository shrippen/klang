//! The meshes of plants, one metre high, built of ribbons: blades, leaves, fronds, limbs.
//! Real geometry, no cut-out pictures: its edges are the card's own, smoothed by its samples.
//!
//! ```text
//!   spine:  o───o───o───o        a ribbon is two corners at each point of a spine,
//!   width:  ▏   █   ▊   ·        `side` to each side of it
//! ```

use std::f32::consts::{PI, TAU};

use bytemuck::{Pod, Zeroable};
use glam::{Vec3, vec3};

use crate::land::Form;
use crate::mesh::hash;

/// A corner of a plant: `Sprig` in `plant.wgsl`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct Sprig {
    at: Vec3,
    side: Vec3,
    normal: Vec3,
    /// Bend, tremble, stem 0 or leaf 1 (a bough: `NEEDLES` and -1..1 across), light left.
    data: [f32; 4],
}

#[derive(Default)]
pub struct Model {
    pub corners: Vec<Sprig>,
    pub order: Vec<u32>,
}

/// How fine a mesh is: near, at a distance, far off.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fine {
    Near,
    Mid,
    Far,
}

#[derive(Clone, Copy)]
enum Part {
    Stem,
    Leaf,
    /// Its needles are cut out as it is drawn (`plant.wgsl`).
    Bough,
}

/// A bough's middle line in `Sprig::data`, as `plant.wgsl`.
const NEEDLES: f32 = 3.0;

/// One point of a ribbon's spine: where, how wide to each side, and how it sways.
#[derive(Clone, Copy)]
struct Knot {
    at: Vec3,
    half: f32,
    bend: f32,
    tremble: f32,
    shade: f32,
}

/// Numbers 0..1 in a row, the same for the same mesh.
struct Chance(f32);

impl Chance {
    fn next(&mut self) -> f32 {
        self.0 += 1.0;
        hash(self.0 * 1.618)
    }

    /// -1..1
    fn either(&mut self) -> f32 {
        self.next() * 2.0 - 1.0
    }
}

impl Model {
    /// A ribbon along `knots`, `across` its width's way, facing `normal`.
    fn ribbon(&mut self, part: Part, across: Vec3, normal: Vec3, knots: &[Knot]) {
        let tone = |side: f32| match part {
            Part::Stem => 0.0,
            Part::Leaf => 1.0,
            Part::Bough => NEEDLES + side,
        };
        let first = self.corners.len() as u32;
        for knot in knots {
            for side in [-1.0, 1.0] {
                self.corners.push(Sprig {
                    at: knot.at,
                    side: across * (knot.half * side),
                    normal: (normal + across * (0.35 * side)).normalize_or(Vec3::Y),
                    data: [knot.bend, knot.tremble, tone(side), knot.shade],
                });
            }
        }
        for i in 0..knots.len().saturating_sub(1) as u32 {
            let a = first + 2 * i;
            self.order.extend([a, a + 1, a + 3, a, a + 3, a + 2]);
        }
    }

    /// A leaf of four corners from `foot` along `way`, `half` wide.
    fn leaf(&mut self, foot: Vec3, way: Vec3, half: f32, shade: f32) {
        let across = way.cross(Vec3::Y).normalize_or(Vec3::X);
        let normal = across.cross(way).normalize_or(Vec3::Y);
        let first = self.corners.len() as u32;
        // Foot, the two sides, tip: two triangles, no corner twice.
        for (share, side) in [(0.0, 0.0), (0.45, -1.0), (0.45, 1.0), (1.0, 0.0)] {
            let at = foot + way * share;
            self.corners.push(Sprig {
                at,
                side: across * (half * side),
                normal: (normal + across * (0.35 * side)).normalize_or(Vec3::Y),
                data: [at.y.clamp(0.0, 1.0), share, 1.0, shade],
            });
        }
        self.order
            .extend([0, 2, 1, 1, 2, 3].map(|step| first + step));
    }

    /// An upright trunk of `sides`, `foot` thick at the ground, gone to `top` at `high`.
    fn trunk(&mut self, sides: u32, foot: f32, top: f32, high: f32) {
        let first = self.corners.len() as u32;
        for (y, thick, shade) in [(0.0, foot, 0.45), (high, top, 0.8)] {
            for i in 0..=sides {
                let (sin, cos) = (i as f32 / sides as f32 * TAU).sin_cos();
                let out = vec3(cos, 0.0, sin);
                self.corners.push(Sprig {
                    at: vec3(0.0, y, 0.0),
                    side: out * thick,
                    normal: out,
                    data: [y * y, 0.0, 0.0, shade],
                });
            }
        }
        for i in 0..sides {
            let (a, b) = (first + i, first + i + sides + 1);
            self.order.extend([a, b, a + 1, a + 1, b, b + 1]);
        }
    }
}

/// A blade from `foot`, `long` upwards and leaning out by `lean` towards `out`.
struct Arc {
    foot: Vec3,
    out: Vec3,
    long: f32,
    lean: f32,
}

impl Arc {
    fn at(&self, share: f32) -> Vec3 {
        self.foot + Vec3::Y * (self.long * share) + self.out * (self.lean * share * share)
    }

    fn normal(&self, share: f32) -> Vec3 {
        let along = vec3(0.0, self.long, 0.0) + self.out * (2.0 * self.lean * share);
        let across = self.out.cross(Vec3::Y);
        along.cross(across).normalize_or(Vec3::Y)
    }

    /// `pieces` knots along it, as wide as `width` says at each share.
    fn knots(&self, pieces: u32, width: impl Fn(f32) -> f32) -> Vec<Knot> {
        (0..=pieces)
            .map(|i| {
                let share = i as f32 / pieces as f32;
                let at = self.at(share);
                Knot {
                    at,
                    half: width(share),
                    bend: at.y.clamp(0.0, 1.0),
                    tremble: share * share,
                    // Darker down among the others.
                    shade: 0.25 + 0.75 * share.powf(0.7),
                }
            })
            .collect()
    }

    fn across(&self) -> Vec3 {
        self.out.cross(Vec3::Y).normalize_or(Vec3::X)
    }
}

fn around(angle: f32) -> Vec3 {
    let (sin, cos) = angle.sin_cos();
    vec3(cos, 0.0, sin)
}

fn grass(model: &mut Model, fine: Fine) {
    let (blades, pieces, half) = match fine {
        Fine::Near => (6, 3, 0.024),
        _ => (3, 1, 0.05),
    };
    let mut chance = Chance(1.0);
    for i in 0..blades {
        let out = around(i as f32 / blades as f32 * TAU + chance.next() * 2.0);
        let arc = Arc {
            foot: out * (0.04 + 0.14 * chance.next()),
            out,
            long: 0.6 + 0.4 * chance.next(),
            lean: 0.12 + 0.45 * chance.next(),
        };
        let knots = arc.knots(pieces, |s| half * (1.0 - s * s));
        model.ribbon(Part::Leaf, arc.across(), arc.normal(0.5), &knots);
    }
}

fn flower(model: &mut Model, fine: Fine) {
    let arc = Arc {
        foot: Vec3::ZERO,
        out: Vec3::X,
        long: 0.92,
        lean: 0.12,
    };
    let near = fine == Fine::Near;
    let stem = arc.knots(if near { 3 } else { 1 }, |_| 0.014);
    model.ribbon(Part::Stem, Vec3::Z, Vec3::X, &stem);
    let head = arc.at(1.0);
    let petals = if near { 7 } else { 3 };
    let half = if near { 0.065 } else { 0.13 };
    for i in 0..petals {
        let way = around(i as f32 / petals as f32 * TAU);
        model.leaf(head, way * 0.17 + Vec3::Y * 0.05, half, 1.0);
    }
    if near {
        for i in 0..3 {
            let way = around(i as f32 * 2.3 + 0.4);
            model.leaf(Vec3::Y * 0.05, way * 0.3 + Vec3::Y * 0.25, 0.04, 0.4);
        }
    }
}

/// One frond: a rachis with leaflets to both sides.
fn frond(model: &mut Model, arc: &Arc, pairs: u32) {
    let rachis = arc.knots(5, |s| 0.012 * (1.0 - s));
    model.ribbon(Part::Stem, arc.across(), arc.normal(0.5), &rachis);
    for i in 0..pairs {
        let share = 0.15 + 0.85 * (i as f32 + 0.5) / pairs as f32;
        let long = 0.24 * (1.0 - share * 0.75);
        let along = (arc.at(share + 0.05) - arc.at(share)).normalize_or(Vec3::Y);
        for side in [-1.0, 1.0] {
            let way = arc.across() * side + along * 0.55 - Vec3::Y * 0.15;
            let shade = 0.35 + 0.65 * share;
            model.leaf(
                arc.at(share),
                way.normalize_or(Vec3::X) * long,
                long * 0.2,
                shade,
            );
        }
    }
}

fn fern(model: &mut Model, fine: Fine) {
    let (fronds, pairs) = match fine {
        Fine::Near => (8, 10),
        Fine::Mid => (6, 5),
        Fine::Far => (5, 0),
    };
    let mut chance = Chance(40.0);
    for i in 0..fronds {
        let out = around(i as f32 / fronds as f32 * TAU + chance.next());
        let arc = Arc {
            foot: Vec3::ZERO,
            out,
            long: 0.55 + 0.45 * chance.next(),
            lean: 0.55 + 0.3 * chance.next(),
        };
        if pairs > 0 {
            frond(model, &arc, pairs);
            continue;
        }
        let knots = arc.knots(2, |s| 0.1 * (s * PI).sin() + 0.01);
        model.ribbon(Part::Leaf, arc.across(), arc.normal(0.5), &knots);
    }
}

/// Large leaves, each on its stalk, drooping at the tip.
fn broad_leaves(model: &mut Model, fine: Fine) {
    let (leaves, pieces) = match fine {
        Fine::Near => (7, 7),
        Fine::Mid => (6, 3),
        Fine::Far => (4, 2),
    };
    let mut chance = Chance(80.0);
    for i in 0..leaves {
        let out = around(i as f32 * 2.4 + chance.next());
        let stalk = Arc {
            foot: Vec3::ZERO,
            out,
            long: 0.35 + 0.55 * chance.next(),
            lean: 0.12,
        };
        let knots = stalk.knots(if fine == Fine::Near { 3 } else { 1 }, |_| 0.012);
        model.ribbon(Part::Stem, stalk.across(), stalk.normal(0.5), &knots);

        let foot = stalk.at(1.0);
        let long = 0.45 + 0.2 * chance.next();
        let droop = 0.25 + 0.3 * chance.next();
        let knots: Vec<_> = (0..=pieces)
            .map(|k| {
                let s = k as f32 / pieces as f32;
                let at = foot + out * (long * s) + Vec3::Y * (long * (0.45 * s - droop * s * s));
                Knot {
                    at,
                    half: 0.19 * (s * PI * 0.92 + 0.12).sin().max(0.0) * (1.0 - s * s * 0.5),
                    bend: at.y.clamp(0.0, 1.0),
                    tremble: s,
                    shade: 0.55 + 0.45 * s,
                }
            })
            .collect();
        let across = stalk.across();
        let normal = across.cross(out + Vec3::Y * 0.1).normalize_or(Vec3::Y);
        model.ribbon(Part::Leaf, across, normal * normal.y.signum(), &knots);
    }
}

/// Leaves strewn through an egg around `middle`, `radius` wide and high.
struct Crown {
    middle: Vec3,
    radius: Vec3,
    leaves: u32,
    long: f32,
}

impl Crown {
    fn fill(&self, model: &mut Model, chance: &mut Chance) {
        for _ in 0..self.leaves {
            let way = vec3(chance.either(), chance.either(), chance.either());
            let way = way.normalize_or(Vec3::Y);
            // More leaves outside than in.
            let deep = 0.45 + 0.55 * chance.next().sqrt();
            let at = self.middle + way * self.radius * deep;
            let turn = way + vec3(chance.either(), chance.either() - 0.4, chance.either());
            let leaf = turn.normalize_or(Vec3::X) * self.long;
            let shade = (0.2 + 0.8 * deep * (0.65 + 0.35 * way.y)).clamp(0.0, 1.0);
            model.leaf(at - leaf * 0.5, leaf, self.long * 0.34, shade);
        }
    }
}

fn bush(model: &mut Model, fine: Fine) {
    let (leaves, long) = match fine {
        Fine::Near => (280, 0.13),
        Fine::Mid => (50, 0.33),
        Fine::Far => (12, 0.6),
    };
    let crown = Crown {
        middle: vec3(0.0, 0.48, 0.0),
        radius: vec3(0.55, 0.48, 0.55),
        leaves,
        long,
    };
    crown.fill(model, &mut Chance(120.0));
}

fn broadleaf(model: &mut Model, fine: Fine) {
    let (sides, leaves, long) = match fine {
        Fine::Near => (7, 900, 0.064),
        Fine::Mid => (4, 160, 0.14),
        Fine::Far => (3, 30, 0.3),
    };
    model.trunk(sides, 0.035, 0.012, 0.66);
    let mut chance = Chance(200.0);
    if fine == Fine::Near {
        for i in 0..5 {
            let out = around(i as f32 * 2.4);
            let arc = Arc {
                foot: Vec3::Y * (0.3 + 0.07 * i as f32),
                out,
                long: 0.25,
                lean: 0.14,
            };
            let knots = arc.knots(2, |s| 0.012 * (1.0 - 0.7 * s));
            model.ribbon(Part::Stem, arc.across(), arc.normal(0.5), &knots);
        }
    }
    let lumps = [
        (vec3(0.0, 0.74, 0.0), vec3(0.27, 0.26, 0.27), 2),
        (vec3(0.19, 0.58, 0.06), vec3(0.18, 0.15, 0.18), 1),
        (vec3(-0.17, 0.6, -0.09), vec3(0.19, 0.16, 0.19), 1),
        (vec3(-0.02, 0.55, 0.18), vec3(0.16, 0.13, 0.16), 1),
    ];
    for (middle, radius, share) in lumps {
        let crown = Crown {
            middle,
            radius,
            leaves: leaves * share / 5,
            long,
        };
        crown.fill(model, &mut chance);
    }
}

/// Whorls of drooping boughs, narrower towards the top, no two alike: some are missing,
/// some hang far out.
fn conifer(model: &mut Model, fine: Fine) {
    let (sides, whorls, boughs, pieces) = match fine {
        Fine::Near => (6, 26, 7, 3),
        Fine::Mid => (4, 17, 5, 2),
        Fine::Far => (3, 9, 3, 1),
    };
    // No higher than the boughs hide it: far off, a pixel is wider than its top.
    let high = if fine == Fine::Far { 0.45 } else { 0.93 };
    model.trunk(sides, 0.022, 0.004, high);
    let mut chance = Chance(300.0);
    // Far off few boughs stand for many: they hang lower, over the gaps.
    let over = 1.15 / whorls as f32;
    for whorl in 0..whorls {
        let share = (whorl as f32 + 0.6 * chance.next()) / whorls as f32;
        let foot = 0.07 + 0.9 * share;
        let reach = 0.19 * (1.0 - share).powf(0.85) + 0.014;
        // The crown swells and narrows on its way up.
        let reach = reach * (0.8 + 0.35 * chance.next());
        for i in 0..boughs {
            let angle = (i as f32 + 0.7 * chance.next()) / boughs as f32 * TAU + whorl as f32 * 2.4;
            let out = around(angle);
            let long = reach * (0.6 + 0.55 * chance.next());
            let wide = long * (1.9 / boughs as f32 + 0.16);
            let hang = 0.35 + 0.4 * (1.0 - share) + 0.2 * chance.next();
            let knots: Vec<_> = (0..=pieces)
                .map(|k| {
                    let s = k as f32 / pieces as f32;
                    // Down, and up again at the tip.
                    let drop = long * (hang * s - 0.35 * s * s) + over * s;
                    Knot {
                        at: Vec3::Y * (foot + 0.02 - drop) + out * (long * s),
                        half: wide * (1.0 - 0.85 * s * s),
                        bend: foot * foot.sqrt(),
                        tremble: s * 0.5,
                        shade: (0.04 + 0.7 * s * s.sqrt() + 0.26 * share).min(1.0),
                    }
                })
                .collect();
            let normal = (Vec3::Y * 0.8 + out).normalize();
            model.ribbon(Part::Bough, out.cross(Vec3::Y), normal, &knots);
        }
    }
    let tip = if fine == Fine::Near { 0.012 } else { 0.028 };
    model.leaf(vec3(0.0, 0.86, 0.0), Vec3::Y * 0.17, tip, 0.8);
}

pub fn model(form: Form, fine: Fine) -> Model {
    let mut model = Model::default();
    match form {
        Form::Grass => grass(&mut model, fine),
        Form::Flower => flower(&mut model, fine),
        Form::Fern => fern(&mut model, fine),
        Form::Leaves => broad_leaves(&mut model, fine),
        Form::Bush => bush(&mut model, fine),
        Form::Conifer => conifer(&mut model, fine),
        Form::Broadleaf => broadleaf(&mut model, fine),
    }
    model
}

#[cfg(test)]
mod tests {
    use super::*;

    const FORMS: [Form; 7] = [
        Form::Grass,
        Form::Flower,
        Form::Fern,
        Form::Leaves,
        Form::Bush,
        Form::Conifer,
        Form::Broadleaf,
    ];

    #[test]
    fn every_plant_is_a_metre_high_and_plainer_far_off() {
        for form in FORMS {
            let count = [Fine::Near, Fine::Mid, Fine::Far].map(|fine| {
                let model = model(form, fine);
                let top = model.corners.iter().map(|c| c.at.y).fold(0.0, f32::max);
                assert!((0.45..1.15).contains(&top), "{form:?} {fine:?}: {top}");
                let whole = model
                    .corners
                    .iter()
                    .all(|c| c.at.is_finite() && c.normal.is_finite());
                assert!(whole, "{form:?} {fine:?}");
                model.order.len() / 3
            });
            println_count(form, count);
            assert!(
                count[0] > count[2] && count[0] >= count[1],
                "{form:?} {count:?}"
            );
        }
    }

    #[allow(clippy::print_stderr)]
    fn println_count(form: Form, count: [usize; 3]) {
        eprintln!("{form:?}: {count:?} triangles near, mid, far");
    }
}
