// Clouds, smoke, fire and ink (`pass/cloud.rs`). Comes after `cloud_kit.wgsl` and a scene's
// `cloud`.
//
//   knead ──► tufts: noise, once
//   bake  ──► light: a grid per box, once a frame for all eyes: what arrives there from sun,
//             lamps and sky, shadowed by things and by the stuff itself
//   march ──► veil + reach: half as many pixels, along each ray through the boxes
//   lay   ──► onto the scene's picture, full size, edges kept by the distance:
//             picture = veil.rgb + picture * veil.a

@group(2) @binding(3) var bake_: texture_storage_3d<rgba16float, write>;
@group(2) @binding(4) var baked: texture_3d<f32>;
@group(2) @binding(5) var knead_: texture_storage_3d<rgba8unorm, write>;
@group(2) @binding(6) var depths: texture_depth_multisampled_2d;
@group(2) @binding(6) var depth_one: texture_depth_2d;
@group(2) @binding(7) var veil_: texture_2d<f32>;
// x: how far the veil's ray went in the boxes, y: the mean distance of its stuff (0: none).
@group(2) @binding(8) var reach_: texture_2d<f32>;

const MOST_BOXES = 8u;
// Nothing more comes through.
const SHUT = .004;
// Metres a ray to a light is followed at most.
const LONGEST = 40.;
const SUN_STEPS = 10u;
const LAMP_STEPS = 5u;
const SKY_STEPS = 3u;
// A lamp weaker than this at a point is not followed to it.
const FAINT = .002;

fn boxes() -> u32 { return min(clouds.count, MOST_BOXES); }

// ---- noise, once ------------------------------------------------------------------------

fn mixed_up(n: u32) -> u32 {
    var x = n * 747796405u + 2891336453u;
    x = ((x >> ((x >> 28u) + 4u)) ^ x) * 277803737u;
    return (x >> 22u) ^ x;
}
// Three chances 0..1 of the cell `i`, the same every `period` cells.
fn chance(i: vec3i, period: i32, seed: u32) -> vec3f {
    let w = vec3u((i % period + period) % period);
    let h = mixed_up(mixed_up(mixed_up(w.x + seed * 1009u) + w.y) + w.z);
    return vec3f(vec3u(h, mixed_up(h), mixed_up(h + 1u)) >> vec3u(8u)) / 16777216.;
}
fn smoothed(p: vec3f, period: i32, seed: u32) -> f32 {
    let i = vec3i(floor(p));
    var f = fract(p);
    f = f * f * (3. - 2. * f);
    var sum = 0.;
    for (var k = 0u; k < 8u; k++) {
        let o = vec3u(k & 1u, (k >> 1u) & 1u, k >> 2u);
        let w = select(1. - f, f, o == vec3u(1u));
        sum += chance(i + vec3i(o), period, seed).x * w.x * w.y * w.z;
    }
    return sum;
}
fn octaves(uvw: vec3f, seed: u32) -> f32 {
    var sum = 0.;
    var share = .5333;
    var period = 4;
    for (var k = 0u; k < 4u; k++) {
        sum += share * smoothed(uvw * f32(period), period, seed + k);
        share *= .5;
        period *= 2;
    }
    // Spread out again: sums gather around the middle.
    return saturate((sum - .5) * 1.7 + .5);
}
// 1 at a cell's point, 0 a cell away: round lumps.
fn cells(uvw: vec3f, period: i32) -> f32 {
    let p = uvw * f32(period);
    let i = vec3i(floor(p));
    let f = fract(p);
    var near = 1.;
    for (var k = 0; k < 27; k++) {
        let o = vec3i(k % 3, (k / 3) % 3, k / 9) - 1;
        let d = vec3f(o) + chance(i + o, period, 77u) - f;
        near = min(near, dot(d, d));
    }
    return 1. - sqrt(near);
}

@compute @workgroup_size(4, 4, 4) fn knead(@builtin(global_invocation_id) id: vec3u) {
    let uvw = (vec3f(id) + .5) / vec3f(textureDimensions(knead_));
    let round_ = saturate(cells(uvw, 4) * .62 + cells(uvw, 8) * .26 + cells(uvw, 16) * .12);
    let soft = octaves(uvw, 1u);
    let lumps = saturate((soft - .5) * .8 + (round_ - .45) * 1.1 + .5);
    textureStore(knead_, id, vec4f(lumps, round_, octaves(uvw, 11u), octaves(uvw, 23u)));
}

// ---- the stuff ----------------------------------------------------------------------------

// Not infinite and a number, by its bits: a comparison might be reasoned away.
fn finite(v: vec3f) -> vec3<bool> {
    return (bitcast<vec3u>(v) & vec3u(0x7f800000u)) != vec3u(0x7f800000u);
}
// What the scene says, without nonsense.
fn puff(c: u32, at: vec3f) -> Puff {
    let p = cloud(c, at);
    let dense = select(0., p.dense, finite(vec3f(p.dense)).x);
    let colour = select(vec3f(0.), p.colour, finite(p.colour));
    let glow = select(vec3f(0.), p.glow, finite(p.glow));
    return Puff(clamp(dense, 0., 1000.), saturate(colour), clamp(glow, vec3f(0.), vec3f(200.)));
}

// From where to where the ray from `start` is within box `c`; nowhere when y <= x.
fn slab(c: u32, start: vec3f, way: vec3f) -> vec2f {
    let b = clouds.body[min(c, MOST_BOXES - 1u)];
    let w = select(way, vec3f(1e-6), abs(way) < vec3f(1e-6));
    let near = (b.at - b.half - start) / w;
    let far = (b.at + b.half - start) / w;
    let low = min(near, far);
    let high = max(near, far);
    return vec2f(max(max(low.x, low.y), max(low.z, 0.)), min(min(high.x, high.y), high.z));
}

fn held_in(c: u32, at: vec3f) -> bool { return all(abs(inside(c, at)) <= vec3f(1.)); }

// Density at `at`, of all boxes there.
fn thick(at: vec3f) -> f32 {
    var sum = 0.;
    for (var c = 0u; c < boxes(); c++) {
        if held_in(c, at) { sum += puff(c, at).dense; }
    }
    return sum;
}

// ---- light, once a frame ------------------------------------------------------------------

// How far from `at` towards `way` the last box ends.
fn leaves(at: vec3f, way: vec3f) -> f32 {
    var far = 0.;
    for (var c = 0u; c < boxes(); c++) {
        let s = slab(c, at, way);
        if s.y > s.x { far = max(far, s.y); }
    }
    return min(far, LONGEST);
}

// Optical depth over `long` metres from `at`, in steps that grow with the distance.
fn depth_to(at: vec3f, way: vec3f, long: f32, steps: u32) -> f32 {
    var sum = 0.;
    var start = 0.;
    for (var k = 1u; k <= steps; k++) {
        let share = f32(k) / f32(steps);
        let to = long * share * (.3 + .7 * share);
        sum += thick(at + way * mix(start, to, .5)) * (to - start);
        start = to;
    }
    return sum;
}

// One look into a shadow map: 1 where nothing is in the way.
fn open_to(layer: u32, map: mat4x4f, at: vec3f) -> f32 {
    let q = map * vec4f(at, 1.);
    if q.w <= 0. { return 1.; }
    let p = q.xyz / q.w;
    let uv = p.xy * vec2f(.5, -.5) + .5;
    if any(uv < vec2f(0.)) || any(uv > vec2f(1.)) || p.z > 1. { return 1.; }
    return textureSampleCompareLevel(shade, shader_, uv, layer, p.z);
}

// How much more (or less) than evenly goes on at an angle of cosine `c` to the light:
// mostly forwards, so what stands against the light has a bright rim.
fn lobe(c: f32, g: f32) -> f32 {
    return (1. - g * g) / pow(max(1. + g * g - 2. * g * c, 1e-3), 1.5);
}
fn phase(c: f32) -> f32 { return mix(lobe(c, .65), lobe(c, -.2), .35); }

// Light scattered many times gets deeper in than light scattered once.
fn through(depth: f32, c: f32) -> f32 {
    return phase(c) * exp(-depth) + .35 * exp(-depth * .2);
}

fn lamp_light(at: vec3f, view: vec3f) -> vec3f {
    var sum = vec3f(0.);
    for (var i = 0u; i < min(frame.lamps, LAMPS); i++) {
        let l = lamplist[i];
        var to = l.at - at;
        if dot(to, to) < 1e-6 { to = vec3f(0., 1e-3, 0.); }
        let much = arrives(l, to);
        if much * max(l.colour.r, max(l.colour.g, l.colour.b)) < FAINT { continue; }
        var open = 1.;
        if l.map.x >= 1. {
            let map = min(u32(l.map.x), SPOTS);
            open = open_to(map, frame.spotmap[map - 1u], at);
        }
        if open <= 0. { continue; }
        let far = length(to);
        let way = to / far;
        let depth = depth_to(at, way, min(far, leaves(at, way)), LAMP_STEPS);
        sum += l.colour * much * open * through(depth, dot(view, way)) / PI;
    }
    return sum;
}

// What arrives at `at` and goes on to the eye (per colour of the stuff), and in w how much
// of the sun gets there through the stuff.
fn arriving(at: vec3f) -> vec4f {
    let view = normalize(at - frame.at + vec3f(1e-6));
    var sum = lamp_light(at, view);
    var sun_left = 1.;
    if any(frame.sunlight > vec3f(0.)) {
        let depth = depth_to(at, frame.sun, leaves(at, frame.sun), SUN_STEPS);
        sun_left = exp(-depth);
        sum += frame.sunlight * open_to(0u, frame.sunmap, at) * through(depth, dot(view, frame.sun)) / PI;
    }
    let up = exp(-.5 * depth_to(at, vec3f(0., 1., 0.), leaves(at, vec3f(0., 1., 0.)), SKY_STEPS));
    sum += mix(frame.ground, frame.skylight, up) * (.4 + .6 * up);
    return vec4f(min(sum, vec3f(200.)), sun_left);
}

// The grids lie behind each other in the atlas.
@compute @workgroup_size(4, 4, 4) fn bake(@builtin(global_invocation_id) id: vec3u) {
    for (var c = 0u; c < boxes(); c++) {
        let b = clouds.body[c];
        if id.z < b.off || id.z >= b.off + b.grid.z { continue; }
        let cell = vec3u(id.xy, id.z - b.off);
        if any(cell >= b.grid) { return; }
        let q = (vec3f(cell) + .5) / vec3f(b.grid) * 2. - 1.;
        textureStore(bake_, id, arriving(b.at + q * b.half));
        return;
    }
}

// The baked light of box `c` at `at`.
fn shone(c: u32, at: vec3f) -> vec4f {
    let b = clouds.body[min(c, MOST_BOXES - 1u)];
    let grid = vec3f(b.grid);
    let q = clamp((inside(c, at) * .5 + .5) * grid, vec3f(.5), grid - .5) + vec3f(0., 0., f32(b.off));
    return textureSampleLevel(baked, smooth_, q / vec3f(textureDimensions(baked)), 0.);
}

// ---- along the rays ------------------------------------------------------------------------

struct Sheet { @builtin(position) screen: vec4f }

@vertex fn lid(@builtin(vertex_index) i: u32) -> Sheet {
    let xy = vec2f(f32((i << 1u) & 2u), f32(i & 2u));
    return Sheet(vec4f(xy * 2. - 1., 0., 1.));
}

// Where the depth `z` at pixel `px` of `size` lies: direction and metres from the eye.
struct Spot { way: vec3f, far: f32 }

fn spot(px: vec2i, size: vec2i, z: f32) -> Spot {
    let uv = (vec2f(px) + .5) / vec2f(size);
    let q = frame.back * vec4f(uv.x * 2. - 1., 1. - uv.y * 2., z, 1.);
    let to = q.xyz / q.w - frame.at;
    let far = max(length(to), 1e-4);
    return Spot(to / far, min(far, FAR));
}

var<private> spans: array<vec2f, 8>;

// Sets `spans` to where the ray is within each box before `end`; x, y: from the first to
// the last of them, z: their lengths added.
fn crossed(way: vec3f, end: f32) -> vec3f {
    var near = NONE;
    var far = 0.;
    var sum = 0.;
    for (var c = 0u; c < MOST_BOXES; c++) {
        var s = vec2f(0.);
        if c < boxes() { s = slab(c, frame.at, way); }
        s.y = min(s.y, end);
        spans[c] = s;
        if s.y <= s.x { continue; }
        near = min(near, s.x);
        far = max(far, s.y);
        sum += s.y - s.x;
    }
    return vec3f(near, far, sum);
}

struct Step { dense: f32, scattered: vec3f, glow: vec3f, found: bool, next: f32 }

// The stuff at `t` on the ray, of the boxes there; `next`: where one begins after it.
fn sampled(way: vec3f, t: f32, end: f32) -> Step {
    var o = Step(0., vec3f(0.), vec3f(0.), false, end);
    let at = frame.at + way * t;
    for (var c = 0u; c < boxes(); c++) {
        let s = spans[c];
        if s.y <= s.x || t >= s.y { continue; }
        if t < s.x {
            o.next = min(o.next, s.x);
            continue;
        }
        o.found = true;
        let p = puff(c, at);
        o.glow += p.glow;
        if p.dense <= 0. { continue; }
        o.dense += p.dense;
        // Soot and ink send nothing on: no light to look up.
        if all(p.colour <= vec3f(0.)) { continue; }
        o.scattered += p.colour * p.dense * shone(c, at).rgb;
    }
    return o;
}

struct Marched { @location(0) veil: vec4f, @location(1) reach: vec2f }

// From `hull.x` to `hull.y`; `jitter` 0..1: where in its piece each step looks.
fn walk(way: vec3f, hull: vec3f, jitter: f32) -> Marched {
    let steps = max(clouds.steps, 1u);
    let long = max(hull.z / f32(steps), 1e-4);
    var start = hull.x;
    var left = 1.;
    var sum = vec3f(0.);
    var mean = 0.;
    var weight = 0.;
    for (var i = 0u; i < min(steps, 256u) + 2u * MOST_BOXES; i++) {
        if start >= hull.y - 1e-4 || left < SHUT { break; }
        let piece = min(long, hull.y - start);
        let t = start + piece * jitter;
        let s = sampled(way, t, hull.y);
        // Empty air is jumped over.
        if !s.found && s.next < hull.y {
            start = s.next;
            continue;
        }
        start += piece;

        let pass_ = exp(-s.dense * piece);
        if s.dense > 1e-6 { sum += left * s.scattered / s.dense * (1. - pass_); }
        sum += left * s.glow * piece;
        let w = left * (1. - pass_ + dot(s.glow, vec3f(.3)) * piece);
        mean += w * t;
        weight += w;
        left *= pass_;
    }
    if left < SHUT { left = 0.; }

    var middle = 0.;
    if weight > 1e-6 {
        middle = mean / weight;
        // The air before it, as before any thing.
        let at = frame.at + way * middle;
        sum = max(fogged(sum, at) - fogged(vec3f(0.), at) * left, vec3f(0.));
    }
    return Marched(vec4f(min(sum, vec3f(200.)), left), vec2f(hull.y, middle));
}

// Of the four pixels under `half_`, the nearest or the farthest in turn, so that both sides
// of an edge are marched.
fn marched(half_: vec2i, size: vec2i, z: vec4f) -> Marched {
    var far_one = ((half_.x + half_.y) & 1) == 0;
    var best = 0;
    for (var k = 1; k < 4; k++) {
        if select(z[k] < z[best], z[k] > z[best], far_one) { best = k; }
    }
    let px = min(half_ * 2 + vec2i(best & 1, best >> 1), size - 1);
    let end = spot(px, size, z[best]);
    let hull = crossed(end.way, end.far);
    if hull.z <= 0. { return Marched(vec4f(0., 0., 0., 1.), vec2f(end.far, 0.)); }
    // Four places in turn: `lay` takes them evenly, so they average and nothing crawls.
    var turns = array<f32, 4>(.125, .625, .875, .375);
    return walk(end.way, hull, turns[(half_.x & 1) + (half_.y & 1) * 2]);
}

fn under(half_: vec2i, size: vec2i, k: i32) -> vec2i {
    return min(half_ * 2 + vec2i(k & 1, k >> 1), size - 1);
}

@fragment fn march_many(s: Sheet) -> Marched {
    let half_ = vec2i(s.screen.xy);
    let size = vec2i(textureDimensions(depths));
    var z: vec4f;
    for (var k = 0; k < 4; k++) { z[k] = textureLoad(depths, under(half_, size, k), 0); }
    return marched(half_, size, z);
}
@fragment fn march_one(s: Sheet) -> Marched {
    let half_ = vec2i(s.screen.xy);
    let size = vec2i(textureDimensions(depth_one));
    var z: vec4f;
    for (var k = 0; k < 4; k++) { z[k] = textureLoad(depth_one, under(half_, size, k), 0); }
    return marched(half_, size, z);
}

// ---- onto the picture -----------------------------------------------------------------------

// The veil at the full pixel `at`, of the marched ones nearby that went as far: `far`.
fn fetched(at: vec2f, far: f32) -> vec4f {
    let size = vec2i(textureDimensions(veil_));
    let p = at * .5 - .5;
    let c = vec2i(floor(p + .5));
    let f = p - vec2f(c);
    var sum = vec4f(0.);
    var weight = 0.;
    for (var k = 0; k < 9; k++) {
        let o = vec2i(k % 3, k / 3) - 1;
        // Even and odd ones count the same: the four places of `marched` average out.
        let wx = select(.5 + f32(o.x) * f.x, 1., o.x == 0);
        let wy = select(.5 + f32(o.y) * f.y, 1., o.y == 0);
        let q = clamp(c + o, vec2i(0), size - 1);
        let off = abs(textureLoad(reach_, q, 0).x - far) / max(far, .1);
        let w = wx * wy * (exp(-off * off * 200.) + 1e-4 / (1. + off * 50.));
        sum += textureLoad(veil_, q, 0) * w;
        weight += w;
    }
    return sum / max(weight, 1e-9);
}

// Share of a surface's light that is sun, roughly.
fn sunshare() -> f32 {
    let lum = vec3f(.2126, .7152, .0722);
    let sun = dot(frame.sunlight, lum) * saturate(frame.sun.y) / PI;
    return sun / max(sun + dot(frame.skylight, lum), 1e-5);
}

// How much the stuff overhead darkens a surface at `at`.
fn overcast(at: vec3f) -> f32 {
    let share = sunshare();
    if share <= 0. { return 1.; }
    var near = NONE;
    var first_ = 0u;
    for (var c = 0u; c < boxes(); c++) {
        let s = slab(c, at, frame.sun);
        if s.y > s.x && s.x < near {
            near = s.x;
            first_ = c;
        }
    }
    if near == NONE { return 1.; }
    return 1. - share * (1. - shone(first_, at + frame.sun * (near + .01)).w);
}

// The veil before a surface (or the sky) at depth `z`.
fn veiled(px: vec2i, size: vec2i, at: vec2f, z: f32) -> vec4f {
    let end = spot(px, size, z);
    let hull = crossed(end.way, end.far);
    var v = vec4f(0., 0., 0., 1.);
    if hull.z > 0. { v = fetched(at, hull.y); }
    if z < 1. { v.a *= overcast(frame.at + end.way * end.far); }
    return v;
}

// `z`: the pixel's samples. At an edge both sides are looked up and mixed by their share.
fn laid(px: vec2i, size: vec2i, at: vec2f, z: vec4f) -> vec4f {
    let low = min(min(z.x, z.y), min(z.z, z.w));
    let high = max(max(z.x, z.y), max(z.z, z.w));
    let near = veiled(px, size, at, low);
    // Alike in metres: one surface.
    if spot(px, size, high).far <= spot(px, size, low).far * 1.02 { return near; }
    let share = dot(select(vec4f(0.), vec4f(.25), z - low < high - z), vec4f(1.));
    return mix(veiled(px, size, at, high), near, share);
}

@fragment fn lay_many(s: Sheet) -> @location(0) vec4f {
    let px = vec2i(s.screen.xy);
    var z: vec4f;
    for (var k = 0; k < 4; k++) { z[k] = textureLoad(depths, px, k); }
    return laid(px, vec2i(textureDimensions(depths)), s.screen.xy, z);
}
@fragment fn lay_one(s: Sheet) -> @location(0) vec4f {
    let px = vec2i(s.screen.xy);
    let z = vec4f(textureLoad(depth_one, px, 0));
    return laid(px, vec2i(textureDimensions(depth_one)), s.screen.xy, z);
}
