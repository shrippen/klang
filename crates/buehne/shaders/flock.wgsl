// Swarms: particles with a memory. Stepped once a frame for all eyes, then drawn. Comes
// after `draw.wgsl` and `flock_kit.wgsl`. A scene with swarms (`Scene::swarms`) has, for the
// swarm `s` and its particle `i`:
//
//   fn grain_born(s: u32, i: u32, birth: u32, t: Tick) -> Grain
//       asked each step while `i` is unborn; `life <= 0`: not yet. `birth`: lives before this.
//   fn grain_moved(s: u32, i: u32, g: Grain, t: Tick) -> Grain
//       one step on; `g.age` has gone on already. `age >= life` ends it.
//   fn grain_look(s: u32, i: u32, g: Grain) -> Look
//
// All three see `frame`; chance comes from `rand` only, so the same way gives the same
// picture.

// As `flock.rs`.
struct About {
    swarm: u32,
    // Particles stepped and drawn.
    count: u32,
    // The first step's number and how many.
    first: u32,
    steps: u32,
    step: f32,
    // Seconds the picture is ahead of the last step.
    ahead: f32,
    // Particles from `shown - band` on fade out, gone at `shown`.
    shown: f32,
    band: f32,
    // Metres over which light fades into a surface; 0: a sharp edge.
    soft: f32,
    samples: u32,
}
@group(2) @binding(0) var<storage, read_write> herd: array<Grain>;
@group(2) @binding(0) var<storage, read> seen: array<Grain>;
@group(2) @binding(1) var<uniform> about: About;
// The scene's depth, for light: with several samples a pixel, or one.
@group(1) @binding(0) var behind: texture_depth_multisampled_2d;
@group(1) @binding(0) var behind_one: texture_depth_2d;
// What clouds marched before the scene, half as large (`cloud.wgsl`): a, what they let
// through, and y, how far their stuff is (0: there is none).
@group(1) @binding(1) var murk: texture_2d<f32>;
@group(1) @binding(2) var murk_at: texture_2d<f32>;

// As `view.rs`.
const NEAR = .05;
// More steps than this are never asked for.
const STEPS = 4u;

// What all lamps, the sun and the sky lend a particle at `at` (no shadows): multiply its
// colour by this in `grain_look` for stuff that does not glow by itself.
fn shining(at: vec3f) -> vec3f {
    var sum = mix(frame.ground, frame.skylight, .7) + frame.sunlight * (.6 / PI);
    for (var i = 0u; i < min(frame.lamps, LAMPS); i++) {
        let l = lamplist[i];
        sum += l.colour * arrives(l, l.at - at) / PI;
    }
    return sum;
}

// ---- stepping ----------------------------------------------------------------------------

// Infinite or not a number, by its bits: a comparison might be reasoned away.
fn broken(v: vec3f) -> bool {
    return any((bitcast<vec3u>(v) & vec3u(0x7f800000u)) == vec3u(0x7f800000u));
}
// A broken particle ends; it must not reach the picture.
fn sane(g: Grain) -> Grain {
    if !broken(g.at) && !broken(g.vel) { return g; }
    var o = Grain();
    o.birth = g.birth;
    return o;
}

fn ticked(i: u32, g: Grain, t: Tick) -> Grain {
    if g.age >= g.life {
        var n = grain_born(about.swarm, i, g.birth, t);
        if !(n.life > 0.) { return g; }
        n.birth = g.birth + 1u;
        return sane(n);
    }
    var n = g;
    n.age += t.dt;
    if n.age < 0. { return n; }
    return sane(grain_moved(about.swarm, i, n, t));
}

@compute @workgroup_size(64) fn stir(@builtin(global_invocation_id) id: vec3u) {
    let i = id.x;
    if i >= min(about.count, arrayLength(&herd)) { return; }
    var g = herd[i];
    for (var k = 0u; k < min(about.steps, STEPS); k++) {
        let number = about.first + k;
        g = ticked(i, g, Tick(about.step, f32(number) * about.step, number));
    }
    herd[i] = g;
}

// ---- drawing -----------------------------------------------------------------------------

struct Speck {
    @builtin(position) screen: vec4f,
    // Pixels from the head, and from the head to the tail.
    @location(0) off: vec2f,
    @location(1) @interpolate(flat) tail: vec2f,
    @location(2) @interpolate(flat) radius: f32,
    @location(3) @interpolate(flat) colour: vec3f,
    @location(4) @interpolate(flat) cover: f32,
    // Metres from the eye's plane, and the soft width.
    @location(5) @interpolate(flat) deep: vec2f,
    @location(6) @interpolate(flat) number: u32,
    // Metres from the eye.
    @location(7) @interpolate(flat) far: f32,
}

const UNSEEN = vec4f(0., 0., 2., 1.);
// Thinner than this (pixels of radius) is drawn this thick and dimmer: no flicker.
const THINNEST = .75;

struct Mote { look: Look, head: vec3f, tail: vec3f, fade: f32 }

fn mote(i: u32) -> Mote {
    var m: Mote;
    let n = min(i, arrayLength(&seen) - 1u);
    let g = seen[n];
    if g.age < 0. || !(g.age < g.life) { return m; }
    m.fade = saturate((about.shown - f32(n)) / max(about.band, 1.));
    if m.fade <= 0. { return m; }
    m.look = grain_look(about.swarm, n, g);
    m.head = g.at + g.vel * about.ahead;
    m.tail = m.head - g.vel * max(m.look.streak, 0.);
    return m;
}

fn pixels(q: vec4f) -> vec2f { return q.xy / q.w * frame.size.xy * .5; }

// The quad around the streak from head to tail. `kind` 1: stuff.
fn speck(v: u32, i: u32, kind: u32) -> Speck {
    var d: Speck;
    d.screen = UNSEEN;
    d.number = i;
    let m = mote(i);
    if !(m.look.size * m.fade > 0.) { return d; }
    let h = frame.see * vec4f(m.head, 1.);
    if h.w <= NEAR { return d; }
    var t = frame.see * vec4f(m.tail, 1.);
    if t.w <= NEAR { t = h; }

    let up = length(vec3f(frame.see[0].y, frame.see[1].y, frame.see[2].y));
    // Stuff shrinks as it fades; light dims.
    let shrink = select(1., m.fade, kind == 1u);
    let true_radius = m.look.size * shrink * up * frame.size.y * .5 / h.w;
    let radius = max(true_radius, THINNEST);
    let tail = pixels(t) - pixels(h);
    let far = length(tail);
    var way = vec2f(1., 0.);
    if far > 1e-3 { way = tail / far; }
    let corner = vec2f(f32(v & 1u), f32(v >> 1u));
    let along = mix(-radius, far + radius, corner.x);
    let across = mix(-radius, radius, corner.y);
    d.off = way * along + vec2f(-way.y, way.x) * across;

    // Stuff lies as deep as its front: what rests on a floor is not cut in half.
    var z = h.z / h.w;
    if kind == 1u {
        let front = frame.see * vec4f(m.head + normalize(frame.at - m.head) * m.look.size, 1.);
        if front.w > NEAR { z = front.z / front.w; }
    }
    let at = (pixels(h) + d.off) / (frame.size.xy * .5);
    d.screen = vec4f(at * h.w, z * h.w, h.w);
    d.tail = tail;
    d.radius = radius;
    // A dot grown to be seen is dimmed by its area, a streak by its width.
    let thin = true_radius / radius;
    let dim = mix(thin * thin, thin, saturate(far / (2. * radius)));
    let light = fogged(m.look.colour, m.head);
    if kind == 1u {
        d.colour = light;
        d.cover = saturate(m.look.cover) * dim;
    } else {
        d.colour = (light - fogged(vec3f(0.), m.head)) * m.look.cover * m.fade * dim;
    }
    d.deep = vec2f(h.w, about.soft * m.look.size);
    d.far = distance(m.head, frame.at);
    return d;
}

@vertex fn fleck(@builtin(vertex_index) v: u32, @builtin(instance_index) i: u32) -> Speck {
    return speck(v, i, 1u);
}
@vertex fn glint(@builtin(vertex_index) v: u32, @builtin(instance_index) i: u32) -> Speck {
    return speck(v, i, 0u);
}

// How far off the streak (0 on it, 1 at its rim), and how far along it (0 head, 1 tail).
fn offside(d: Speck) -> vec2f {
    let along = saturate(dot(d.off, d.tail) / max(dot(d.tail, d.tail), 1e-6));
    return vec2f(length(d.off - d.tail * along) / d.radius, along);
}

struct Flake { @location(0) colour: vec4f, @builtin(sample_mask) mask: u32 }

// Stuff: it covers as many of the pixel's samples as it covers of the pixel. Which ones
// differs from particle to particle, so thin ones in front of each other add up.
@fragment fn matter(d: Speck) -> Flake {
    let off = offside(d).x;
    let edge = saturate((1. - off) * d.radius + .5);
    let turned = scrambled(d.number);
    let shift = vec2f(f32(turned & 63u), f32((turned >> 6u) & 63u));
    let many = clamp(about.samples, 1u, 8u);
    let held = min(u32(edge * d.cover * f32(many) + dither(d.screen.xy + shift)), many);
    if held == 0u { discard; }
    let first = (turned >> 12u) % many;
    let bits = (1u << held) - 1u;
    let mask = ((bits << first) | (bits >> (many - first))) & ((1u << many) - 1u);
    let round_ = 1. - .35 * saturate(off * off);
    return Flake(vec4f(min(d.colour * round_, vec3f(200.)), 1.), mask);
}

// What of a light's glow the clouds in front of it let through.
fn unveiled(d: Speck) -> f32 {
    let q = min(vec2i(d.screen.xy) / 2, vec2i(textureDimensions(murk)) - 1);
    let middle = textureLoad(murk_at, q, 0).y;
    if middle <= 0. { return 1.; }
    return mix(1., textureLoad(murk, q, 0).a, smoothstep(-.3, .3, d.far - middle));
}

// Light, seen where nothing solid is nearer than `there` (depth as written).
fn glow(d: Speck, there: f32) -> vec4f {
    let span = FAR / (NEAR - FAR);
    let gap = span * NEAR / min(there + span, -1e-9) - d.deep.x;
    var clear = step(0., gap);
    if d.deep.y > 0. { clear = saturate(gap / d.deep.y); }
    let at = offside(d);
    let k = saturate(1. - at.x);
    return vec4f(d.colour * k * k * (1. - .85 * at.y) * clear * unveiled(d), 0.);
}
@fragment fn shimmer(d: Speck) -> @location(0) vec4f {
    return glow(d, textureLoad(behind, vec2i(d.screen.xy), 0));
}
@fragment fn shimmer_one(d: Speck) -> @location(0) vec4f {
    return glow(d, textureLoad(behind_one, vec2i(d.screen.xy), 0));
}
