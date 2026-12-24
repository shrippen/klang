// The ride: what stands where, and the surfaces every world shares. The worlds' own code
// follows in their files. x runs along the track, the train stands at 0.
//
//   own[0]  metres along the track (within PERIOD, within WAY), speed, time (within TURN):
//           see `round.wgsl`
//   own[1]  borders between worlds        own[2..6]  the worlds between them
//   own[7]  the two platforms' places, their signs' picture slots
//   own[8]  the black hole's place
//   own[9]  may things travel (1, 0 under reduced motion), how far a drop lights the world
//   own[10] the colour the song's mood gives a world

const PERIOD = 420.0;
// As `CUP` in `carriage.rs`.
const CUP = vec2f(-.5, -1.55);
// As `WALL` in `carriage.rs`.
const WALL = -1.8;
const HALFSPAN = 35.0;
const CITY = 0u;
const MINE = 1u;
const HOLE = 2u;

fn passed(i: u32, x: f32) -> f32 { return smoothstep(-HALFSPAN, HALFSPAN, x - frame.own[1][min(i, 3u)]); }

// How much each world is there at `x`. Same as `Track::weights`.
fn weights(x: f32) -> vec4f {
    let a = passed(0u, x);
    let b = passed(1u, x);
    let c = passed(2u, x);
    let d = passed(3u, x);
    return frame.own[2] * (1. - a) + frame.own[3] * (a - b) + frame.own[4] * (b - c) + frame.own[5] * (c - d) + frame.own[6] * d;
}

// Metres from the train of a thing `x` along its world, on the side where it is nearer.
fn near(x: f32) -> f32 { return fract((x - frame.own[0].x) / PERIOD + .5) * PERIOD - PERIOD * .5; }

// ---- the song ---------------------------------------------------------------------------

// 0 when the picture stands (reduced motion): nothing travels then.
fn moves() -> f32 { return frame.own[9].x; }
// How far a drop lights a world: up softly, out over seconds.
fn glory() -> f32 { return frame.own[9].y; }
fn tint() -> vec3f { return frame.own[10].xyz; }
// The nearest beat counted: what is picked by it holds for a whole beat.
fn counted() -> f32 { return floor(frame.beat.z + .5); }
// One of many things `id`: on each beat every second one, so none pulses more than half
// as often as the beat (below three times a second).
fn takes_turn(id: f32) -> f32 { return step(.25, fract((counted() + floor(id)) * .5)); }
fn pulse(id: f32) -> f32 { return frame.beat.x * takes_turn(id); }

fn turn2(a: f32) -> mat2x2f { return mat2x2f(cos(a), sin(a), -sin(a), cos(a)); }

fn bend(at: vec3f, c: Corner) -> vec3f {
    let world = u32(max(c.home.y, 0.));
    var p = at;
    switch u32(c.home.x) {
        case 0u: {
            // Aboard (world -1); or a world's ground that rides along and sinks where it ends.
            if c.home.y >= 0. {
                let gone = 1. - weights(p.x)[min(world, 3u)];
                p.y -= gone * gone * 60.;
            }
            return p;
        }
        case 2u: {
            // The nearer platform of the two: a thing cannot be at both.
            let two = frame.own[7];
            let x = select(two.y, two.x, abs(two.x) < abs(two.y));
            p.x += x;
            if c.stuff.w > 0. { p.y += .02 * heard(c.stuff.w, 0.) * max(c.raw.y, 0.); }
            return p;
        }
        case 3u: {
            // Drives; its way in TURN is a whole number of rounds of its world.
            let x = near(c.hub.x + c.home.z * frame.own[0].w);
            p.x += x - c.hub.x;
            p.y -= (1. - smoothstep(.75, 1., weights(x)[CITY])) * 40.;
            return p;
        }
        default: {}
    }

    let x = near(c.hub.x);
    p.x += x - c.hub.x;
    if c.home.y < 0. {
        // A mast: none where a platform is.
        let two = frame.own[7];
        p.y -= select(0., 60., min(abs(x - two.x), abs(x - two.y)) < 27.);
        return p;
    }
    let w = weights(x)[min(world, 3u)];
    switch world {
        case CITY: { return city_bend(p, c, w); }
        case MINE: { return mine_bend(p, c, x, w); }
        default: { return hole_bend(p, c, x, w); }
    }
}

// ---- surfaces -----------------------------------------------------------------------------

// Fine unevenness: turns the normal by the slope of `height` noise at `p`.
const FINE = .02;
fn uneven(n: vec3f, p: vec3f, much: f32) -> vec3f {
    let e = vec2f(FINE, 0.);
    return tilted(n, vec3f(noise(p + e.xyy), noise(p + e.yxy), noise(p + e.yyx)) - noise(p), much);
}
// The same along the track, see `ringed`.
fn uneven_ring(n: vec3f, p: vec3f, much: f32, ring: vec3f) -> vec3f {
    let e = vec2f(FINE, 0.);
    let g = vec3f(ringed(p + e.xyy, ring), ringed(p + e.yxy, ring), ringed(p + e.yyx, ring));
    return tilted(n, g - ringed(p, ring), much);
}
fn tilted(n: vec3f, g: vec3f, much: f32) -> vec3f {
    return normalize(n - (g - n * dot(g, n)) * much / FINE * .05);
}

fn wood(p: Point, plain: Stuff) -> Stuff {
    var s = plain;
    // The grain runs along the longer side of the board.
    let q = p.raw * vec3f(1., 1., 1.) + p.stuff.w * 7.;
    let lines = noise(vec3f(q.x * 1.6, q.y * 34., q.z * 34.));
    let rings = noise(vec3f(q.x * .5, q.y * 7. + noise(q * 2.) * 1.5, q.z * 7.));
    s.colour *= .55 + .55 * lines + .5 * smoothstep(.35, .75, rings);
    // The cup's soft shadow on the table, away from the lamp: the same in every quality.
    if p.home.y < 0. && abs(p.at.y + .9) < .004 {
        let off = (p.at.xz - CUP - vec2f(-.11, .0)) / vec2f(1.8, 1.);
        let close = 1. - smoothstep(.04, .13, length(off));
        s.colour *= 1. - .75 * close;
    }
    s.rough = saturate(s.rough + .22 * (lines - .5));
    return s;
}

// The song's cover (`ride::COVER`); the ids below it are the signs'.
const COVER = 2u;

// A thing of a world wears the mood's colour; what is aboard keeps its own.
fn surface(p: Point) -> Stuff {
    var s = material(p);
    if p.home.y >= 0. {
        // A world that comes apart stays outside: nothing of it shows within the wall.
        if p.at.z > WALL { discard; }
        s.colour *= mix(vec3f(1.), tint(), .5);
        s.glow *= tint();
    }
    return s;
}

fn material(p: Point) -> Stuff {
    let base = p.tint.rgb * p.paint;
    let plain = Stuff(base, p.tint.w, p.stuff.x, base * p.stuff.y, p.normal);
    var s = plain;
    // Both pictures are read before the ways part: the sampler needs that.
    let two = frame.own[7];
    let slot = select(two.w, two.z, abs(two.x) < abs(two.y));
    let sign = picture(u32(max(slot, 0.)), vec2f(p.raw.x / 4.4 + .5, .5 - p.raw.y / .86)).rgb;
    let cover_ = picture(COVER, vec2f(p.raw.x, -p.raw.y) / max(p.stuff.w, .1) + .5).rgb;

    switch u32(p.stuff.z + .5) {
        case 1u: { return wood(p, plain); }
        case 2u: {
            // Velvet: deep in the folds' valleys, a sheen where it is seen from the side.
            let v = normalize(frame.at - p.at);
            s.normal = select(-p.normal, p.normal, dot(p.normal, v) > 0.);
            s.colour *= mix(.18, 1.5, smoothstep(-.04, .045, p.raw.z));
            s.glow = s.colour * pow(saturate(1. - abs(dot(normalize(s.normal), v))), 3.) * .2;
        }
        case 4u: {
            let q = vec3f(p.at.x + frame.own[0].y, p.at.yz);
            let joint = max(smoothstep(.985, 1., abs(fract(q.x / 3.) * 2. - 1.)), smoothstep(.97, 1., abs(fract(q.y / .9) * 2. - 1.)) * .6);
            s.colour *= (.75 + .5 * ringed_fbm(q * 1.7, RING * 1.7)) * (1. - .6 * joint);
            s.rough = .55 + .4 * ringed_fbm(q * .9, RING * .9);
        }
        case 5u: { s.colour = sign * step(-.5, slot); s.glow = s.colour * (.55 + .25 * frame.sound.w); }
        case 6u: { s.glow *= .6 + .8 * frame.sound.x + .2 * frame.hits.x; }
        case 7u: { s.glow *= .75 + .6 * frame.sound.y; }
        case 8u: { s.glow *= .35 + 2.4 * frame.sound.z; }
        case 12u: {
            let ink = board(p.raw.xy, p.stuff.w);
            s.colour = base * ink;
            s.glow *= ink * (.75 + .6 * frame.sound.y);
        }
        case 9u: { s.colour = cover_ * .8; s.glow = cover_ * .16; }
        case 10u: { return house(p, plain); }
        case 11u: { return street(p, plain); }
        case 20u: { return rock(p, plain); }
        case 21u: { return crystal(p, plain); }
        case 30u: { return boulder(p, plain); }
        default: {}
    }
    return s;
}

// A poster: a sun over two hills and two lines of writing in a pale margin. `p`: -.5..5.
fn board(p: vec2f, seed: f32) -> vec3f {
    let q = p * vec2f(1.1, 1.5);
    if abs(q.x) > .48 || abs(q.y) > .68 { return vec3f(1.6); }
    let side = select(-1., 1., seed > 0.);
    var ink = vec3f(1.);
    if length(q - vec2f(.16 * side, .32)) < .17 { ink = vec3f(2.2, 1.9, 1.4); }
    if q.y < .05 - abs(q.x + .2 * side) * .8 { ink = vec3f(.5); }
    if q.y < -.06 - abs(q.x - .22 * side) * .6 { ink = vec3f(.24); }
    if q.y < -.3 {
        let line = abs(q.y + .43) < .04 || (abs(q.y + .56) < .022 && abs(q.x) < .26);
        ink = select(vec3f(.12), vec3f(1.8), line && abs(q.x) < .38);
    }
    return ink;
}

// Drops in a row on the pane until the first comes again: more than are seen at once.
const DROPS = 64.;

// The window pane: a faint mirror of the lamp, streaks, and drops when the city is wet.
fn sheet(p: Point) -> vec4f {
    let u = p.raw.xy;
    let v = normalize(p.at - frame.at);
    // Where the look, thrown back by the pane, meets the lamp on the table.
    let back = frame.at + v * ((-1.77 - frame.at.z) / v.z);
    let lamp = back.xy + (v.xy / -v.z) * .32 - vec2f(1.08, -.66);
    // Its shade, narrow above and wide below, and the stem under it.
    let half_ = mix(.13, .062, saturate(lamp.y / .14 + .5));
    let hood = smoothstep(.012, -.012, abs(lamp.x) - half_) * smoothstep(.012, -.012, abs(lamp.y) - .07);
    let stem = smoothstep(.016, .006, abs(lamp.x)) * step(-.2, lamp.y) * step(lamp.y, -.07);
    var shine_ = vec3f(1., .5, .18) * (hood * (.7 - 2.5 * lamp.y) + .6 * stem) * (.02 + .008 * frame.sound.x);
    let slant = u.x + u.y * .35;
    shine_ += vec3f(.5, .6, .8) * (smoothstep(.12, 0., abs(slant + .75)) + smoothstep(.04, 0., abs(slant + .5))) * .006;

    let wet = weights(0.)[CITY];
    let speed = clamp(frame.own[0].z / 16., -1., 1.);
    var q = vec2f(u.x * 34. + u.y * 11. * speed, u.y * 18.);
    let row = floor(q.x);
    // Each row falls at its own pace: whole rounds of its drops.
    q.y += hash1(row) * 9. + DROPS * rounds((.25 + .6 * hash1(row + 3.)) / DROPS);
    let cell = vec2f(row, again(floor(q.y), DROPS));
    let f = fract(q) - .5;
    let size = .08 + .17 * hash1(cell.x * 7.3 + cell.y);
    // A rough sound: more drops.
    let drop_ = step(.8 - .16 * frame.course.w, hash1(cell.x * 3.1 + cell.y * 17.)) * smoothstep(size, size * .3, length(f * vec2f(1., .8)));
    let rim = drop_ * saturate(.5 - f.y * 2.5) * wet;
    // The hi-hat glints in some of them.
    let glint = frame.hits.z * step(.7, hash1(cell.x * 5.3 + cell.y * 2.9 + counted()));
    shine_ += (vec3f(.20, .13, .08) * (.5 + .8 * frame.sound.x + 3.5 * glint) + glance(vec3f(f * 2., -1.)) * .3) * rim * .6;
    return vec4f(shine_, drop_ * wet * .3 + .015);
}

// ---- behind everything ----------------------------------------------------------------------

fn stars(way: vec3f) -> vec3f {
    let q = way * 170.;
    let i = floor(q);
    let o = fract(q) - .5;
    let seed = hash3(i);
    let bright = smoothstep(.4, 0., length(o)) * step(.986, seed) * hash3(i + 3.) * 2.;
    // Each twinkles with the highs, a little after its neighbour.
    // The hi-hat strikes a few of them.
    let struck = frame.hits.z * step(.65, hash3(i + counted() * 3.));
    let blink = .7 + 3.5 * heard(.75 + .25 * hash3(i + 7.), hash3(i + 5.) * .6) + 3. * struck + .8 * frame.course.z;
    return mix(vec3f(.7, .82, 1.2), vec3f(1.2, .85, .6), hash3(i + 9.)) * bright * blink;
}

fn sky(way: vec3f) -> vec3f {
    let w = weights(way.x * 60.);
    var sum = vec3f(.001, .0015, .003) * w.y;
    if w.x > .002 { sum += city_sky(way) * w.x; }
    if w.z > .002 { sum += hole_sky(way) * w.z; }
    return sum * tint();
}

fn glance(way: vec3f) -> vec3f {
    let w = weights(0.);
    return city_glance(way) * w.x + mine_glance(way) * w.y + hole_glance(way) * w.z;
}

// ---- dust, sparks, rain ----------------------------------------------------------------------

// Metres of the track that the sparks fill: a whole part of WAY.
const DUST = 65.625;

fn spark(i: u32) -> Spark {
    let n = f32(i);
    let r = vec3f(hash1(n), hash1(n + .31), hash1(n + .67));
    let depth = -2.6 - r.z * 30.;
    let x = (fract(r.x - frame.own[0].y / DUST) - .5) * DUST;
    let w = weights(x);
    let high = heard(.6 + .4 * r.y, -depth * .012);
    var s: Spark;
    s.at = vec3f(x + sin(swing(.5) + n) * .4, (r.y - .42) * 15. + sin(swing(.7) + n * 1.7) * .4, depth);
    // City: fine rain falls. Mine: embers rise. Space: dust hangs.
    let falling = fract(r.y - rounds(.9)) * 16. - 7.;
    let rising = fract(r.y + rounds(.03 + .05 * r.x)) * 13. - 4.;
    s.at.y = select(s.at.y, falling, w.x > .5);
    s.at.y = select(s.at.y, rising, w.y > .5);
    let hot = step(.55, hash1(n + .11));
    s.size = (.018 + .02 * r.x) * (1. + 1.4 * high * hot);
    // The hi-hat catches a few drops of rain, embers and grains.
    let struck = frame.hits.z * step(.85, hash1(n + counted() * .37));
    s.colour = vec3f(.30, .28, .34) * (.25 + .4 * frame.sound.x + 2.5 * struck) * w.x
        + vec3f(3., 1.1, .25) * (.05 + 1.6 * high * hot + 1.5 * struck) * hot * w.y
        + vec3f(.55, .7, 1.1) * (.2 + 2.6 * high * hot + 2. * struck) * w.z;
    // Only some of the dust glows in the mine, none in a station's hall.
    let two = frame.own[7];
    let hall = step(min(abs(x - two.x), abs(x - two.y)), 23.) * step(depth, -3.) * step(-9., depth);
    s.size *= 1. - hall;
    s.size *= step(.05, max(w.x, max(w.y, w.z))) * (1. - step(.5, w.y) * step(hash1(n + .53), .65));
    // Mine: a hit of the bass shakes dust from the roof, out of the sparks unseen.
    let shaken = frame.hits.x * step(.5, w.y) * step(hash1(n + .53), .3) * (1. - hall);
    if shaken > .03 {
        s.at.y = 7. - fract(r.y + rounds(.12) * moves()) * 8.;
        s.size = .04 + .04 * r.x;
        s.colour = vec3f(.9, .66, .42) * shaken;
    }
    s.colour *= tint();
    return s;
}
