//! The ride's WGSL: what every world shares, each world's file, and between them what depends
//! on the number of worlds, written from `Kind`.
//!
//! ```text
//!  ride.wgsl ──► worlds_bend/sky/glance/spark… (written here) ──► city_*, mine_*, hole_*
//! ```

use std::fmt::Write;

use glam::Vec4;

use super::build::Look;
use super::track::{SPAN, STRETCHES};
use super::world::{Kind, PERIOD};
use super::{COVER, SIGHT, TURN, WAY, carriage, city, coast, platform};
use crate::scene::OWN;

/// Numbers a vec4 holds.
const FOUR: usize = 4;
/// `own` before the mixes: the line, the borders.
const MIXES: usize = 2;
/// A world is called from where it is this much there.
const SEEN: &str = ".002";
/// Where one is most of what there is, it says how the sparks go.
const MOST: &str = ".5";

const SHARED: [&str; 4] = [
    include_str!("../../shaders/ride.wgsl"),
    include_str!("../../shaders/aboard.wgsl"),
    include_str!("../../shaders/round.wgsl"),
    include_str!("../../shaders/roof.wgsl"),
];

/// A world's part of the shader: the name its functions begin with, and its files.
pub(super) struct Part {
    name: &'static str,
    code: &'static str,
}

pub(super) fn part(kind: Kind) -> Part {
    let (name, code) = match kind {
        Kind::City => ("city", include_str!("../../shaders/city.wgsl")),
        Kind::Mine => (
            "mine",
            concat!(
                include_str!("../../shaders/ore.wgsl"),
                include_str!("../../shaders/mine.wgsl")
            ),
        ),
        Kind::Hole => ("hole", include_str!("../../shaders/hole.wgsl")),
        Kind::Coast => ("coast", include_str!("../../shaders/coast.wgsl")),
    };
    Part { name, code }
}

/// Where the things told lie in `own`, as `ride.wgsl` lists them.
pub(super) struct Layout {
    /// vec4s a mix of worlds takes.
    rows: usize,
    pub(super) platforms: usize,
    pub(super) hole: usize,
    pub(super) song: usize,
    pub(super) tint: usize,
    pub(super) dawn: usize,
}

/// The ride's own.
pub(super) const LAYOUT: Layout = Layout::of(Kind::ALL.len());

impl Layout {
    const fn of(worlds: usize) -> Self {
        let rows = worlds.div_ceil(FOUR);
        let platforms = MIXES + STRETCHES * rows;
        let layout = Self {
            rows,
            platforms,
            hole: platforms + 1,
            song: platforms + 2,
            tint: platforms + 3,
            dawn: platforms + 4,
        };
        assert!(layout.dawn < OWN, "too many worlds for `own`");
        layout
    }

    /// Puts the worlds between the borders, each mix a number a world.
    pub(super) fn tell_mixes<const N: usize>(
        &self,
        own: &mut [Vec4; OWN],
        mixes: &[[f32; N]; STRETCHES],
    ) {
        let rows = own[MIXES..self.platforms].chunks_mut(self.rows);
        for (row, mix) in rows.zip(mixes) {
            for (to, four) in row.iter_mut().zip(mix.chunks(FOUR)) {
                let mut full = [0.0; FOUR];
                full[..four.len()].copy_from_slice(four);
                *to = full.into();
            }
        }
    }
}

/// Where the weight of world `i` stands in `Weights`.
fn of(i: usize) -> String {
    format!("w[{}][{}]", i / FOUR, i % FOUR)
}

/// A function that adds up `term` of every world that is there, from `above` on.
fn sum(code: &mut String, head: &str, parts: &[Part], above: &str, term: &str) {
    let _ = writeln!(code, "{head} {{\n    var sum = vec3f(0.);");
    for (i, part) in parts.iter().enumerate() {
        let (w, call) = (of(i), format!("{}_{term}", part.name));
        let _ = writeln!(code, "    if {w} > {above} {{ sum += {call} * {w}; }}");
    }
    code.push_str("    return sum;\n}\n");
}

/// The measures and numbers the shader shares with Rust. Most have the same name in both; the
/// others show here what they come from.
/// `{:?}` writes the shortest digits that are this f32 again.
fn measures() -> String {
    let cup = carriage::CUP;
    let [sign_wide, sign_high] = platform::SIGN;
    let [near_lane, far_lane] = city::LANES;
    let mut code = format!(
        "const PERIOD = {PERIOD:?};
const WAY = {WAY:?};
const TURN = {TURN:?};
const HALFSPAN = {:?};
const WALL = {:?};
const CUP = vec3f({:?}, {:?}, {:?});
const COVER = {COVER}u;
const HALF = {:?};
const SIGN = vec2f({sign_wide:?}, {sign_high:?});
const STREET = {:?};
const STREET_REACH = {:?};
const LAMP_STEP = {:?};
const NEAR_LANE = {near_lane:?};
const FAR_LANE = {far_lane:?};
const CARS = {}.;
const CAR_SPEED = {:?};
const LANE_FASTER = {:?};
const JITTER = {:?};
const JITTER_STEP = {:?};
const LANE_SHIFT = {:?};
",
        SPAN / 2.0,
        carriage::WALL,
        cup.x,
        cup.y,
        cup.z,
        platform::HALF,
        city::STREET,
        city::STREET_REACH,
        city::LAMPS,
        city::CARS,
        city::CAR_SPEED,
        city::LANE_FASTER,
        city::JITTER,
        city::JITTER_STEP,
        city::LANE_SHIFT,
    );
    let [near_cape, far_cape] =
        coast::CAPES.map(|[place, reach, wide]| format!("vec3f({place:?}, {reach:?}, {wide:?})"));
    let _ = writeln!(
        code,
        "const COAST = {}u;
const CITY = {}u;
const SEA = {:?};
const SHORE = {:?};
const NEAR_CAPE = {near_cape};
const FAR_CAPE = {far_cape};
const VILLAGE = {:?};
const BAY = {:?};
const BAY_WIDE = {:?};
const SIGHT = {SIGHT:?};
const BLADE_HALF = {:?};
const BLADE_TAPER = {:?};",
        Kind::Coast as u32,
        Kind::City as u32,
        coast::SEA,
        coast::SHORE,
        coast::VILLAGE,
        coast::BAY,
        coast::BAY_WIDE,
        coast::BLADE_HALF,
        coast::BLADE_TAPER,
    );
    code.push_str(&looks());
    code
}

/// The numbers of the surfaces, as `LOOK_<NAME>`.
pub(super) fn looks() -> String {
    let mut code = String::new();
    for &look in Look::ALL {
        let name = format!("{look:?}").to_uppercase();
        let _ = writeln!(code, "const LOOK_{name} = {}u;", look as u32);
    }
    code
}

/// What `ride.wgsl` needs of the worlds: places in `own`, and calls into each.
fn written(parts: &[Part]) -> String {
    let layout = Layout::of(parts.len());
    let mut code = format!(
        "const WORLDS = {}u;
const ROWS = {}u;
alias Weights = array<vec4f, {}>;
const MIXES = {MIXES}u;
const PLATFORMS = {}u;
const HOLE_AT = {}u;
const SONG = {}u;
const TINT = {}u;
const DAWN = {}u;
",
        parts.len(),
        layout.rows,
        layout.rows,
        layout.platforms,
        layout.hole,
        layout.song,
        layout.tint,
        layout.dawn,
    );

    code.push_str("fn worlds_bend(world: u32, at: vec3f, c: Corner, x: f32, w: f32) -> vec3f {\n    switch world {\n");
    for (i, Part { name, .. }) in parts.iter().enumerate() {
        let _ = writeln!(
            code,
            "        case {i}u: {{ return {name}_bend(at, c, x, w); }}"
        );
    }
    code.push_str("        default: { return at; }\n    }\n}\n");

    let head = "fn worlds_sky(way: vec3f, w: Weights) -> vec3f";
    sum(&mut code, head, parts, SEEN, "sky(way)");
    let head = "fn worlds_glance(way: vec3f, w: Weights) -> vec3f";
    sum(&mut code, head, parts, SEEN, "glance(way)");
    let head = "fn worlds_spark(g: Grain, w: Weights) -> vec3f";
    sum(&mut code, head, parts, "0.", "spark(g)");

    code.push_str(
        "fn worlds_drift(spark_: Spark, g: Grain, w: Weights) -> Spark {\n    var s = spark_;\n",
    );
    for (i, Part { name, .. }) in parts.iter().enumerate() {
        let _ = writeln!(
            code,
            "    if {} > {MOST} {{ s = {name}_drift(s, g); }}",
            of(i)
        );
    }
    code.push_str("    return s;\n}\n");

    let wet = parts.iter().enumerate();
    let wet: Vec<String> = wet
        .map(|(i, p)| format!("{} * {}_wet", of(i), p.name))
        .collect();
    let _ = writeln!(
        code,
        "fn worlds_wet(w: Weights) -> f32 {{ return {}; }}",
        wet.join(" + ")
    );
    let most = (0..parts.len()).map(of);
    let most = most.fold("0.".into(), |most: String, w| format!("max({most}, {w})"));
    let _ = writeln!(
        code,
        "fn worlds_most(w: Weights) -> f32 {{ return {most}; }}"
    );
    code
}

/// The ride's whole WGSL with the worlds of `parts`, numbered in their order.
pub(super) fn source(parts: &[Part]) -> String {
    let worlds = parts.iter().map(|part| part.code);
    let files: Vec<&str> = SHARED.into_iter().chain(worlds).collect();
    format!("{}\n{}{}", files.join("\n"), measures(), written(parts))
}

#[cfg(test)]
#[path = "shader_test.rs"]
mod tests;
