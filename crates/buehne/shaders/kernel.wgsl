// What all passes share: the frame's numbers, noise, sound, and which light arrives where.
// Buffers are not guarded by the driver (see `gpu.rs`): bound every index by hand.

const PI = 3.14159265;
const FAR = 900.0;
const LAMPS = 24u;
const SPOTS = 4u;
const NONE = 1e9;
const IDS = 4096u;

struct Lamp { at: vec3f, reach: f32, colour: vec3f, spread: f32, way: vec3f, halo: f32, map: vec4f }

struct Frame {
    see: mat4x4f,
    back: mat4x4f,
    sunmap: mat4x4f,
    // The coarse map of far shadows and its radius; 0: none.
    farmap: mat4x4f,
    spotmap: array<mat4x4f, SPOTS>,
    at: vec3f, time: f32,
    sun: vec3f, beams: f32,
    sunlight: vec3f, sunreach: f32,
    skylight: vec3f, lamps: u32,
    ground: vec3f, airsteps: u32,
    fog: vec3f, density: f32,
    size: vec4f,
    // low, mid, high, level
    sound: vec4f,
    // beat, phase, count, swell
    beat: vec4f,
    // fog height, exposure, bloom, where the trace begins
    more: vec4f,
    // onset low, mid, high (a hit: 1, then fading); drop (bass back after a build or silence)
    hits: vec4f,
    // calm (quiet part), build (climbing), bright (lows 0, highs 1), rough (tone 0, noise 1)
    course: vec4f,
    // the song's energy, warmth (valence), tempo; .5 when unknown. w: 1 in a picture that water
    // mirrors, else 0 (`Look`)
    mood: vec4f,
    // Sheets of water that are not there, one bit each (`Setting::dry`).
    dry: u32,
    // Metres of `farmap`'s radius.
    farreach: f32,
    bands: array<vec4f, 8>,
    own: array<vec4f, 32>,
}

@group(0) @binding(0) var<uniform> frame: Frame;
@group(0) @binding(1) var<uniform> lamplist: array<Lamp, LAMPS>;
@group(0) @binding(2) var smooth_: sampler;
@group(0) @binding(3) var trace_: texture_2d<f32>;
@group(0) @binding(4) var covers: texture_2d_array<f32>;
@group(0) @binding(5) var closeups: texture_2d_array<f32>;
@group(0) @binding(6) var letters: texture_2d_array<f32>;
@group(0) @binding(7) var<uniform> album: array<vec4f, IDS>;
@group(0) @binding(8) var sharp_: sampler;
@group(0) @binding(9) var grains: texture_2d_array<f32>;
@group(0) @binding(10) var tiled_: sampler;
@group(1) @binding(0) var shade: texture_depth_2d_array;
@group(1) @binding(1) var shader_: sampler_comparison;

// ---- noise ------------------------------------------------------------------------------

fn hash1(n: f32) -> f32 { return fract(sin(n * 127.1 + 3.7) * 43758.5453); }
fn hash3(p: vec3f) -> f32 {
    var q = fract(p * vec3f(.1031, .1030, .0973));
    q += dot(q, q.yxz + 33.33);
    return fract((q.x + q.y) * q.z);
}
fn noise(p: vec3f) -> f32 { return cell_noise(floor(p), floor(p) + vec3f(1, 0, 0), fract(p)); }
// Noise at `share` of the way through the cell between corner `i` and its neighbour `j` in x.
fn cell_noise(i: vec3f, j: vec3f, share: vec3f) -> f32 {
    let f = share * share * (3. - 2. * share);
    let a = mix(hash3(i), hash3(j), f.x);
    let b = mix(hash3(i + vec3f(0, 1, 0)), hash3(j + vec3f(0, 1, 0)), f.x);
    let c = mix(hash3(i + vec3f(0, 0, 1)), hash3(j + vec3f(0, 0, 1)), f.x);
    let d = mix(hash3(i + vec3f(0, 1, 1)), hash3(j + vec3f(0, 1, 1)), f.x);
    return mix(mix(a, b, f.y), mix(c, d, f.y), f.z);
}
// How `cell_noise` climbs at `share`, per cell along each axis: all three from the same eight
// corners, where asking the noise around the place would take four times as many.
fn cell_slope(i: vec3f, j: vec3f, share: vec3f) -> vec3f {
    let f = share * share * (3. - 2. * share);
    let climb = 6. * share * (1. - share);
    // x: at the lower corner of an edge along x, y: how much higher its other end is.
    let a = edge_of(i, j, vec3f(0.));
    let b = edge_of(i, j, vec3f(0, 1, 0));
    let c = edge_of(i, j, vec3f(0, 0, 1));
    let d = edge_of(i, j, vec3f(0, 1, 1));
    let ab = mix(a, b, f.y);
    let cd = mix(c, d, f.y);
    let low = b - a;
    let high = d - c;
    let up = mix(low.x + low.y * f.x, high.x + high.y * f.x, f.z);
    let deep = (cd.x + cd.y * f.x) - (ab.x + ab.y * f.x);
    return climb * vec3f(mix(ab.y, cd.y, f.z), up, deep);
}
fn edge_of(i: vec3f, j: vec3f, at: vec3f) -> vec2f {
    let low = hash3(i + at);
    return vec2f(low, hash3(j + at) - low);
}
fn fbm(p: vec3f) -> f32 {
    return .5 * noise(p) + .27 * noise(p * 2.1) + .14 * noise(p * 4.3) + .07 * noise(p * 8.7);
}
// Even over the screen, different in every pixel: hides the steps of a coarse sum.
fn dither(p: vec2f) -> f32 { return fract(52.9829189 * fract(dot(p, vec2f(.06711056, .00583715)))); }

// ---- grain ------------------------------------------------------------------------------

// What map `layer` (`Scene::grains`) says at `uv`, whose change from pixel to pixel is `dx`
// and `dy`. xy: how the normal leans, to the right and up; z: tone; w: how open it lies.
fn grained(layer: u32, uv: vec2f, dx: vec2f, dy: vec2f) -> vec4f {
    let g = textureSampleGrad(grains, tiled_, uv, layer, dx, dy);
    return vec4f(g.xy * 2. - 1.00392, g.zw);
}

// ---- sound ------------------------------------------------------------------------------

// Band `share` (0 lows, 1 highs) as heard `ago` seconds before now, up to four.
fn heard(share: f32, ago: f32) -> f32 {
    let row = fract(frame.more.w - clamp(ago, 0., 4.1) * 30. / 128.);
    return textureSampleLevel(trace_, smooth_, vec2f((clamp(share, 0., 1.) * 31. + .5) / 32., row), 0.).r;
}

// ---- pictures ---------------------------------------------------------------------------
// Call these before a shader's ways part by what differs within a triangle: they read how
// `uv` changes from pixel to pixel. `uv`: (0, 0) top left, (1, 1) bottom right.

// Side of the small copy, and how far a distance field reaches; as in `picture.rs`.
const SMALL = 128.;
const SPREAD = 16.;

// Where picture `id` lies (`pass/album.rs`); x = 0 while it is not there.
fn held(id: u32) -> vec4f {
    return select(vec4f(0.), album[min(id, IDS - 1u)], id < IDS);
}

// A colour picture's colour, a 1; all 0 while there is none under `id`.
fn picture(id: u32, uv: vec2f) -> vec4f {
    let dx = dpdx(uv);
    let dy = dpdy(uv);
    let h = held(id);
    if h.x <= 0. { return vec4f(0.); }
    let at = clamp(uv, vec2f(0.), vec2f(1.));
    // The fine copy takes over where the small one would be magnified.
    let far = min(length(dx), length(dy)) * SMALL;
    let near = select(0., 1. - smoothstep(.8, 1.2, far), h.y > 0.);
    var colour = vec3f(0.);
    if near < 1. {
        let layer = i32(h.x) - 1;
        colour = textureSampleGrad(covers, sharp_, at, layer, dx, dy).rgb * (1. - near);
    }
    if near > 0. {
        let edge = .5 / vec2f(textureDimensions(closeups));
        let spot = clamp(at * h.zw, edge, h.zw - edge);
        colour += textureSampleGrad(closeups, sharp_, spot, i32(h.y) - 1, dx * h.zw, dy * h.zw).rgb * near;
    }
    return vec4f(colour, 1.);
}

// Coverage and distance of letters at `uv`, and the size of their picture in its pixels.
struct Letters { cover: f32, off: f32, size: vec2f }

fn lettering(h: vec4f, uv: vec2f, dx: vec2f, dy: vec2f) -> Letters {
    let layer = i32(-h.x) - 1;
    let s = textureSampleGrad(letters, sharp_, uv * h.zw, layer, dx * h.zw, dy * h.zw).rg;
    return Letters(s.r, (s.g - .5) * 2. * SPREAD, h.zw * vec2f(textureDimensions(letters)));
}

// How much of the pixel at `uv` the letters of `id` cover, grown outwards by `grow` picture
// heights (an outline: `ink(id, uv, .05) - ink(id, uv, 0.)`). 0 outside and while not there.
fn ink(id: u32, uv: vec2f, grow: f32) -> f32 {
    let dx = dpdx(uv);
    let dy = dpdy(uv);
    let h = held(id);
    if h.x >= 0. || any(uv < vec2f(0.)) || any(uv > vec2f(1.)) { return 0.; }
    let l = lettering(h, uv, dx, dy);
    // Pixels of the picture under one of the screen.
    let wide = max(.5 * (length(dx * l.size) + length(dy * l.size)), 1e-3);
    let more = grow * l.size.y;
    // Near: a sharp edge where the field crosses 0. Far: the mean coverage, which is even.
    let sharp = saturate((l.off + more) / wide + .5);
    let far = smoothstep(.8, 1.6, wide) * saturate(1. - more / wide);
    return mix(sharp, l.cover, far);
}

// How far outside the letters of `id` `uv` is, in picture heights (below 0 inside): for a
// glow. Reaches 16 pixels of the picture; `NONE` outside it and while not there.
fn ink_gap(id: u32, uv: vec2f) -> f32 {
    let dx = dpdx(uv);
    let dy = dpdy(uv);
    let h = held(id);
    if h.x >= 0. || any(uv < vec2f(0.)) || any(uv > vec2f(1.)) { return NONE; }
    let l = lettering(h, uv, dx, dy);
    return -l.off / l.size.y;
}

// ---- light ------------------------------------------------------------------------------

// `slope`: how the map's depth changes along the surface, per step across the map.
fn lit(layer: u32, map: mat4x4f, at: vec3f, turn: f32, wide: f32, slope: vec2f) -> f32 {
    let q = map * vec4f(at, 1.);
    if q.w <= 0. { return 1.; }
    let p = q.xyz / q.w;
    let uv = p.xy * vec2f(.5, -.5) + .5;
    if any(uv < vec2f(0.)) || any(uv > vec2f(1.)) || p.z > 1. { return 1.; }
    var sum = 0.;
    // A spiral of eight places, turned differently in each pixel.
    for (var i = 0u; i < 8u; i++) {
        let r = sqrt((f32(i) + .5) / 8.) * wide;
        let a = f32(i) * 2.399963 + turn * 2. * PI;
        let off = vec2f(cos(a), sin(a)) * r;
        sum += textureSampleCompareLevel(shade, shader_, uv + off, layer, p.z + dot(slope, off));
    }
    return sum / 8.;
}

// One look into map `layer` at `q`, a place already turned into it: 1 where light arrives.
fn seen_from(layer: u32, q: vec4f) -> f32 {
    if q.w <= 0. { return 1.; }
    let p = q.xyz / q.w;
    let uv = p.xy * vec2f(.5, -.5) + .5;
    if any(uv < vec2f(0.)) || any(uv > vec2f(1.)) || p.z > 1. { return 1.; }
    return textureSampleCompareLevel(shade, shader_, uv, layer, p.z);
}

// The sun's `slope` of a surface with normal `n`: its map is even, so this is one plane.
// Without it the wide ring of samples dips under a floor that lies aslant to the sun.
fn sunslope(n: vec3f) -> vec2f {
    let m = frame.sunmap;
    let x = vec3f(m[0].x, m[1].x, m[2].x);
    let y = vec3f(m[0].y, m[1].y, m[2].y);
    let z = vec3f(m[0].z, m[1].z, m[2].z);
    let q = vec3f(dot(x, n) / dot(x, x), dot(y, n) / dot(y, y), dot(z, n) / dot(z, z));
    let across = select(q.z, 1e-6, abs(q.z) < 1e-6);
    return clamp(vec2f(-2. * q.x, 2. * q.y) / across, vec2f(-1.5), vec2f(1.5));
}

// How far out `at` is in the sun's map: 1 at its rim, and 1 where its depth ends. That lies
// two radii behind the middle, ten after its beginning (`TOWARDS_FAR` in `pass/shade.rs`): a slope facing the sun passes it all at once.
fn outward(at: vec3f) -> f32 {
    let q = frame.sunmap * vec4f(at, 1.);
    return max(max(abs(q.x), abs(q.y)), q.z * 6. - 5.);
}

// How much of the far map counts at `out`, and how much light it has there at least. Both go
// by the sun's map, which glides: the far one jumps, and would show it.
fn handover(out: f32) -> vec2f {
    let far = out * frame.sunreach / max(frame.farreach, 1.);
    return vec2f(smoothstep(.8, 1., out), smoothstep(.7, .9, far));
}

// The sun's map, going over into the far one at its rim: without that, shadows would switch
// on and off at an edge that drives along.
fn sunlit(at: vec3f, turn: f32, soft: f32, slope: vec2f) -> f32 {
    let near = lit(0u, frame.sunmap, at, turn, soft / max(frame.sunreach, 1.), slope);
    if frame.farreach <= 0. { return near; }
    let over = handover(outward(at));
    if over.x <= 0. { return near; }
    let far = lit(SPOTS + 1u, frame.farmap, at, turn, soft / frame.farreach, slope);
    return mix(near, mix(far, 1., over.y), over.x);
}

// As `sunlit`, with one look into each map.
fn sunseen(at: vec3f) -> f32 {
    let near = seen_from(0u, frame.sunmap * vec4f(at, 1.));
    if frame.farreach <= 0. { return near; }
    let over = handover(outward(at));
    if over.x <= 0. { return near; }
    let far = seen_from(SPOTS + 1u, frame.farmap * vec4f(at, 1.));
    return mix(near, mix(far, 1., over.y), over.x);
}

fn lamplit(l: Lamp, at: vec3f, turn: f32) -> f32 {
    if l.map.x < 1. { return 1.; }
    let i = min(u32(l.map.x), SPOTS);
    // A shadow comes and goes as its lamp enters and leaves the choice.
    return mix(1., lit(i, frame.spotmap[i - 1u], at, turn, .006, vec2f(0.)), l.map.y);
}

// Whether lamp `i` can light `at` at all. Asked before the whole lamp is loaded: of the many
// in the list, few reach a pixel.
fn reaches(i: u32, at: vec3f) -> bool {
    let to = lamplist[i].at - at;
    let reach = lamplist[i].reach;
    return dot(to, to) < reach * reach;
}

// How much of a lamp arrives over the way `to`: none beyond its reach or outside its cone.
fn arrives(l: Lamp, to: vec3f) -> f32 {
    let d2 = dot(to, to);
    // Most lamps do not reach: out before the cone is looked at.
    if d2 >= l.reach * l.reach { return 0.; }
    let share = d2 / (l.reach * l.reach);
    let edge = saturate(1. - share * share);
    var cone = 1.;
    if l.spread > -.99 {
        let c = dot(-normalize(to), l.way);
        cone = smoothstep(l.spread, mix(l.spread, 1., .35), c);
    }
    return edge * edge * cone / (d2 + .25);
}

// `colour` of what is at `at` through the far haze (`Air::haze`). All but water ask for it
// with the rest of the air (`hazed`).
fn far_haze(colour: vec3f, at: vec3f) -> vec3f {
    let way = at - frame.at;
    let far = length(way);
    // The fog's sum along the way; it thins out upwards.
    let h = max(frame.more.x, 1.);
    let a = exp(-clamp(frame.at.y / h, -3., 8.));
    let y = way.y / h;
    let thick = select(a, a * (1. - exp(-clamp(y, -6., 20.))) / y, abs(y) > 1e-3);
    let left = exp(-frame.density * far * thick);
    let towards = pow(saturate(dot(way / max(far, 1e-3), frame.sun)), 8.);
    return mix(frame.fog + frame.sunlight * towards * frame.beams * .12, colour, left);
}
