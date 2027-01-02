// The alps: the sky, the ground and the wind of the ride's mountain way, and what is built
// along it. The carriage's surfaces are those of the ride (`aboard.wgsl`).
//
//   own[0]  the clock of the music, metres the gusts have run, bass, highs
//   own[1]  beat, swell, mids, beats counted
//   own[2]  xy: the picture's zero in the world, x and z (positions count from it, patterns
//           from the world, so that they stay put when it moves). z: metres up to which
//           mist lies in the valley. w: share of it that is there (less in a tunnel)
//
// `LOOK_*`, `ALPS_*`, `CUP` and `COVER` are written by `ride/alps/mod.rs`.

fn sky(way: vec3f) -> vec3f {
    let up = max(way.y, 0.);
    let s = max(dot(way, frame.sun), 0.);
    // The blue of the air before it is the air's own; above that it only deepens.
    var colour = mix(vec3f(.4, .46, .6), vec3f(.07, .17, .42), pow(up, .45));
    colour += vec3f(1., .66, .38) * (pow(s, 8.) * .25 + pow(s, 90.) * .9);
    let cloud = drifting(way, .47);
    colour = mix(colour, vec3f(.95, .88, .84) + vec3f(.9, .6, .3) * pow(s, 5.), cloud * .8);
    colour += vec3f(1., .85, .6) * smoothstep(.9996, .9999, s) * 20.;
    let air = airlight(frame.at + way * aether.far);
    return colour * air.w * mix(.35, 1., smoothstep(0., .3, up)) + air.rgb;
}
fn glance(way: vec3f) -> vec3f { return mix(vec3f(.58, .62, .72), vec3f(.14, .28, .6), max(way.y, 0.)); }
fn spark(i: u32) -> Spark { return Spark(vec3f(0.), 0., vec3f(0.)); }

fn gale(way: vec2f, strength: f32) -> Gale {
    let gust = strength * (.35 + .65 * frame.own[0].z);
    return Gale(normalize(way), frame.own[0].y, gust, .25 + .75 * frame.own[0].w, frame.own[0].x);
}
fn wind() -> Gale { return gale(vec2f(1., .35), .75); }

// Soft clouds high up, drifting with the gusts: 0..1 where `way` looks.
fn drifting(way: vec3f, cover: f32) -> f32 {
    let at = way.xz / (max(way.y, 0.) + .12);
    let p = vec3f(at * 1.3 + vec2f(frame.own[0].y * .004, 0.), 0.);
    let n = fbm(p) + .35 * fbm(p * 3.1) - .17;
    return smoothstep(cover, cover + .28, n) * smoothstep(.0, .12, way.y);
}

// Where `at` lies in the world.
fn afar(at: vec3f) -> vec3f { return at + vec3f(frame.own[2].x, 0., frame.own[2].y); }

// ---- air ------------------------------------------------------------------------------------

// What the air leaves of a colour, and what it lends it.
struct Veil { left: vec3f, lent: vec3f }

// Metres of clean air at the valley's floor that leave a third of red, green and blue: far
// off all turns blue. It thins out by e every `AIR_HIGH` metres.
const CLEAR = vec3f(24000., 14500., 7200.);
const AIR_HIGH = 1500.;
// Haze of warm days: the same, for the drops in it.
const HAZE = .0001;
const HAZE_HIGH = 330.;
// The sea of mist in the valley: share taken per metre, metres from its level to where it is
// gone, and how far its billows rise and fall.
const MIST = .011;
const MIST_HIGH = 34.;
const BILLOWS = 62.;

fn above(y: f32) -> f32 { return y - frame.own[2].z; }

fn breath(at: vec3f, high: f32) -> Breath {
    let y = above(at.y);
    let w = afar(at);
    let clean = exp(-max(y, 0.) / AIR_HIGH) / CLEAR;
    var mist = HAZE * exp(-max(y, 0.) / HAZE_HIGH);
    // Breath of the woods, close over the ground in the lee of the hills.
    let run = frame.own[0].y;
    let wisps = patchy((w.xz + vec2f(run * .6, w.y * 1.4)) / 420.);
    mist += .0016 * smoothstep(.5, .72, wisps) * exp(-max(high, 0.) / 26.) * smoothstep(260., 60., y);
    if y < MIST_HIGH + BILLOWS {
        let broad = patchy((w.xz + vec2f(run * .5, 0.)) / 1700.);
        let fine = patchy((w.zx + vec2f(y * 1.7, run * .9)) / 310.) * .6
            + patchy((w.xz + vec2f(run * 1.3, y * 2.3)) / 97.) * .4;
        let top = (broad - .5) * 2.4 * BILLOWS + (fine - .5) * 2.6 * MIST_HIGH;
        let sea = smoothstep(top + MIST_HIGH, top - MIST_HIGH * .6, y);
        mist += MIST * sea * sea * (.45 + 1.1 * fine);
    }
    return Breath(mist * frame.own[2].w, clean);
}

// Clouds drift before the sun: their shadows pass over the slopes and through the air.
const CLOUDS_HIGH = 1900.;

fn overhead(at: vec3f) -> f32 {
    let up = afar(at).xz + frame.sun.xz / max(frame.sun.y, .1) * (CLOUDS_HIGH - at.y);
    let n = patchy((up + vec2f(frame.own[0].y * 2.2, 0.)) / 4300.) * .65
        + patchy((up.yx + vec2f(0., frame.own[0].y * 1.5)) / 1500.) * .35;
    return mix(1., .14, smoothstep(.53, .62, n));
}

// What clean air leaves on the way to `at`: the sum along it, as `breath` has it.
fn cleared(at: vec3f) -> vec3f {
    let low = max(above(at.y), 0.) / AIR_HIGH;
    let eye = max(above(frame.at.y), 0.) / AIR_HIGH;
    let fall = eye - low;
    let mean = select(exp(-low), (exp(-low) - exp(-eye)) / fall, abs(fall) > .01);
    return exp(-distance(at, frame.at) * mean / CLEAR);
}

fn veil(at: vec3f) -> Veil {
    let air = airlight(at);
    return Veil(cleared(at) * air.w, air.rgb);
}

// Broad soft patches over the land, 0..1, one to a map's width.
fn patchy(uv: vec2f) -> f32 {
    return textureSampleLevel(grains, tiled_, uv, GRAIN_TURF, 5.).z;
}

// ---- rock -----------------------------------------------------------------------------------

struct Crag { colour: vec3f, normal: vec3f, tone: f32 }

// Metres to a map's width. Each is looked at twice: near by, and as the large shapes of a
// wall seen from far off.
const FACE_NEAR = 15.;
const FACE_FAR = 171.;
const SCREE_WIDE = 9.;
const TURF_NEAR = 5.;
const TURF_FAR = 71.;

// Where a pixel lies in the world, and how that changes from it to the next.
struct Spot { at: vec3f, dx: vec3f, dy: vec3f }

// A wall at `p.xy` (along it and up): both looks of its map. xy: lean, z: tone, w: open.
fn walled(at: vec2f, dx: vec2f, dy: vec2f) -> vec4f {
    let near = grained(GRAIN_FACE, at / FACE_NEAR, dx / FACE_NEAR, dy / FACE_NEAR);
    let far = grained(GRAIN_FACE, (at + 31.) / FACE_FAR, dx / FACE_FAR, dy / FACE_FAR);
    return vec4f(near.xy + far.xy * 1.5, near.z * .45 + far.z * .55, near.w * far.w * 1.33);
}

// Bare rock: its map laid on from the two sides it may be seen from.
fn crag(s: Spot, n: vec3f) -> Crag {
    let side = vec2f(abs(n.x), abs(n.z));
    let share = pow(side, vec2f(5.)) + 1e-5;
    let along_x = share.y / (share.x + share.y);
    var leans = vec3f(0.);
    var tone = vec2f(0.);
    // The steeper, the less it is stretched.
    if along_x > .03 {
        let w = walled(s.at.xy, s.dx.xy, s.dy.xy);
        leans += vec3f(w.x, w.y, 0.) * along_x;
        tone += w.zw * along_x;
    }
    if along_x < .97 {
        let w = walled(s.at.zy, s.dx.zy, s.dy.zy);
        leans += vec3f(0., w.y, w.x) * (1. - along_x);
        tone += w.zw * (1. - along_x);
    }
    let level = s.at.x * .7 + s.at.z * .7;
    // Grey limestone, warmer where it broke off of late, dark where water runs down.
    let fresh = smoothstep(.5, .66, patchy(vec2f(level, s.at.y * 1.6) / 310.));
    let runs = smoothstep(.5, .72, patchy(vec2f(level / 90., s.at.y / 900.))) * smoothstep(.5, .2, n.y);
    var colour = mix(vec3f(.17, .172, .168), vec3f(.25, .22, .175), fresh * .7);
    colour *= max(.3, 3. * tone.x - .5) * (1. - .42 * runs);
    colour *= mix(.4, 1., saturate(tone.y * 1.35));
    return Crag(colour, normalize(n + leans * 1.3), tone.x);
}

// How much snow lies: high up, where it is not steep, and longest in gullies. `tone`: what
// the ground's grain says, for its edge.
fn snowed(high: f32, slope: f32, hollow: f32, tone: f32) -> f32 {
    let line = high + hollow * 75. + (tone - .5) * 120.;
    let lies = smoothstep(150., 330., line);
    if lies <= 0. { return 0.; }
    let hold = mix(.1, .46, lies) + hollow * .3 + (tone - .5) * .9;
    return smoothstep(.06, -.06, slope - hold) * smoothstep(0., .25, lies);
}

const SNOW = vec3f(.64, .68, .76);

// The far turf's map, read at offsets that change from place to place: a meadow does not
// come round again every `TURF_FAR` metres. Two offsets at a time, one going over into the
// next.
const TURF_OFFSETS = 24.;

fn strewn(xz: vec2f, dx: vec2f, dy: vec2f) -> vec4f {
    let which = patchy(xz / 430.) * TURF_OFFSETS;
    let first = floor(which);
    let near = vec2f(hash1(first), hash1(first + 61.));
    let next = vec2f(hash1(first + 1.), hash1(first + 62.));
    let uv = xz.yx / TURF_FAR;
    let a = grained(GRAIN_TURF, uv + near, dx.yx / TURF_FAR, dy.yx / TURF_FAR);
    let b = grained(GRAIN_TURF, uv + next, dx.yx / TURF_FAR, dy.yx / TURF_FAR);
    return mix(a, b, smoothstep(.2, .8, which - first));
}

fn ground(s: Soil) -> Stuff {
    let p = Spot(afar(s.at), dpdx(s.at), dpdy(s.at));
    let near = grained(GRAIN_TURF, p.at.xz / TURF_NEAR, p.dx.xz / TURF_NEAR, p.dy.xz / TURF_NEAR);
    let far = strewn(p.at.xz, p.dx.xz, p.dy.xz);
    let broad = patchy(p.at.xz / 610.);
    let fine = near.z * .45 + far.z * .55;

    // Autumn: still green where it is damp, straw and rust where it is not.
    let dry = smoothstep(.3, .62, broad * .6 + far.z * .4 + s.at.y * .0006 - s.hollow * .12);
    var colour = mix(vec3f(.095, .12, .03), vec3f(.27, .2, .065), dry);
    colour = mix(colour, vec3f(.2, .1, .045), smoothstep(.56, .7, far.z) * .5);
    colour *= .35 + 1.3 * near.z * mix(1., .7 + .6 * far.z, .8);
    var n = normalize(s.normal + vec3f(near.x + far.y, 0., near.y + far.x) * .75);

    // Scree below the walls, rock where nothing holds.
    let edge = (fine - .5) * .22;
    let high = smoothstep(90., 330., p.at.y);
    let bare = smoothstep(.17, .24, s.slope + edge + high * .13 - s.cover * .05);
    let wall = smoothstep(.34, .42, s.slope + edge * .6);
    if bare > 0. && wall < 1. {
        let uv = p.at.xz / SCREE_WIDE;
        let g = grained(GRAIN_SCREE, uv, p.dx.xz / SCREE_WIDE, p.dy.xz / SCREE_WIDE);
        let stones = vec3f(.3, .29, .275) * (.2 + 1.35 * g.z) * mix(.45, 1., g.w) * (.75 + .5 * far.z);
        colour = mix(colour, stones, bare);
        n = normalize(mix(n, s.normal + vec3f(g.x, 0., g.y) * .9, bare));
    }
    var tone = fine;
    if wall > 0. {
        let rock = crag(p, s.normal);
        colour = mix(colour, rock.colour, wall);
        n = normalize(mix(n, rock.normal, wall));
        tone = mix(tone, rock.tone, wall);
    }

    // Snow covers what is under it.
    let snow = snowed(p.at.y, s.slope, s.hollow, tone);
    colour = mix(colour, SNOW * (.9 + .2 * far.z), snow);
    n = normalize(mix(n, s.normal + vec3f(far.x, 0., far.y) * .25, snow));
    // Woods too far off to be drawn tree by tree: their crowns.
    let wood = s.cover * smoothstep(700., 1000., s.far) * (1. - snow);
    if wood > 0. {
        let crowns = grained(GRAIN_SCREE, p.at.xz / 67., p.dx.xz / 67., p.dy.xz / 67.);
        colour = mix(colour, mix(vec3f(.018, .034, .02), vec3f(.13, .075, .015), smoothstep(.5, .7, broad)) * (.4 + 1.4 * crowns.z), wood);
        n = normalize(mix(n, s.normal + vec3f(crowns.x, 0., crowns.y) * 1.2, wood));
    }

    let air = veil(s.at);
    return Stuff(colour * air.left, mix(.97, .6, snow), 0., air.lent, n);
}

// As `plants` in `terrain.rs`.
const LARCH = 3u;

fn plant_glow(k: u32, at: vec3f, tip: f32, seed: f32) -> vec3f { return vec3f(0.); }
fn plant_seen(k: u32, at: vec3f, seed: f32, light: vec3f) -> vec3f {
    // No two alike, and a larch turns from the top down and on its own day.
    var tint = mix(vec3f(.8, 1.02, .9), vec3f(1.12, .98, .9), hash1(seed + 9.1));
    if k == LARCH { tint = mix(vec3f(.62, .88, .8), vec3f(1.2, .98, .7), hash1(seed + 5.3)); }
    let air = veil(at);
    return light * tint * air.left + air.lent;
}

// What stands far off is drawn nearer than it is, as the ground is (`land.wgsl`).
fn bend(at: vec3f, c: Corner) -> vec3f {
    let way = at - frame.at;
    let d = length(way);
    if d <= NEARBY { return at; }
    return frame.at + way * (squeeze(d) / d);
}

fn lampglow() -> f32 { return .6 + .8 * frame.sound.x + .2 * frame.hits.x; }

// A thing out there, seen through the air.
fn aired(stuff: Stuff, at: vec3f) -> Stuff {
    var s = stuff;
    let air = veil(at);
    s.colour *= air.left;
    s.glow = s.glow * air.left + air.lent;
    return s;
}

// Planed wood (`planed`) as dark, polished walnut.
fn walnut(p: Point, plain: Stuff) -> Stuff {
    var s = plain;
    let way = u32(p.uv.x + .5);
    let q = select(select(p.raw, p.raw.zxy, way == 2u), p.raw.yzx, way == 1u);
    let uv = vec2f(q.x / 1.4, (q.y + q.z * .8) / .42) + p.uv.y * vec2f(.37, .71);
    let g = grained(GRAIN_WOOD, uv, dpdx(uv), dpdy(uv));
    let bright = dot(s.colour, vec3f(.3, .5, .2));
    s.colour = mix(vec3f(.16, .055, .018), vec3f(.62, .3, .12), g.z * 1.1) * (.12 + bright * 1.6);
    s.rough = clamp(s.rough * .55 + .25 * (.6 - g.z), .16, .6);
    return s;
}

fn surface(p: Point) -> Stuff {
    let base = p.tint.rgb * p.paint;
    var s = Stuff(base, p.tint.w, p.stuff.x, base * p.stuff.y, p.normal);
    let at = afar(p.at);
    switch u32(p.stuff.z + .5) {
        case LOOK_PLANED: { s = walnut(p, planed(p, s, p.raw)); }
        case LOOK_CLOTH: {
            let v = normalize(frame.at - p.at);
            s.colour *= 1.7;
            s.glow = s.colour * pow(saturate(1. - abs(dot(normalize(s.normal), v))), 3.) * .2;
        }
        case LOOK_LOW: { s.glow *= lampglow(); }
        case LOOK_POSTER: {
            s.colour = vec3f(.5, .42, .3);
            s.glow = s.colour * .05;
        }
        case ALPS_GRAVEL: {
            let stones = noise(at * 13.);
            s.colour *= .55 + .9 * stones;
            return aired(s, p.at);
        }
        case ALPS_STONE: {
            // Courses of squared stones.
            let course = floor(at.y / .7);
            let along = (at.x + at.z) / 1.6 + course * .5;
            let joint = max(smoothstep(.9, 1., abs(fract(at.y / .7) * 2. - 1.)), smoothstep(.95, 1., abs(fract(along) * 2. - 1.)));
            s.colour *= (.75 + .45 * hash3(vec3f(floor(along), course, 3.))) * (1. - .4 * joint) * (.85 + .3 * fbm(at * 2.));
            return aired(s, p.at);
        }
        case ALPS_ROCK: {
            let n = normalize(s.normal);
            let fine = patchy(at.xz / 40.);
            let rock = crag(Spot(at, dpdx(p.at), dpdy(p.at)), n);
            s.normal = rock.normal;
            let turf = vec3f(.17, .15, .045) * (.5 + fine);
            let colour = mix(rock.colour, turf, smoothstep(.55, .8, n.y + (fine - .5) * .4));
            s.colour = mix(colour, SNOW, snowed(at.y, 1. - n.y, 0., rock.tone));
            return aired(s, p.at);
        }
        case ALPS_BOULDER: {
            let n = normalize(s.normal);
            let rock = crag(Spot(at, dpdx(p.at), dpdy(p.at)), n);
            s.normal = rock.normal;
            let moss = smoothstep(.6, .9, n.y) * smoothstep(.42, .6, rock.tone);
            s.colour = mix(rock.colour, vec3f(.1, .11, .03), moss);
            return aired(s, p.at);
        }
        case ALPS_LINING: {
            // Rings of the vault and courses of its stones: they flit past the window.
            let along = (at.x + at.z) / 3.;
            let ring = smoothstep(.9, .97, abs(fract(along) * 2. - 1.));
            let course = smoothstep(.86, .98, abs(fract(at.y / .6) * 2. - 1.));
            s.colour *= (.6 + .8 * fbm(at * 1.3)) * (1. - .65 * max(ring, course));
            return s;
        }
        case ALPS_GLOW, ALPS_PAINT, ALPS_PLAIN: { return s; }
        default: {}
    }
    // Aboard: light thrown back reaches no crease either.
    s.glow *= p.open;
    s.normal = shown(p);
    return s;
}

// The window pane: a faint mirror of the room's warmth and two streaks.
fn sheet(p: Point) -> vec4f {
    let u = p.raw.xy;
    let slant = u.x + u.y * .35;
    let streak = smoothstep(.12, 0., abs(slant + .75)) + smoothstep(.04, 0., abs(slant + .5));
    return vec4f(vec3f(.5, .6, .8) * streak * .006, .015);
}
