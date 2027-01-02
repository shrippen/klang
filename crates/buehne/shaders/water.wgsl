// Sheets of water (`pass/water.rs`), after the solid scene, into its picture and depth:
//
//   mirror ──► the scene seen from below the surface, small: what stands on the eye's side
//   below  ──► the solid scene as drawn, with its distance in alpha
//   water  ──► per pixel: meet the surface (near: its waves; far: a plane with their slopes),
//              mix what lies behind (bent, swallowed) with the mirrored picture, add glints
//              and foam; write its depth, so glass and sparks after it fall behind it
//
// With the eye under water the same shader also dims all else by the way through the water.

@group(2) @binding(9) var below_: texture_2d<f32>;
@group(2) @binding(10) var mirror_: texture_2d_array<f32>;

// Waves stand up to this far, m; beyond, the surface is flat and only its slopes bend light.
const NEAR_WAVES = 35.;
const FAR_WAVES = 90.;
const WAVE_STEPS = 5u;
// Metres a second a ring spreads, and radians of its wave a metre.
const RING_SPEED = 1.1;
const RING_WAVES = 14.;
// Light in water goes this much slower than in air.
const DENSER = 1.333;

// ---- waves -------------------------------------------------------------------------------

struct Swell { height: f32, slope: vec2f, lost: f32 }

// The swells and rings at `p`; `foot`: metres of water under one pixel. Waves finer than
// that keep no slope: what it was goes into `lost`, the roughness.
fn swells(l: Liquid, p: vec2f, foot: f32) -> Swell {
    var o = Swell(0., vec2f(0.), 0.);
    for (var i = 0u; i < 4u; i++) {
        let w = l.waves[i];
        let k = length(w.xy);
        if k < 1e-3 || w.z == 0. { continue; }
        let phase = dot(w.xy, p) + w.w;
        let keep = 1. - smoothstep(.7, 2.5, foot * k);
        // Peaked crests, flat troughs.
        o.height += w.z * (sin(phase) - .2 * cos(2. * phase));
        o.slope += w.xy * w.z * (cos(phase) + .4 * sin(2. * phase)) * keep;
        o.lost += w.z * w.z * k * k * (1. - keep * keep) * .5;
    }
    for (var i = 0u; i < 4u; i++) {
        let r = l.rings[i];
        if r.z <= 0. || r.w <= 0. { continue; }
        let off = p - r.xy;
        let far = max(length(off), 1e-3);
        let x = far - RING_SPEED * r.z;
        if abs(x) > 1. { continue; }
        let height = r.w * exp(-r.z * 1.1 - x * x * 5.) / (1. + far);
        let keep = 1. - smoothstep(.7, 2.5, foot * RING_WAVES);
        o.height += height * sin(x * RING_WAVES);
        o.slope += off / far * height * RING_WAVES * cos(x * RING_WAVES) * keep;
    }
    return o;
}

// The slope of a soft noise at `p`.
fn bumps(p: vec2f, seed: f32) -> vec2f {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3. - 2. * f);
    let du = 6. * f * (1. - f);
    let a = hash3(vec3f(i, seed));
    let b = hash3(vec3f(i + vec2f(1., 0.), seed));
    let c = hash3(vec3f(i + vec2f(0., 1.), seed));
    let d = hash3(vec3f(i + vec2f(1., 1.), seed));
    return du * vec2f(mix(b - a, d - c, u.y), mix(c - a, d - b, u.x));
}

struct Surface { normal: vec3f, rough: f32 }

fn surfaced(l: Liquid, p: vec2f, foot: f32) -> Surface {
    let s = swells(l, p, foot);
    var slope = s.slope;
    var lost = s.lost;
    let longs = array<f32, 3>(1.4, .57, .23);
    let ways = array<vec2f, 3>(vec2f(.8, .6), vec2f(-.9, .4), vec2f(.2, -1.));
    for (var i = 0u; i < 3u; i++) {
        let long = longs[i];
        let keep = 1. - smoothstep(.12, .45, foot / long);
        let drifted = p + ways[i] * l.ripple.y * sqrt(long);
        if keep > 0. { slope += bumps(drifted / long, f32(i) * 17.) * l.ripple.x * keep; }
        lost += l.ripple.x * l.ripple.x * (1. - keep * keep) * .12;
    }
    let rough = sqrt(.0025 + lost);
    return Surface(normalize(vec3f(-slope.x, 1., -slope.y)), min(rough, .6));
}

// How far along the ray the surface of sheet `w` lies; `NONE`: the ray misses it. `side`:
// 1 from above, -1 from under it.
fn met(w: u32, l: Liquid, way: vec3f, side: f32) -> f32 {
    let level = water_at[min(w, 3u)].y;
    let drop = way.y * side;
    if drop > -1e-5 { return NONE; }
    let high = (frame.at.y - level) * side;
    var flat_ = max(high / -drop, 0.);
    if !water_over(w, frame.at.xz + way.xz * flat_) { return NONE; }

    var tall = 0.;
    for (var i = 0u; i < 4u; i++) { tall += 1.2 * abs(l.waves[i].z) + max(l.rings[i].w, 0.) * .5; }
    let stands = 1. - smoothstep(NEAR_WAVES, FAR_WAVES, flat_);
    tall *= stands;
    if tall < .003 { return flat_; }
    // Walk from above the highest crest to below the deepest trough.
    let first_ = max((high - tall) / -drop, 0.);
    let to = min((high + tall) / -drop, flat_ + 30.);
    var last = first_;
    var last_gap = tall;
    for (var i = 0u; i <= WAVE_STEPS; i++) {
        let t = mix(first_, to, f32(i) / f32(WAVE_STEPS));
        let at = frame.at + way * t;
        let gap = (at.y - level - swells(l, at.xz, 0.).height * stands) * side;
        if gap <= 0. {
            if i == 0u { return t; }
            return mix(last, t, saturate(last_gap / max(last_gap - gap, 1e-5)));
        }
        last = t;
        last_gap = gap;
    }
    return flat_;
}

// ---- looking -----------------------------------------------------------------------------

// Where `at` is seen, 0..1 from the top left; `miss` if it is behind the eye.
fn seen_at(at: vec3f, miss: vec2f) -> vec2f {
    let q = frame.see * vec4f(at, 1.);
    if q.w <= .01 { return miss; }
    return q.xy / q.w * vec2f(.5, -.5) + .5;
}

fn depth_of(at: vec3f) -> f32 {
    let q = frame.see * vec4f(at, 1.);
    if q.w <= 0. { return 1.; }
    return clamp(q.z / q.w, 0., 1.);
}

fn behind_at(uv: vec2f) -> vec4f {
    let edge = .5 * frame.size.zw;
    return textureSampleLevel(below_, smooth_, clamp(uv, edge, 1. - edge), 0.);
}

// What lies behind the surface at `t`, seen at `uv`; `else_` where a thing before the
// surface has a share in it: it is no part of what lies under it.
fn under_at(uv: vec2f, t: f32, else_: vec4f) -> vec4f {
    let edge = .5 * frame.size.zw;
    let at = clamp(uv, edge, 1. - edge);
    // The four texels read and one further each way: a half-covered edge pixel lies between.
    for (var k = -1.; k <= 1.; k += 1.) {
        let around = textureGather(3, below_, smooth_, at + k * frame.size.zw);
        if min(min(around.x, around.y), min(around.z, around.w)) < t { return else_; }
    }
    return behind_at(uv);
}

// Of the pixel and those around it the one that sees farthest: at the edge of a thing the
// water beside it shows what lies behind the water, not the thing.
fn farthest(px: vec2i) -> vec4f {
    let size = vec2i(textureDimensions(below_));
    var best = textureLoad(below_, px, 0);
    let by = array<vec2i, 4>(vec2i(1, 0), vec2i(-1, 0), vec2i(0, 1), vec2i(0, -1));
    for (var i = 0u; i < 4u; i++) {
        let other = textureLoad(below_, clamp(px + by[i], vec2i(0), size - 1), 0);
        if other.a > best.a { best = other; }
    }
    return best;
}

// The mirrored picture where a ray leaving `p` by `out` shows it; `way`: the ray to `p`.
// Without one (a plain quality) the sky alone.
fn mirrored(w: u32, p: vec3f, way: vec3f, out: vec3f, rough: f32, uv: vec2f) -> vec4f {
    if textureDimensions(mirror_).x <= 1u { return vec4f(far_haze(glance(out), p), FAR); }
    let layer = i32(water_half[min(w, 3u)].z);
    // The mirrored picture is stored turned left to right.
    let turned = vec2f(1. - uv.x, uv.y);
    let t = distance(p, frame.at);
    let straight = textureSampleLevel(mirror_, smooth_, turned, layer, 0.);
    let long = clamp(straight.a - t, .2, 60.);
    let bent = seen_at(p + out * vec3f(1., -1., 1.) * long, uv) - seen_at(p + way * long, uv);
    let off = clamp(bent, vec2f(-.25), vec2f(.25));
    let at = turned + vec2f(-off.x, off.y);
    let edge = 1. / vec2f(textureDimensions(mirror_));
    // Rough water draws what it mirrors out, up and down more than sideways.
    let spread = rough * vec2f(.012, .09);
    var sum = vec4f(0.);
    let taps = array<f32, 5>(-1., -.45, 0., .45, 1.);
    let shares = array<f32, 5>(.1, .22, .36, .22, .1);
    let jitter = dither(uv * frame.size.xy) - .5;
    for (var i = 0u; i < 5u; i++) {
        let by = taps[i] + jitter * .4 * step(.04, rough);
        let to = clamp(at + spread * vec2f(by * .3, by), edge, 1. - edge);
        sum += textureSampleLevel(mirror_, smooth_, to, layer, 0.) * shares[i];
    }
    return sum;
}

// The sun's and the lamps' images in the surface.
fn glints(p: vec3f, n: vec3f, v: vec3f, rough: f32, turn: f32) -> vec3f {
    let wet = Stuff(vec3f(0.), max(rough, .09), 0., vec3f(0.), n);
    var sum = vec3f(0.);
    if any(frame.sunlight > vec3f(0.)) {
        let light = shine(wet, n, v, frame.sun) * frame.sunlight;
        if any(light > vec3f(.001)) { sum += light * sunlit(p + n * .05, turn, .1, vec2f(0.)); }
    }
    for (var i = 0u; i < min(frame.lamps, LAMPS); i++) {
        let l = lamplist[i];
        let to = l.at - p;
        let much = arrives(l, to);
        if much <= 1e-4 { continue; }
        let light = shine(wet, n, v, normalize(to + vec3f(0., 1e-5, 0.))) * l.colour * much;
        if any(light > vec3f(.001)) { sum += light * lamplit(l, p + n * .05, turn); }
    }
    return min(sum, vec3f(30.));
}

// Light that white foam throws back.
fn whiteness(p: vec3f, n: vec3f, turn: f32) -> vec3f {
    var sum = frame.skylight + frame.ground * .3;
    if any(frame.sunlight > vec3f(0.)) {
        sum += frame.sunlight * saturate(dot(n, frame.sun) * .7 + .3) / PI * sunlit(p + n * .05, turn, .1, vec2f(0.));
    }
    for (var i = 0u; i < min(frame.lamps, LAMPS); i++) {
        let l = lamplist[i];
        sum += l.colour * arrives(l, l.at - p) / PI;
    }
    return sum * .8;
}

// ---- the passes' pixels ------------------------------------------------------------------

struct Washed { @location(0) colour: vec4f, @builtin(frag_depth) depth: f32 }

@vertex fn wash(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
    let xy = vec2f(f32((i << 1u) & 2u), f32(i & 2u));
    return vec4f(xy * 2. - 1., 0., 1.);
}

fn ray_at(uv: vec2f) -> vec3f {
    let q = frame.back * vec4f(uv.x * 2. - 1., 1. - uv.y * 2., 1., 1.);
    return normalize(q.xyz / q.w - frame.at);
}

struct Hit { t: f32, w: u32 }

fn nearest(way: vec3f, side: f32) -> Hit {
    var hit = Hit(NONE, 0u);
    for (var w = 0u; w < WATER_N; w++) {
        let t = met(w, told(w), way, side);
        if t < hit.t { hit = Hit(t, w); }
    }
    return hit;
}

// Metres of water under one pixel at `t` along `way`.
fn footing(t: f32, way: vec3f) -> f32 {
    let up = length(vec3f(frame.see[0].y, frame.see[1].y, frame.see[2].y));
    let pixel = 2. * frame.size.w / max(up, 1e-3);
    // Stretched along a flat look.
    return t * pixel / pow(max(abs(way.y), .06), .8);
}

// The surface seen from above.
fn from_above(hit: Hit, way: vec3f, uv: vec2f, back: vec4f, turn: f32) -> vec3f {
    let l = told(hit.w);
    let p = frame.at + way * hit.t;
    let s = surfaced(l, p.xz, footing(hit.t, way));
    let n = s.normal;
    let v = -way;
    var out = reflect(way, n);
    out.y = max(out.y, .015);
    out = normalize(out);
    let facing = saturate(dot(n, v));
    let fresnel = .02 + .98 * pow(1. - facing, 5.) * (1. - s.rough);

    // What lies under it, its image bent by the slopes.
    let straight = max(back.a - hit.t, 0.);
    let deep = straight * abs(way.y);
    let reach = min(straight, 2.5);
    let bent = refract(way, n, 1. / DENSER);
    let flat_ = refract(way, vec3f(0., 1., 0.), 1. / DENSER);
    let off = seen_at(p + bent * reach, uv) - seen_at(p + flat_ * reach, uv);
    let under = under_at(uv + clamp(off, vec2f(-.1), vec2f(.1)), hit.t, back);
    let path = max(under.a - hit.t, 0.);
    let left = exp(-l.absorb * path);
    let body = under.rgb * left + l.murk * (1. - left);

    var colour = mix(body, mirrored(hit.w, p, way, out, s.rough, uv).rgb, fresnel);
    var on_top = glints(p, n, v, s.rough, turn);
    let froth = saturate(tame(foam(hit.w, p, deep)));
    colour = mix(colour, whiteness(p, n, turn), froth);
    on_top *= 1. - froth;
    colour += max(far_haze(on_top, p) - far_haze(vec3f(0.), p), vec3f(0.));
    // What lies under it has its air already: the water's air goes over all the rest.
    let kept = left * (1. - fresnel) * (1. - froth);
    let air = airlight(p);
    colour = colour * air.w + air.rgb + kept * (under.rgb * (1. - air.w) - air.rgb);
    // Where it grows thin at a shore it fades into what it wets.
    return mix(back.rgb, colour, saturate(smoothstep(0., .05, deep) + froth) * water_shows(hit.w, p));
}

// The surface seen from under it: the air through a window overhead, beyond it a mirror.
fn from_below(hit: Hit, way: vec3f, uv: vec2f, back: vec4f) -> vec3f {
    let l = told(hit.w);
    let p = frame.at + way * hit.t;
    // Ripples finer than a few pixels would tear what it mirrors into specks: rough there.
    let s = surfaced(l, p.xz, footing(hit.t, way) * 2.5);
    let down = -s.normal;
    // Bent by the whole slope, thin things in the mirrored picture curl up into worms: bend
    // it by a third. Only the picture, the waves stay as they are.
    var out = reflect(way, normalize(mix(vec3f(0., -1., 0.), down, .35)));
    out.y = min(out.y, -.015);
    out = normalize(out);
    // Without a mirrored picture the water's own light, brighter where it looks down steeply.
    var turned_back = l.murk * (1. + 5. * saturate(-out.y * 2.));
    if textureDimensions(mirror_).x > 1u {
        let mirror = mirrored(hit.w, p, way, out, s.rough, uv);
        let left = exp(-l.absorb * clamp(mirror.a - hit.t, 0., 200.));
        turned_back = mirror.rgb * left + l.murk * (1. - left);
    }

    let through = refract(way, down, DENSER);
    if dot(through, through) < .5 { return turned_back; }
    let fresnel = .02 + .98 * pow(1. - saturate(through.y), 5.);
    var above = vec3f(0.);
    if back.a >= FAR - 1. {
        above = min(sky(normalize(through)), vec3f(200.));
    } else {
        let off = seen_at(p + through * 2., uv) - seen_at(p + way * 2., uv);
        above = behind_at(uv + clamp(off, vec2f(-.08), vec2f(.08))).rgb;
    }
    return mix(above, turned_back, fresnel);
}

// The gaps in the surface that let shafts through, 0..1, at `top` of it.
fn gaps(top: vec2f, t: f32) -> f32 {
    let broad = noise(vec3f(top * .8, t));
    let fine = noise(vec3f(top * 1.9, t * 1.7));
    return smoothstep(.28, .82, broad * .65 + fine * .35);
}

// Shafts of light in the water from the eye on, `long` metres of the way. Not a march:
// three stretches, each looked at in its middle, at the same places in every pixel. Few and
// fixed, so nothing steps from pixel to pixel; the shafts lie along the sun.
fn shafts(w: u32, l: Liquid, way: vec3f, long: f32) -> vec3f {
    if frame.airsteps == 0u || l.web.x <= 0. || frame.sun.y <= 0. { return vec3f(0.); }
    let level = water_at[min(w, 3u)].y;
    // Towards the sun, along the surface, for each metre of depth.
    let lean = frame.sun.xz / max(frame.sun.y, .25);
    let ends = array<f32, 4>(0., 2.5, 5., 9.);
    var sum = vec3f(0.);
    for (var i = 0u; i < 3u; i++) {
        let piece = min(long, ends[i + 1u]) - ends[i];
        if piece <= 0. { break; }
        let t = ends[i] + piece * .5;
        let at = frame.at + way * t;
        let deep = max(level - at.y, 0.);
        let top = at.xz + lean * deep;
        // Where its light came in: what stands over the water takes the shaft away.
        let open_ = seen_from(0u, frame.sunmap * vec4f(top.x, level + .02, top.y, 1.));
        sum += exp(-l.absorb * (deep + t)) * gaps(top, l.web.y * .25) * open_ * piece;
    }
    return sum * frame.sunlight * l.web.x * .022;
}

@fragment fn water(@builtin(position) screen: vec4f) -> Washed {
    let px = vec2i(screen.xy);
    let uv = screen.xy * frame.size.zw;
    let way = ray_at(uv);
    let turn = dither(screen.xy);

    var within_ = WATER_N;
    for (var w = 0u; w < WATER_N; w++) {
        if frame.at.y < water_at[w].y && water_over(w, frame.at.xz) { within_ = w; }
    }
    if within_ == WATER_N {
        let hit = nearest(way, 1.);
        if hit.t >= FAR { discard; }
        let back = farthest(px);
        // Behind a thing: the depth test would say so too, this saves the work.
        if back.a < hit.t - .05 { discard; }
        let p = frame.at + way * hit.t;
        let shown = water_shows(hit.w, p);
        if shown <= 0. { discard; }
        // Where it fades, so does its distance: the air over it must not jump.
        let far = mix(back.a, hit.t, shown);
        return Washed(vec4f(min(from_above(hit, way, uv, back, turn), vec3f(200.)), far), depth_of(p));
    }

    let l = told(within_);
    let here = textureLoad(below_, px, 0);
    var colour = here.rgb;
    var far = here.a;
    let t = met(within_, l, way, -1.);
    if t < min(far, FAR) {
        colour = from_below(Hit(t, within_), way, uv, here);
        far = t;
    }
    let long = min(far, 200.);
    let left = exp(-l.absorb * long);
    // Lighter towards the surface.
    let murk = l.murk * (1. + .8 * way.y);
    colour = colour * left + murk * (1. - left) + shafts(within_, l, way, long);
    return Washed(vec4f(min(colour, vec3f(200.)), far), depth_of(frame.at + way * far));
}
