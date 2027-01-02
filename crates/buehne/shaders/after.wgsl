// What happens to the finished picture: air, glow, development. Alpha holds the distance.

@group(2) @binding(0) var drawn: texture_2d<f32>;
@group(2) @binding(1) var second: texture_2d<f32>;
@group(2) @binding(2) var third: texture_2d<f32>;
// The distance each of the air's pixels was drawn for, beside them: `airat` asks for
// seventeen of them a pixel, and here they lie close together.
@group(2) @binding(3) var fars: texture_2d<f32>;

struct Seen { @builtin(position) screen: vec4f, @location(0) uv: vec2f }

@vertex fn cover(@builtin(vertex_index) i: u32) -> Seen {
    let xy = vec2f(f32((i << 1u) & 2u), f32(i & 2u));
    return Seen(vec4f(xy * 2. - 1., 0., 1.), vec2f(xy.x, 1. - xy.y));
}

fn wayto(uv: vec2f) -> vec3f {
    let q = frame.back * vec4f(uv.x * 2. - 1., 1. - uv.y * 2., 1., 1.);
    return normalize(q.xyz / q.w - frame.at);
}

fn far(uv: vec2f) -> f32 {
    let size = vec2i(textureDimensions(drawn));
    return textureLoad(drawn, clamp(vec2i(uv * vec2f(size)), vec2i(0), size - 1), 0).a;
}

// ---- air: light that hangs in it (rgb) and how closed a corner is (a), at half size -------

// Turns every pixel of the half picture another way. All sixteen lie in each square of four,
// which `airat` brings together again: no weave is left.
fn turned(p: vec2f) -> f32 {
    let q = vec2u(p) & vec2u(3u);
    return f32(((q.x * 4u + q.y) * 7u) % 16u) / 16.;
}

// What a bulb lends the air between the eye and `end`, in closed form.
fn halo(l: Lamp, way: vec3f, end: f32) -> f32 {
    let q = frame.at - l.at;
    let b = dot(way, q);
    let s = 1. / sqrt(max(dot(q, q) - b * b, .02));
    return s * (atan((end + b) * s) - atan(b * s));
}

// Where the pixel of `drawn` under `uv` lies: its distance holds along the ray through its
// middle. Along the ray through `uv`, which is up to half a pixel off (all of it from the half
// picture), a level surface seen flat would come out uneven, and as full of corners.
fn lies(uv: vec2f) -> vec3f {
    let size = vec2f(textureDimensions(drawn));
    let middle = (clamp(floor(uv * size), vec2f(0.), size - 1.) + .5) / size;
    return frame.at + wayto(middle) * far(middle);
}

// The neighbours that give a surface's normal lie this share of the picture's height off
// (1 of so many), at least `NEAREST` pixels: closer, the steps of the distance's numbers
// would tilt it.
const NORMAL = 48.;
const NEAREST = 5.;
// The cosine between the ways from two neighbours above which they count as one line.
const STRAIGHT = .9;
// The looks around a spot spread at most over this share of the height: what is very near
// would else read all over the picture.
const WIDEST = 8.;

// The way along the surface from `here`, the spot under `uv`, `off` over the picture: of the
// two neighbours the nearer one lies on the same surface. w: 1 where neither does, both
// beyond `reach` and not on one straight line through `here`: a thing narrower than the way
// to them, with air behind it. On a floor seen flat the way is as long, but straight.
fn beside(uv: vec2f, off: vec2f, here: vec3f, reach: f32) -> vec4f {
    let after = lies(uv + off) - here;
    let before = here - lies(uv - off);
    let way = select(before, after, dot(after, after) < dot(before, before));
    let bent = dot(after, before) < STRAIGHT * length(after) * length(before);
    return vec4f(way, select(0., 1., bent && dot(way, way) > reach * reach));
}

fn corners(uv: vec2f, end: f32, turn: f32) -> f32 {
    if end > 150. { return 1.; }
    let here = lies(uv);
    // A share of the picture's height, not pixels: a fine picture finds the same corners.
    let size = vec2f(textureDimensions(drawn));
    let step = max(size.y / NORMAL, NEAREST) / size;
    let reach = clamp(end * .07, .16, 2.5);
    let across = beside(uv, vec2f(step.x, 0.), here, reach);
    let along = beside(uv, vec2f(0., -step.y), here, reach);
    if across.w + along.w > 0. { return 1.; }
    let n = normalize(cross(across.xyz, along.xyz) + vec3f(1e-9));

    let wide = min(reach / end / 1.3, 1. / WIDEST) * frame.size.y;
    // Distances are stored coarsely (16 bit): what rises less than that above the surface
    // is not there.
    let rough_ = end * .0015;
    // And what tilts the normal by no more than those steps can: the shorter the way it was
    // taken over, the more.
    let tilt = .04 + end * .004 / max(min(length(across.xyz), length(along.xyz)), 1e-3);
    var closed = 0.;
    for (var i = 0u; i < 8u; i++) {
        // Closer together near the middle: there the contact is.
        let share = (f32(i) + .5 + turn * .5) / 8.5;
        let r = share * (.35 + .65 * share);
        let a = f32(i) * 2.399963 + turn * 2. * PI;
        let to = uv + vec2f(cos(a), sin(a)) * r * wide * frame.size.zw;
        let d = lies(to) - here;
        let l = sqrt(dot(d, d) + 1e-6);
        let rises = saturate((dot(n, d) - rough_) / l - tilt);
        closed += rises * saturate(2. - 2. * l / reach);
    }
    let open = saturate(1. - closed / 8. * 2.8);
    return open * sqrt(open);
}

// A step `i` of `count` along a ray `long`: how far it is (x) and what length it stands for (y).
// Closer steps near the eye.
fn step_at(i: u32, count: u32, long: f32, turn: f32) -> vec2f {
    let share = (f32(i) + turn) / f32(count);
    return vec2f(long * share * share, long * 2. * share / f32(count));
}

// Beams: does light reach this spot of air, step by step. One look into a map each: every
// pixel steps elsewhere, and `airat` brings sixteen of them together.
fn beams(way: vec3f, long: f32, turn: f32) -> vec3f {
    let steps = min(frame.airsteps, 64u);
    var sum = vec3f(0.);
    if frame.beams > 0. && any(frame.sunlight > vec3f(0.)) {
        // The way through the map is straight: begin and direction do.
        let start = frame.sunmap * vec4f(frame.at, 1.);
        let along = frame.sunmap * vec4f(way, 0.);
        var open = 0.;
        for (var i = 0u; i < steps; i++) {
            let t = step_at(i, steps, long, turn);
            open += seen_from(0u, start + along * t.x) * t.y;
        }
        let g = pow(saturate(dot(way, frame.sun)), 6.) * 1.4 + .12;
        sum += frame.sunlight * open * frame.beams * g * .012;
    }
    for (var k = 0u; k < min(frame.lamps, LAMPS); k++) {
        let l = lamplist[k];
        if l.halo > 0. && l.spread > -.99 { sum += l.colour * l.halo * beam(l, way, long, turn) * .06; }
    }
    return sum;
}

// The light of one lamp's cone along the ray.
fn beam(l: Lamp, way: vec3f, long: f32, turn: f32) -> f32 {
    // The ray's nearest place to the lamp out of its reach: no light on all of it.
    let to = l.at - frame.at;
    let miss = to - way * clamp(dot(to, way), 0., long);
    if dot(miss, miss) >= l.reach * l.reach { return 0.; }

    let map = min(u32(l.map.x), SPOTS);
    let own = frame.spotmap[max(map, 1u) - 1u];
    let start = own * vec4f(frame.at, 1.);
    let along = own * vec4f(way, 0.);
    let steps = min(frame.airsteps, 64u);
    var sum = 0.;
    for (var i = 0u; i < steps; i++) {
        let t = step_at(i, steps, long, turn);
        var much = arrives(l, to - way * t.x) * t.y;
        if much > 0. && map > 0u { much *= mix(1., seen_from(map, start + along * t.x), l.map.y); }
        sum += much;
    }
    return sum;
}

struct Air { @location(0) light: vec4f, @location(1) far: f32 }

@fragment fn air(s: Seen) -> Air {
    let way = wayto(s.uv);
    let end = far(s.uv);
    let turn = turned(s.screen.xy);
    var sum = vec3f(0.);
    // A scene with `Scene::air` has halos and beams in its volume.
    if aether.far <= 0. {
        for (var i = 0u; i < min(frame.lamps, LAMPS); i++) {
            let l = lamplist[i];
            if l.halo > 0. && l.spread < -.99 { sum += l.colour * l.halo * halo(l, way, end) * .02; }
        }
        sum += beams(way, min(end, 90.), turn);
    }
    // Asked at the very place `airat` would: between two texels of `drawn` a hair decides.
    let half = vec2f((textureDimensions(drawn) + 1u) / 2u);
    return Air(vec4f(min(sum, vec3f(60.)), corners(s.uv, end, turn)), far(s.screen.xy / half));
}

// ---- glow: smaller and smaller, then added up again --------------------------------------

fn soft13(uv: vec2f) -> vec3f {
    let t = 1. / vec2f(textureDimensions(drawn));
    var sum = textureSampleLevel(drawn, smooth_, uv, 0.).rgb * .25;
    for (var i = 0u; i < 4u; i++) {
        let d = vec2f(f32(i & 1u), f32(i >> 1u)) * 2. - 1.;
        sum += textureSampleLevel(drawn, smooth_, uv + d * t, 0.).rgb * .125;
        sum += textureSampleLevel(drawn, smooth_, uv + select(vec2f(d.x, 0.), vec2f(0., d.x), d.y > 0.) * 2. * t, 0.).rgb * .0625;
    }
    return sum;
}

@fragment fn first(s: Seen) -> @location(0) vec4f {
    let c = min(soft13(s.uv), vec3f(24.));
    let bright = max(c.r, max(c.g, c.b));
    return vec4f(c * smoothstep(.55, 1.8, bright), 1.);
}
@fragment fn down(s: Seen) -> @location(0) vec4f { return vec4f(soft13(s.uv), 1.); }
@fragment fn up(s: Seen) -> @location(0) vec4f { return vec4f(soft13(s.uv), 1.); }

// ---- development ---------------------------------------------------------------------------

// The air was drawn small: of its pixels nearby count those that are as far away.
fn airat(uv: vec2f) -> vec4f {
    if frame.airsteps == 0u { return vec4f(0., 0., 0., 1.); }
    let size = vec2f(textureDimensions(second));
    let end = far(uv);
    let first_ = floor(uv * size - 1.5);
    var sum = vec4f(0.);
    var weight = 0.;
    for (var i = 0u; i < 16u; i++) {
        let p = clamp(first_ + vec2f(f32(i & 3u), f32(i >> 2u)), vec2f(0.), size - 1.);
        let d = abs(textureLoad(fars, vec2i(p), 0).r - end);
        let w = 1. / (1e-3 + d / max(end, .1));
        sum += textureLoad(second, vec2i(p), 0) * w;
        weight += w;
    }
    return sum / weight;
}

// The scene's light as it goes to development: linear, its exposure done.
fn composed(uv: vec2f) -> vec3f {
    let a = airat(uv);
    var c = textureSampleLevel(drawn, smooth_, uv, 0.).rgb;
    // What shines by itself has no dark corners, and neither has the air before a surface.
    var lent = vec3f(0.);
    if frame.airsteps > 0u && aether.far > 0. && a.a < 1. { lent = min(airlight(lies(uv)).rgb, c); }
    let own = c - lent;
    c = lent + own * mix(a.a, 1., saturate(dot(own, vec3f(.333)) * 1.2 - .2)) + a.rgb;
    c += textureSampleLevel(third, smooth_, uv, 0.).rgb * frame.more.z;
    return c * frame.more.y;
}

// Development, three steps. Every scene goes through it; only `shown` knows the display.
//
//   scene light       working             agx                          shown
//   linear sRGB ──►  ACEScg (AP1, D60) ──►  inset, log2, curve, look, outset ──►  sRGB screen
//                                           (out: linear Rec.2020)
//
// Matrices from the chromaticities of ACES and OCIO, adapted D65 <-> D60 by Bradford
// (`tests/develop.rs` holds their product to the reference).

const SRGB_TO_ACESCG = mat3x3f(
    vec3f(.6130974, .0701937, .0206156),
    vec3f(.3395231, .9163539, .1095698),
    vec3f(.0473795, .0134524, .8698146));
const ACESCG_TO_REC2020 = mat3x3f(
    vec3f(1.0258247, -.0022344, -.0050134),
    vec3f(-.0200532, 1.0045865, -.0252901),
    vec3f(-.0057716, -.0023521, 1.0303034));
const REC2020_TO_SRGB = mat3x3f(
    vec3f(1.6604910, -.1245505, -.0181508),
    vec3f(-.5876411, 1.1328999, -.1005789),
    vec3f(-.0728499, -.0083494, 1.1187297));

// The brightest the picture before development holds (16 bit float).
const BRIGHTEST = 65504.;

// AgX by Troy Sobotka, as Blender 4 and three.js `AgXToneMapping` have it (numbers from
// three.js `tonemapping_pars_fragment.glsl.js`, MIT). It works on Rec.2020 primaries.
const AGX_INSET = mat3x3f(
    vec3f(.856627153315983, .137318972929847, .11189821299995),
    vec3f(.0951212405381588, .761241990602591, .0767994186031903),
    vec3f(.0482516061458583, .101439036467562, .811302368396859));
const AGX_OUTSET = mat3x3f(
    vec3f(1.1271005818144368, -.1413297634984383, -.14132976349843826),
    vec3f(-.11060664309660323, 1.157823702216272, -.11060664309660294),
    vec3f(-.016493938717834573, -.016493938717834257, 1.2519364065950405));
// Stops the curve spans: 10 below middle grey (0.18) to 6.5 above it.
const AGX_MIN_EV = -12.47393;
const AGX_MAX_EV = 4.026069;
const AGX_LEAST = 1e-10;
// The curve gives values of a display of this gamma.
const AGX_GAMMA = 2.2;

// The scene's light in the working space. What is no number, or below nothing, is black.
fn working(light: vec3f) -> vec3f {
    let bits = bitcast<vec3u>(light) & vec3u(0x7fffffffu);
    let sound = select(light, vec3f(0.), bits > vec3u(0x7f800000u));
    return SRGB_TO_ACESCG * clamp(sound, vec3f(0.), vec3f(BRIGHTEST));
}

// AgX's contrast curve over the stops, 0..1 in and out (six-degree fit).
fn agx_curve(x: vec3f) -> vec3f {
    let x2 = x * x;
    let x4 = x2 * x2;
    return 15.5 * x4 * x2 - 40.14 * x4 * x + 31.96 * x4 - 6.868 * x2 * x + .4298 * x2 + .1191 * x - .00232;
}

// The one look of all scenes: bare AgX is flat and pale. Blender's "Punchy" (power 1.35,
// saturation 1.4) with the light it takes given back in stops before the curve, so that
// the curve's shoulder stays.
const LOOK_STOPS = .6;
const LOOK_POWER = 1.35;
const LOOK_SATURATION = 1.4;
const LUMA = vec3f(.2126, .7152, .0722);

// On the curve's values, before the way out: contrast, then colour about the brightness.
fn look(v: vec3f) -> vec3f {
    let graded = pow(max(v, vec3f(0.)), vec3f(LOOK_POWER));
    return mix(vec3f(dot(graded, LUMA)), graded, LOOK_SATURATION);
}

// Working space to linear light of the display, still on Rec.2020 primaries.
fn agx(c: vec3f) -> vec3f {
    let inset = AGX_INSET * (ACESCG_TO_REC2020 * c);
    let stops = (log2(max(inset, vec3f(AGX_LEAST))) + LOOK_STOPS - AGX_MIN_EV) / (AGX_MAX_EV - AGX_MIN_EV);
    let shaped = look(agx_curve(saturate(stops)));
    return pow(max(AGX_OUTSET * shaped, vec3f(0.)), vec3f(AGX_GAMMA));
}

// For an sRGB screen: its primaries and its curve. Another display changes only this.
fn shown(c: vec3f) -> vec3f {
    let rgb = saturate(REC2020_TO_SRGB * c);
    return select(1.055 * pow(rgb, vec3f(1. / 2.4)) - .055, rgb * 12.92, rgb <= vec3f(.0031308));
}

fn developed(light: vec3f, s: Seen) -> vec4f {
    var c = shown(agx(working(light)));
    let q = s.uv - .5;
    c *= 1. - dot(q, q) * .55;
    // Grain finer than a step of the screen: no bands in a night sky.
    c += (hash3(vec3f(s.screen.xy, fract(frame.time) * 61.)) - .5) * .012;
    return vec4f(c, 1.);
}

@fragment fn develop(s: Seen) -> @location(0) vec4f { return developed(composed(s.uv), s); }
