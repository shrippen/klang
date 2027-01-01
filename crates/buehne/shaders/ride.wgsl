// The ride: what stands where, and the surfaces every world shares. The worlds' own code
// follows in their files. x runs along the track, the train stands at 0.
//
//   own[0]         metres along the track (within PERIOD, within WAY), speed, time (within
//                  TURN): see `round.wgsl`
//   own[1]         borders between worlds
//   own[MIXES..]   the worlds between them, ROWS vec4 each
//   own[PLATFORMS] the two platforms' places, their signs' picture slots
//   own[HOLE_AT]   the black hole's place
//   own[SONG]      may things travel (1, 0 under reduced motion), how far a drop lights
//                  the world
//   own[TINT]      the colour the song's mood gives a world
//
// These places, `Weights` and the `worlds_*` calls are written by `ride/shader.rs`. So is
// every name in capitals that no `.wgsl` file declares: measures and numbers from Rust,
// most named as there. `measures` in that file shows where each comes from (`NEAR_LANE` is
// `city::LANES[0]`); `LOOK_*` are the `Look`s of `build.rs`. A world's file has:
//
//   fn <name>_bend(at, c, x, w) -> vec3f   how its things stand where it is `w` there
//   fn <name>_sky(way) -> vec3f            behind everything
//   fn <name>_glance(way) -> vec3f         what mirrors of it
//   fn <name>_spark(g) -> vec3f            the colour of a spark, flake or grain
//   fn <name>_drift(s, g) -> Spark         how those go where the world is most
//   const <name>_wet                       how wet it makes the pane, 0..1

fn passed(i: u32, x: f32) -> f32 { return smoothstep(-HALFSPAN, HALFSPAN, x - frame.own[1][min(i, 3u)]); }

// How much each world is there at `x`. Same as `Track::weights`.
fn weights(x: f32) -> Weights {
    let a = passed(0u, x);
    let b = passed(1u, x);
    let c = passed(2u, x);
    let d = passed(3u, x);
    var w: Weights;
    for (var r = 0u; r < ROWS; r++) {
        let o = MIXES + r;
        w[r] = frame.own[o] * (1. - a) + frame.own[o + ROWS] * (a - b) + frame.own[o + 2u * ROWS] * (b - c)
            + frame.own[o + 3u * ROWS] * (c - d) + frame.own[o + 4u * ROWS] * d;
    }
    return w;
}

// Of one of them.
fn of_world(weights_: Weights, world: u32) -> f32 {
    var w = weights_;
    return w[world / 4u][world % 4u];
}

// Metres from the train of a thing `x` along its world, on the side where it is nearer.
fn near(x: f32) -> f32 { return fract((x - frame.own[0].x) / PERIOD + .5) * PERIOD - PERIOD * .5; }

// ---- the song ---------------------------------------------------------------------------

// 0 when the picture stands (reduced motion): nothing travels then.
fn moves() -> f32 { return frame.own[SONG].x; }
// How far a drop lights a world: up softly, out over seconds.
fn glory() -> f32 { return frame.own[SONG].y; }
fn tint() -> vec3f { return frame.own[TINT].xyz; }
// The nearest beat counted: what is picked by it holds for a whole beat.
fn counted() -> f32 { return floor(frame.beat.z + .5); }
// One of many things `id`: on each beat every second one, so none pulses more than half
// as often as the beat (below three times a second).
// The same half as `Here::takes_turn`, so a lamp and what shines with it answer together.
fn takes_turn(id: f32) -> f32 { return 1. - step(.25, fract((counted() + floor(id)) * .5)); }
fn pulse(id: f32) -> f32 { return frame.beat.x * takes_turn(id); }

// How bright a lamp that follows the bass is now: the lamp itself and its likeness in the pane.
fn lampglow() -> f32 { return .6 + .8 * frame.sound.x + .2 * frame.hits.x; }

fn turn2(a: f32) -> mat2x2f { return mat2x2f(cos(a), sin(a), -sin(a), cos(a)); }

// Draft: who waits breathes, and shifts the weight from leg to leg.
fn folk_sway(c: Corner, high: f32) -> vec3f {
    let own_ = c.stuff.w * 40.;
    return vec3f(.016 * sin(swing(.5) + own_), 0., .006 * sin(swing(.33) + own_ * 3.)) * saturate(high);
}

fn folk_body(c: Corner) -> vec3f {
    let own_ = c.stuff.w * 40.;
    let chest = smoothstep(.8, 1.25, c.raw.y) * smoothstep(1.55, 1.3, c.raw.y);
    let breath = .007 * sin(swing(1.6) + own_) * chest;
    let bob = .01 * heard(c.stuff.w, 0.) * saturate(c.raw.y);
    return folk_sway(c, c.raw.y) + vec3f(c.raw.x * breath * 4., bob, breath * sign(c.raw.z));
}

// The head (its mesh stands on the neck) turns to the train as it comes.
fn folk_head(c: Corner, x: f32) -> vec3f {
    let own_ = c.stuff.w * 40.;
    let faces = c.home.w;
    let near_ = smoothstep(34., 12., abs(x));
    let to = clamp(atan2(-(x + c.at.x), -c.at.z) - faces, -.9, .9);
    let idle = .35 * sin(swing(.21) + own_) * sin(swing(.13) + own_ * 2.);
    let turn = faces + mix(idle, to, near_ * .85);
    let q = c.raw;
    let turned_ = vec3f(q.x * cos(turn) + q.z * sin(turn), q.y, q.z * cos(turn) - q.x * sin(turn));
    let before = vec3f(q.x * cos(faces) + q.z * sin(faces), q.y, q.z * cos(faces) - q.x * sin(faces));
    let bob = .01 * heard(c.stuff.w, 0.);
    return turned_ - before + folk_sway(c, 1.) + vec3f(0., bob + .004 * sin(swing(1.6) + own_), 0.);
}

fn bend(at: vec3f, c: Corner) -> vec3f {
    let world = min(u32(max(c.home.y, 0.)), WORLDS - 1u);
    var p = at;
    switch u32(c.home.x) {
        case 0u: {
            // Aboard (world -1); or a world's ground that rides along and sinks where it ends.
            if c.home.y >= 0. {
                let w = weights(p.x);
                let sea = of_world(w, COAST);
                // Up to the sea the street stays whole and ends in the quay's wall.
                let gone = saturate(1. - of_world(w, world) - sea);
                p.y -= gone * gone * 60. + select(0., 60., sea > .5);
            }
            return p;
        }
        case 2u: {
            // The nearer platform of the two: a thing cannot be at both.
            let two = frame.own[PLATFORMS];
            let x = select(two.y, two.x, abs(two.x) < abs(two.y));
            p.x += x;
            // Open to the sea, the plane and the woods.
            let there = weights(x);
            let seaside = of_world(there, COAST) + of_world(there, NEON) + of_world(there, GHOST) + of_world(there, FAIR) > .5;
            if (c.home.z == 1. && seaside) || (c.home.z == 2. && !seaside) { p.y -= 60.; }
            if c.home.z == 3. { return p + folk_body(c); }
            if c.home.z == 4. { return p + folk_head(c, x); }
            if c.stuff.w > 0. { p.y += .02 * heard(c.stuff.w, 0.) * max(c.raw.y, 0.); }
            return p;
        }
        case 3u: {
            // Drives; its way in TURN is a whole number of rounds of its world.
            let x = near(c.hub.x + c.home.z * frame.own[0].w);
            p.x += x - c.hub.x;
            p.y -= (1. - smoothstep(.75, 1., of_world(weights(x), world))) * 40.;
            return p;
        }
        default: {}
    }

    let x = near(c.hub.x);
    p.x += x - c.hub.x;
    if c.home.y < 0. {
        // A mast: none where a platform is.
        let two = frame.own[PLATFORMS];
        p.y -= select(0., 60., min(abs(x - two.x), abs(x - two.y)) < 27.);
        // Nor before the sea.
        p.y -= select(0., 60., of_world(weights(x), COAST) > .5);
        return p;
    }
    return worlds_bend(world, p, c, x, of_world(weights(x), world));
}

// ---- surfaces -----------------------------------------------------------------------------

// Fine unevenness: turns the normal by the slope of the noise at `p`.
fn uneven(n: vec3f, p: vec3f, much: f32) -> vec3f {
    let i = floor(p);
    return tilted(n, cell_slope(i, i + vec3f(1, 0, 0), p - i), much);
}
// The same along the track, see `ringed`.
fn uneven_ring(n: vec3f, p: vec3f, much: f32, ring: vec3f) -> vec3f {
    return tilted(n, ringed_slope(p, ring), much);
}
fn tilted(n: vec3f, g: vec3f, much: f32) -> vec3f {
    return normalize(n - (g - n * dot(g, n)) * much * .05);
}

// Rough timber: beams in the mine.
fn wood(p: Point, plain: Stuff) -> Stuff {
    var s = plain;
    let q = p.raw + p.stuff.w * 7.;
    let lines = noise(vec3f(q.x * 1.6, q.y * 34., q.z * 34.));
    let rings = noise(vec3f(q.x * .5, q.y * 7. + noise(q * 2.) * 1.5, q.z * 7.));
    s.colour *= .55 + .55 * lines + .5 * smoothstep(.35, .75, rings);
    s.rough = saturate(s.rough + .22 * (lines - .5));
    return s;
}

// The normal of what is seen from its front only. At the edge of a fold or a round it is
// guessed a little beyond it: there it stops, instead of catching light from behind.
fn shown(p: Point) -> vec3f {
    let v = normalize(frame.at - p.at);
    let n = normalize(p.normal);
    return normalize(n - v * min(dot(n, v), 0.));
}

// Smooth noise on a plane, another for each `layer`: half the work of `noise`.
fn grain(p: vec2f, layer: f32) -> f32 {
    let i = vec3f(floor(p), layer * 17.);
    let share = fract(p);
    let f = share * share * (3. - 2. * share);
    return mix(mix(hash3(i), hash3(i + vec3f(1, 0, 0)), f.x), mix(hash3(i + vec3f(0, 1, 0)), hash3(i + vec3f(1, 1, 0)), f.x), f.y);
}

// Planed wood. `uv` (see `Kit::wood`): which way the grain runs, along x, y or z, and a seed.
fn planed(p: Point, plain: Stuff) -> Stuff {
    var s = plain;
    let way = u32(p.uv.x + .5);
    var q = select(select(p.raw, p.raw.zxy, way == 2u), p.raw.yzx, way == 1u);
    q += p.uv.y * vec3f(17., 9., 5.);
    // Along the grain and across it: a board's faces turn about the first.
    let f = vec2f(q.x, q.y + q.z * .8);
    // Years as rings that wander, fibres along them, and pores as fine as the eye can follow.
    let wander = sin(f.x * 1.9 + p.uv.y * 40.) * sin(f.x * 4.3 + f.y * 5.) * .5 + .5;
    let rings = grain(vec2f(f.x * .5, f.y * 13. + wander * 1.6), 1.);
    let fibres = grain(f * vec2f(2.6, 70.), 2.);
    let seen = saturate(1.6 - pixel(p.at) * 700.);
    var pores = .5;
    if seen > 0. { pores = mix(.5, grain(f * vec2f(14., 420.), 3.), seen); }
    s.colour *= .62 + .5 * smoothstep(.3, .8, rings) + .36 * (fibres - .5) + .2 * wander;
    s.colour *= 1. - .3 * smoothstep(.62, .8, pores);
    s.rough = saturate(s.rough + .16 * (fibres - .5) + .1 * (pores - .5));
    // The cup's soft shadow on the table, away from the lamp: the same in every quality.
    if abs(p.at.y - CUP.y) < .004 {
        let off = (p.at.xz - CUP.xz - vec2f(-.11, 0.)) / vec2f(1.8, 1.);
        s.colour *= 1. - .6 * (1. - smoothstep(.03, .13, length(off)));
    }
    return s;
}

// A thing of a world wears the mood's colour; what is aboard keeps its own.
fn surface(p: Point) -> Stuff {
    var s = material(p);
    if p.home.y >= 0. {
        // A world that comes apart stays outside: nothing of it shows within the wall.
        if p.at.z > WALL { discard; }
        s.colour *= mix(vec3f(1.), tint(), .5);
        s.glow *= tint();
    } else {
        // Light thrown back reaches no crease either.
        s.glow *= p.open;
        s.normal = shown(p);
    }
    return s;
}

fn material(p: Point) -> Stuff {
    let base = p.tint.rgb * p.paint;
    let plain = Stuff(base, p.tint.w, p.stuff.x, base * p.stuff.y, p.normal);
    var s = plain;
    // The signs' pictures have the ids below `COVER`, the song's.
    // Both pictures are read before the ways part: the sampler needs that.
    let two = frame.own[PLATFORMS];
    let slot = select(two.w, two.z, abs(two.x) < abs(two.y));
    let sign = picture(u32(max(slot, 0.)), vec2f(p.raw.x / SIGN.x + .5, .5 - p.raw.y / SIGN.y)).rgb;
    let cover_ = picture(COVER, vec2f(p.raw.x, -p.raw.y) / max(p.stuff.w, .1) + .5).rgb;

    switch u32(p.stuff.z + .5) {
        case LOOK_WOOD: { return wood(p, plain); }
        case LOOK_PLANED: { return planed(p, plain); }
        case LOOK_CLOTH: {
            // Velvet: a sheen where it is seen from the side. The folds' valleys lie dark by
            // themselves (`Corner::open`).
            let v = normalize(frame.at - p.at);
            s.colour *= 1.7;
            s.glow = s.colour * pow(saturate(1. - abs(dot(normalize(s.normal), v))), 3.) * .2;
        }
        case LOOK_CONCRETE: {
            let q = vec3f(p.at.x + frame.own[0].y, p.at.yz);
            let joint = max(smoothstep(.985, 1., abs(fract(q.x / 3.) * 2. - 1.)), smoothstep(.97, 1., abs(fract(q.y / .9) * 2. - 1.)) * .6);
            s.colour *= (.75 + .5 * ringed_fbm(q * 1.7, RING * 1.7)) * (1. - .6 * joint);
            s.rough = .55 + .4 * ringed_fbm(q * .9, RING * .9);
        }
        case LOOK_SIGN: { s.colour = sign * step(-.5, slot); s.glow = s.colour * (.55 + .25 * frame.sound.w); }
        case LOOK_LOW: { s.glow *= lampglow(); }
        case LOOK_MID: { s.glow *= .75 + .6 * frame.sound.y; }
        case LOOK_HIGH: { s.glow *= .35 + 2.4 * frame.sound.z; }
        case LOOK_BOARD: {
            let ink = board(p.raw.xy, p.stuff.w);
            s.colour = base * ink;
            s.glow *= ink * (.75 + .6 * frame.sound.y);
        }
        case LOOK_POSTER: { s.colour = cover_ * .8; s.glow = cover_ * .16; }
        case LOOK_HOUSE: { return house(p, plain); }
        case LOOK_STREET: { return street(p, plain); }
        case LOOK_ROCK: { return rock(p, plain); }
        case LOOK_CRYSTAL: { return crystal(p, plain); }
        case LOOK_BOULDER: { return boulder(p, plain); }
        case LOOK_CLIFF: { return cliff(p, plain); }
        case LOOK_BLADE: { return blade(p, plain); }
        case LOOK_GULL: { return feathers(p, plain); }
        case LOOK_WINDOW: { return window(p, plain); }
        case LOOK_PLANE: { return plane(p, plain); }
        case LOOK_SUMMIT: { return summit(p, plain); }
        case LOOK_COLUMN: { return column(p, plain); }
        case LOOK_GEM: { return gem(p, plain); }
        case LOOK_GATE: { return gate(p, plain); }
        case LOOK_TUBE: { return tube_(p, plain); }
        case LOOK_BARK: { return bark(p, plain); }
        case LOOK_SOIL: { return soil(p, plain); }
        case LOOK_STONE: { return headstone(p, plain); }
        case LOOK_MANOR: { return manor(p, plain); }
        case LOOK_FLAME: { return flame(p, plain); }
        case LOOK_EYE: { return eye_(p, plain); }
        case LOOK_RAVEN: { return raven(p, plain); }
        case LOOK_MEADOW: { return meadow(p, plain); }
        case LOOK_PAINT: { return paint(p, plain); }
        case LOOK_CANVAS: { return canvas(p, plain); }
        case LOOK_BULB: { return lightbulb(p, plain); }
        case LOOK_LEAF: { return leaf(p, plain); }
        case LOOK_MODEL: { return studio_look(p, plain); }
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

// What the pane throws back of the lamp.
const LIKENESS = .06;
// And of the light that falls on its shade from elsewhere, as a share of its glow.
const LIT = .18;

// The window pane: a faint mirror of the lamp, streaks, and drops when the city is wet.
fn sheet(p: Point) -> vec4f {
    // The pane, and the woods' shades (read after it: `shade_` takes no picture).
    if u32(p.stuff.z + .5) == LOOK_SHADE { return shade_(p); }
    let u = p.raw.xy;
    let v = normalize(p.at - frame.at);
    // Where the look, thrown back by the pane, meets the lamp on the table.
    let back = frame.at + v * ((-1.77 - frame.at.z) / v.z);
    let lamp = back.xy + (v.xy / -v.z) * .32 - vec2f(1.08, -.66);
    // Its shade, narrow above and wide below, and the stem under it.
    let half_ = mix(.13, .062, saturate(lamp.y / .14 + .5));
    let hood = smoothstep(.012, -.012, abs(lamp.x) - half_) * smoothstep(.012, -.012, abs(lamp.y) - .07);
    let stem = smoothstep(.016, .006, abs(lamp.x)) * step(-.2, lamp.y) * step(lamp.y, -.07);
    var shine_ = vec3f(1., .42, .1) * (hood * (.7 - 2.5 * lamp.y) + .6 * stem) * LIKENESS * (lampglow() + LIT);
    let slant = u.x + u.y * .35;
    shine_ += vec3f(.5, .6, .8) * (smoothstep(.12, 0., abs(slant + .75)) + smoothstep(.04, 0., abs(slant + .5))) * .006;

    let wet = worlds_wet(weights(0.));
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
    return worlds_sky(way, weights(way.x * 60.)) * tint();
}

fn glance(way: vec3f) -> vec3f {
    return worlds_glance(way, weights(0.));
}

// ---- dust, sparks, rain ----------------------------------------------------------------------

// Metres of the track that the sparks fill: a whole part of WAY.
const DUST = 65.625;

// One of them as the worlds see it: its number and chance, its place along the track, how
// loud its band is, whether it glows hot, was just struck by the hi-hat, is in a hall.
struct Grain { n: f32, r: vec3f, x: f32, high: f32, hot: f32, struck: f32, hall: f32 }

fn spark(i: u32) -> Spark {
    let n = f32(i);
    let r = vec3f(hash1(n), hash1(n + .31), hash1(n + .67));
    let depth = -2.6 - r.z * 30.;
    let x = (fract(r.x - frame.own[0].y / DUST) - .5) * DUST;
    let w = weights(x);
    let high = heard(.6 + .4 * r.y, -depth * .012);
    var s: Spark;
    s.at = vec3f(x + sin(swing(.5) + n) * .4, (r.y - .42) * 15. + sin(swing(.7) + n * 1.7) * .4, depth);
    let hot = step(.55, hash1(n + .11));
    s.size = (.018 + .02 * r.x) * (1. + 1.4 * high * hot);
    // The hi-hat catches a few drops of rain, embers and grains.
    let struck = frame.hits.z * step(.85, hash1(n + counted() * .37));
    // None in a station's hall.
    let two = frame.own[PLATFORMS];
    let hall = step(min(abs(x - two.x), abs(x - two.y)), HALF) * step(depth, -3.) * step(-9., depth);
    let g = Grain(n, r, x, high, hot, struck, hall);
    s.colour = worlds_spark(g, w);
    s.size *= 1. - hall;
    s.size *= step(.05, worlds_most(w));
    s = worlds_drift(s, g, w);
    s.colour *= tint();
    return s;
}
