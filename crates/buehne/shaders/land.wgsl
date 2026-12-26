// A scene's land (`Scene::land`, `pass/land.rs`): the ground, drawn fine near the eye and
// coarse far off, and what grows on it (`plant.wgsl`). A scene with land has:
//
//   fn ground(s: Soil) -> Stuff     what the ground is made of at a place
//   fn wind() -> Gale               how the wind goes
//   fn plant_glow(k: u32, at: vec3f, tip: f32, seed: f32) -> vec3f
//                                   what plants of kind `k` shine by themselves; `tip`:
//                                   0 at the foot, 1 at the end of a blade or branch
//
// All see `frame`. The wind's clock and way are the scene's own, so they stand in a pause.

// A place on the ground. `slope`: 0 level, 1 a wall; `hollow`: -1 on a ridge, 1 in a dip,
// where water gathers; `cover`: share taken by trees, also beyond where they are drawn;
// `far`: metres from the eye.
struct Soil { at: vec3f, normal: vec3f, slope: f32, hollow: f32, cover: f32, far: f32 }

// `way`: where the wind blows along x and z, one long. `travel`: metres the gusts have run.
// `gust`: how hard they push, 0..1. `shiver`: how much leaves tremble, 0..1. `clock`:
// seconds, for swaying and trembling.
struct Gale { way: vec2f, travel: f32, gust: f32, shiver: f32, clock: f32 }

// As `pass/land.rs`.
struct Grounds {
    // Between the eyes: what is fine and what is coarse is judged from here.
    head: vec3f,
    // Metres up to which the finest ground is drawn; twice as far for each coarser level.
    r0: f32,
    sun_about: vec3f,
    sun_reach: f32,
    half: f32,
    cell: f32,
    side: f32,
    levels: f32,
    base: f32,
    samples: u32,
    pad: vec2f,
}
@group(2) @binding(11) var<uniform> land: Grounds;
@group(2) @binding(12) var height_: texture_2d<f32>;
// rg: the normal's x and z, b: hollow, a: cover.
@group(2) @binding(13) var lie_: texture_2d<f32>;

// Quads to a side of a node, as `land.rs`.
const NODE = 16u;
// Beyond this, ground is drawn nearer than it is, along the same rays: the depth buffer
// ends at `FAR`.
const NEARBY = 450.;

fn elevation(p: vec2i) -> f32 {
    let last = vec2i(i32(land.side) - 1);
    return textureLoad(height_, clamp(p, vec2i(0), last), 0).r;
}

// The height of the mesh of level `l` at `xz`: as `Land::height`, every 2^l samples.
fn meshed(l: u32, xz: vec2f) -> f32 {
    let step = 1i << min(l, 12u);
    let last = (land.side - 1.) / f32(step);
    let p = clamp((xz + land.half) / (land.cell * f32(step)), vec2f(0.), vec2f(last));
    let c = min(floor(p), vec2f(last - 1.));
    let f = p - c;
    let i = vec2i(c) * step;
    let a = elevation(i);
    let d = elevation(i + vec2i(step));
    if f.x >= f.y {
        let b = elevation(i + vec2i(step, 0));
        return a + (b - a) * f.x + (d - b) * f.y;
    }
    let b = elevation(i + vec2i(0, step));
    return a + (d - b) * f.x + (b - a) * f.y;
}

// How far a vertex of level `l`, `d` metres away, has become one of the next coarser level.
fn morphed(l: u32, d: f32) -> f32 {
    if f32(l) >= land.levels { return 0.; }
    let r = land.r0 * exp2(f32(l));
    return saturate((d - .7 * r) / (.25 * r));
}

// The height of the ground as it is drawn at `xz`: where plants stand.
fn standing(xz: vec2f) -> f32 {
    let d = distance(xz, land.head.xz);
    var l = u32(land.base);
    for (var i = 0u; i < 8u; i++) {
        if d < land.r0 * exp2(f32(l)) || f32(l) >= land.levels { break; }
        l += 1u;
    }
    let m = morphed(l, d);
    let fine = meshed(l, xz);
    if m <= 0. { return fine; }
    return mix(fine, meshed(l + 1u, xz), m);
}

fn squeeze(d: f32) -> f32 {
    if d <= NEARBY { return d; }
    return min(NEARBY * (1. + .3 * log(d / NEARBY)), FAR - 10.);
}

// Where `at` lies in the picture.
fn placed(at: vec3f) -> vec4f {
    let way = at - frame.at;
    let d = length(way);
    if d <= NEARBY { return frame.see * vec4f(at, 1.); }
    return frame.see * vec4f(frame.at + way * (squeeze(d) / d), 1.);
}

// How much of the sun the land itself lets through to `at`: a march towards it over the map.
fn horizon(at: vec3f, steps: u32, grow: f32) -> f32 {
    let flat_ = length(frame.sun.xz);
    if flat_ < 1e-3 || frame.sun.y > .9 || all(frame.sunlight <= vec3f(0.)) { return 1.; }
    let way = frame.sun.xz / flat_;
    let rise = frame.sun.y / flat_;
    var t = land.cell * 2.;
    var open = 1.;
    for (var i = 0u; i < min(steps, 24u); i++) {
        let p = (at.xz + way * t + land.half) / land.cell;
        let over = at.y + rise * t - elevation(vec2i(p + .5));
        open = min(open, saturate(1. + over / (t * .04 + .5)));
        t *= grow;
    }
    return open;
}

// ---- the ground ----------------------------------------------------------------------------

struct Hill {
    @builtin(position) screen: vec4f,
    @location(0) at: vec3f,
    @location(1) open: f32,
}

// A node's corner `v` of 17 by 17. `node`: its first corner (x, z) and its level.
fn corner_at(v: u32, node: vec4f) -> vec3f {
    let l = u32(node.z);
    let cell = land.cell * exp2(f32(l));
    var g = vec2f(f32(v % (NODE + 1u)), f32(v / (NODE + 1u)));
    let m = morphed(l, distance(node.xy + g * cell, land.head.xz));
    // Every other corner slides onto its neighbour: at 1 the node is one level coarser.
    g -= fract(g * .5) * 2. * m;
    let xz = node.xy + g * cell;
    return vec3f(xz.x, meshed(l, xz), xz.y);
}

@vertex fn land_stand(@builtin(vertex_index) v: u32, @location(0) node: vec4f) -> Hill {
    let at = corner_at(v, node);
    return Hill(placed(at), at, horizon(at + vec3f(0., .5, 0.), 14u, 1.45));
}

// The ground's own light: as `lighted`, with the land's shadow and that of far woods.
fn earthlit(stuff: Stuff, h: Hill, own: vec3f, cover: f32) -> vec3f {
    let s = steadied(stuff, own);
    let v = normalize(frame.at - h.at);
    let n = normalize(s.normal);
    let turn = dither(h.screen.xy);
    var sum = s.glow;
    let wet = dapple(h.at);
    // Beyond the sun's map, trees darken the ground they stand on as a whole.
    let off = distance(h.at.xz, land.sun_about.xz) / max(land.sun_reach, 1.);
    let woods = 1. - .6 * cover * smoothstep(.7, 1., off);
    if dot(n, frame.sun) > 0. && any(frame.sunlight > vec3f(0.)) && h.open > 0. {
        let lift = h.at + own * (.02 + .0015 * frame.sunreach);
        let sun = sunlit(lift, turn, .12, sunslope(own)) * h.open * woods;
        sum += shine(s, n, v, frame.sun) * frame.sunlight * sun * wet;
    }
    for (var i = 0u; i < min(frame.lamps, LAMPS); i++) {
        if !reaches(i, h.at) { continue; }
        let l = lamplist[i];
        let to = l.at - h.at;
        let much = arrives(l, to);
        if much > 1e-4 {
            sum += shine(s, n, v, normalize(to + vec3f(1e-6))) * l.colour * much * lamplit(l, h.at + n * .04, turn) * wet;
        }
    }
    let f0 = mix(vec3f(.04), s.colour, s.metal);
    let round_ = mix(frame.ground, frame.skylight, n.y * .5 + .5) * (1. - .35 * cover);
    let f = f0 + (max(vec3f(1. - s.rough), f0) - f0) * pow(1. - saturate(dot(n, v)), 5.);
    var mirror = round_;
    if s.rough < .85 { mirror = mix(glance(reflect(-v, n)), round_, s.rough); }
    return sum + s.colour * (1. - s.metal) * round_ + f * mirror * (1. - s.rough * .55);
}

@fragment fn land_paint(h: Hill) -> @location(0) vec4f {
    let edge = .5 / land.side;
    let uv = ((h.at.xz + land.half) / land.cell + .5) / land.side;
    let lie = textureSample(lie_, smooth_, clamp(uv, vec2f(edge), vec2f(1. - edge)));
    let xz = lie.rg * 2. - 1.;
    let n = vec3f(xz.x, sqrt(max(1. - dot(xz, xz), 1e-4)), xz.y);
    let far = distance(h.at, frame.at);
    let soil = Soil(h.at, n, 1. - n.y, lie.b * 2. - 1., lie.a, far);
    let colour = earthlit(ground(soil), h, n, lie.a);
    return vec4f(min(fogged(colour, h.at), vec3f(200.)), squeeze(far));
}

@vertex fn land_throw(@builtin(vertex_index) v: u32, @location(0) node: vec4f) -> @builtin(position) vec4f {
    return light.see * vec4f(corner_at(v, node), 1.);
}
