// Neon grid (draft). A dark glossy plane ruled with light; what it mirrors is worked out
// from the numbers the things stand by (`neon.rs`): mountains, columns, gates, the sun.

const neon_wet = 0.;
// `Kind::Neon`.
const NEON = 4u;

const CYAN = vec3f(.03, .72, 1.);
const PINK = vec3f(1., .06, .46);
const VIOLET = vec3f(.3, .08, 1.);
const AMBER = vec3f(1., .42, .06);
const SUNWAY = vec3f(.17, .112, -.979);
const SUNSIZE = .098;

fn neon_hue(seed: f32) -> vec3f {
    if seed < .4 { return CYAN; }
    if seed < .72 { return PINK; }
    return VIOLET;
}

// Metres along the track within PERIOD.
fn tracked(x: f32) -> f32 { return x + frame.own[0].x; }

// The plane's swell: the bass rolls away from the track.
fn swell(x: f32, z: f32) -> f32 {
    let far = -z;
    let ramp = smoothstep(17., 42., far) * smoothstep(150., 70., far);
    if ramp <= 0. { return 0.; }
    let ago = (far - 17.) / 48.;
    let turn = 2. * PI / PERIOD;
    let low = heard(.06, ago);
    let mid = heard(.5, ago);
    return ramp * (2.3 * low * (.55 + .45 * sin(far * .19 + x * turn * 6.))
        + 1.3 * mid * sin(x * turn * 17. + far * .07) * sin(far * .11)) - .9 * ramp;
}

fn neon_bend(at: vec3f, c: Corner, x: f32, w: f32) -> vec3f {
    var p = at;
    // The ground and what stands on it: the ground place by place, things as a whole.
    let grounded = c.home.z < 0.;
    let there = select(w, of_world(weights(p.x), NEON), grounded);
    let gone = 1. - smoothstep(.1, .9, there);
    p.y -= gone * gone * 80.;
    if u32(c.stuff.z + .5) == LOOK_PLANE {
        p.y += swell(tracked(p.x), p.z);
        return p;
    }
    // Nothing of the edge stands in a platform.
    let two = frame.own[PLATFORMS];
    if p.z > -10. && min(abs(x - two.x), abs(x - two.y)) < 27. { p.y -= 60.; }
    if c.home.z == 2. {
        // A crystal floats, turns and rises with its band.
        let seed = c.stuff.w;
        let mid = c.hub;
        var d = p - vec3f(x, mid.y, mid.z);
        let xz = turn2(swing(.5) + seed * 6.28) * d.xz;
        d = vec3f(xz.x, d.y, xz.y);
        let rise = 1.4 * heard(seed, 0.) + .2 * sin(swing(.8) + seed * 30.);
        p = vec3f(x, mid.y + rise, mid.z) + d;
    }
    return p;
}

// ---- the sky --------------------------------------------------------------------------------

// Radians under one pixel.
fn pixel_angle() -> f32 { return pixel(frame.at + vec3f(0., 0., -1.)); }

fn neon_air(y: f32) -> vec3f {
    let h = max(y, 0.);
    var c = mix(vec3f(.17, .012, .135), vec3f(.028, .006, .092), smoothstep(0., .12, h));
    c = mix(c, vec3f(.0025, .003, .022), smoothstep(.08, .34, h));
    // A thin warm seam on the horizon.
    c += vec3f(.55, .09, .14) * exp(-abs(y) * 46.) * (.8 + .5 * frame.sound.x + 1.2 * glory());
    return c;
}

// The sun as the plane mirrors it: its discs alone, drawn wide, for nothing fine holds there.
fn sun_seen(way: vec3f) -> vec3f {
    // Drawn out into a path of light towards the eye.
    let off = way - SUNWAY;
    let across = abs(off.x) / SUNSIZE;
    let along = exp(-off.y * off.y * 45.);
    if across > 2.5 { return vec3f(0.); }
    let warm = mix(vec3f(1.5, .07, .24), vec3f(2., .85, .3), smoothstep(.6, .0, across));
    return warm * smoothstep(1., .25, across) * along * .42 + PINK * exp(-across * across * 1.2) * along * .1;
}

// The sun of layers: discs one inside the other, resting on each other, a ring of the
// spectrum round them and a thin orbit.
fn neon_sun(way: vec3f, under: vec3f) -> vec3f {
    var c = under;
    let right = normalize(cross(SUNWAY, vec3f(0., 1., 0.)));
    let up = cross(right, SUNWAY);
    if dot(way, SUNWAY) < .8 { return c; }
    let q = vec2f(dot(way, right), dot(way, up));
    let r = length(q);
    let aa = pixel_angle();
    let low = frame.sound.x;
    c += mix(PINK, VIOLET, smoothstep(.1, .3, r)) * exp(-r * r * 38.) * (.1 + .05 * low + .12 * glory());

    // Ticks of the spectrum: lows at the foot, highs at the head, the same both sides.
    let around = abs(atan2(q.x, -q.y)) / PI;
    let ticks = 34.;
    let k = floor(around * ticks);
    let long = SUNSIZE * (.07 + .5 * heard((k + .5) / ticks, 0.));
    let off = (fract(around * ticks) - .5) * PI / ticks * r;
    let tick = stripe(off, .0021, aa) * smoothstep(SUNSIZE * 1.15 - aa, SUNSIZE * 1.15 + aa, r)
        * smoothstep(SUNSIZE * 1.15 + long + aa, SUNSIZE * 1.15 + long - aa, r);
    c += mix(VIOLET, PINK, saturate(1. - around * 1.3)) * tick * 1.1;

    let layers = array<vec3f, 5>(vec3f(.19, .012, .2), vec3f(.55, .015, .24), vec3f(1.1, .075, .19), vec3f(1.7, .36, .07), vec3f(2.4, 1.45, .6));
    for (var i = 0u; i < 5u; i++) {
        let n = f32(i);
        let size = SUNSIZE * (1. - n * .175);
        // Each rests a little above the bottom of the one before.
        let mid = vec2f(0., -(SUNSIZE - size) * .78);
        let d = length(q - mid) - size;
        let inside = smoothstep(aa, -aa, d);
        let lift = saturate((q.y - mid.y) / size * .5 + .5);
        var tone = layers[i] * (.62 + .55 * lift);
        // Each layer breathes with its own band.
        tone *= .85 + .3 * heard(.1 + .2 * n, 0.);
        c = mix(c, tone, inside);
        c += layers[i] * stripe(d, .0012, aa) * 1.6 + layers[i] * exp(-d * d * 90000.) * .12 * step(0., d);
    }
    // Thin gaps across the lower half, as if cut into slices that drift down.
    let rows = (q.y + SUNSIZE) / .019 + rounds(.12);
    let cut = stripe((fract(rows) - .5) * .019, .0016 * saturate(-q.y / SUNSIZE * 1.6 + .25), aa);
    c = mix(c, under, cut * smoothstep(aa, -aa, r - SUNSIZE));

    // The orbit: before the discs below their middle, behind them above.
    let tilted_ = turn2(-.2) * q;
    let flat_ = tilted_ * vec2f(1., 4.4);
    let off_ = (length(flat_) - SUNSIZE * 1.85) / max(length(vec2f(flat_.x, flat_.y * 4.4)) / max(length(flat_), 1e-4), 1.);
    let front = tilted_.y < 0. || r > SUNSIZE;
    if front {
        c += CYAN * stripe(off_, .0007, aa) * 1.3;
        let a = swing(.11);
        let moon = vec2f(cos(a) * SUNSIZE * 1.85, sin(a) * SUNSIZE * 1.85 / 4.4);
        c += vec3f(.8, 1.4, 1.8) * smoothstep(.0055 + aa, .0055 - aa, length(tilted_ - moon));
    }
    return c;
}

fn neon_sky(way: vec3f) -> vec3f {
    let y = way.y;
    var c = neon_air(y);
    c += stars(way) * .3 * smoothstep(.07, .28, y);
    c = neon_sun(way, c);
    // Thin banks of haze across the sun.
    let drift = sin(swing(.05));
    let band = fbm(vec3f(way.x * 3.5 + drift, y * 60., 3.));
    let lies = exp(-pow((y - .07) * 17., 2.));
    c = mix(c, vec3f(.11, .012, .12), smoothstep(.55, .75, band) * lies * .7);
    return c;
}

fn neon_glance(way: vec3f) -> vec3f {
    let s = max(dot(way, SUNWAY), 0.);
    return neon_air(abs(way.y)) + PINK * pow(s, 60.) * .7;
}

// ---- mountains ------------------------------------------------------------------------------

// `ridge` of `neon.rs`.
fn crest(k: u32, x: f32, high: f32) -> f32 {
    let turn = x * 2. * PI / PERIOD;
    let shift = f32(k) * 2.1;
    let broad = .5 + .5 * sin(3. * turn + shift);
    let peaks = 1. - abs(sin(7. * turn + shift * 2.));
    let jags = 1. - abs(sin(17. * turn + shift * 3.));
    return high * (.12 + .3 * broad + .4 * peaks * peaks + .18 * jags);
}

// How much of a pixel `foot` metres wide the lines every `cell` metres cover, `at` in cells.
fn ruled(at: f32, cell: f32, half_: f32, foot: f32) -> f32 {
    let off = (fract(at + .5) - .5) * cell;
    return mix(stripe(off, half_, foot), 2. * half_ / cell, smoothstep(.2, .55, foot / cell));
}

fn summit(p: Point, plain: Stuff) -> Stuff {
    var s = plain;
    let far_ = p.home.w;
    let v = normalize(p.at - frame.at);
    let facing = abs(dot(normalize(p.normal), v));
    let foot = pixel(p.at) / max(sqrt(facing), .3);
    let row = p.uv.y;
    let half_ = .07 + .03 * far_;
    let wire = max(max(ruled(p.uv.x, WIRE, half_, foot), ruled(row, 7., half_, foot)),
        ruled(p.uv.x - row, 5., half_ * .8, foot) * .7);
    let ridge_ = stripe((row - 5.) * 6., .22 + .1 * far_, foot * 1.4);
    let up = saturate(row / 5.);
    // Violet at the foot, cyan towards the crest; the bass runs up the wire.
    let hue = mix(VIOLET, CYAN, smoothstep(.35, .95, up));
    let band = fract(floor(p.uv.x) * .137 + far_ * .5);
    let run = heard(.05, (1. - up) * .35 + .1 * far_);
    let much = (.12 + .55 * up * up) * (.55 + 1.3 * run + .5 * glory());
    s.colour = vec3f(.014, .008, .035);
    s.rough = .8;
    s.glow = hue * wire * much * (1. - .35 * far_)
        + PINK * ridge_ * (.6 + 1.5 * heard(band, 0.) + 1.2 * glory()) * (1. - .3 * far_);
    // A breath of light on the faces, stronger on top.
    s.glow += mix(vec3f(.012, .002, .03), vec3f(.05, .006, .09), up) * (.6 + .8 * frame.sound.x);
    return s;
}

// ---- the things ------------------------------------------------------------------------------

// The level of a column's band, a little later the farther it is.
fn level(seed: f32, far: f32) -> f32 { return .12 + .88 * heard(seed, far * .003); }

fn column(p: Point, plain: Stuff) -> Stuff {
    var s = plain;
    s.colour = vec3f(.09, .07, .18);
    if abs(p.normal.y) > .5 { return s; }
    let seed = p.stuff.w;
    let high = p.home.w;
    let front = abs(p.normal.z) > .5;
    let across = select(p.raw.z, p.raw.x, front);
    let wide = 1.3 - .15 * step(45., -p.at.z) - .15 * step(80., -p.at.z);
    let foot = pixel(p.at);
    let h = p.at.y - FLOOR;
    let hue = neon_hue(fract(seed * 5.3));
    let loud = level(seed, -p.at.z) * high;
    // Slits of light one above the other, lit as far as the band is loud.
    let step_ = .62;
    let slit = ruled(h / step_ - .5, step_, .19, foot);
    let core = smoothstep(.34, .34 - foot / wide, abs(across));
    let lit_ = smoothstep(loud + .25, loud - .25, h) * step(0., h);
    let tip = exp(-pow((h - loud) * 2.4, 2.));
    let edge = stripe((.5 - abs(across) - .03) * wide, .025, foot);
    var glow = hue * slit * core * (lit_ * (.45 + 1.3 * h / high) + tip * 1.6);
    glow += hue * edge * (.55 + .5 * step(h, loud));
    // The slits not lit glimmer, and a sheen climbs the glass towards the cap.
    glow += hue * (slit * core * .035 + .012 + .05 * pow(saturate(h / high), 3.));
    s.glow = glow * select(.55, 1., front);
    return s;
}

fn gem(p: Point, plain: Stuff) -> Stuff {
    var s = plain;
    let seed = p.stuff.w;
    let hue = neon_hue(fract(seed * 5.3));
    let v = normalize(frame.at - p.at);
    let edge = pow(1. - saturate(dot(normalize(p.normal), v)), 2.);
    let loud = heard(seed, -p.at.z * .003);
    s.colour = hue * .06;
    s.rough = .12;
    s.metal = .8;
    s.glow = hue * (.12 + 1.5 * loud * loud + 1.1 * edge);
    return s;
}

// How far `q` is outside the gate's eight corners, radius `r`.
fn octagon(q: vec2f, r: f32) -> f32 {
    let a = abs(q);
    return max(dot(a, vec2f(.92388, .38268)), dot(a, vec2f(.38268, .92388))) - r * .92388;
}

fn gate_hue(seed: f32) -> vec3f { return mix(CYAN, PINK, step(.5, seed)); }

fn gate(p: Point, plain: Stuff) -> Stuff {
    var s = plain;
    s.colour = vec3f(.015, .012, .03);
    let d = octagon(p.raw.xy, GATE.w);
    let foot = pixel(p.at) * 1.2;
    let hue = gate_hue(p.stuff.w);
    let face = abs(p.normal.z);
    // Two lines on the face, one round the inside.
    let lines = stripe(d + .09, .035, foot) + stripe(d + .41, .022, foot) * .7;
    // A light that runs round, once in four beats.
    let around = atan2(p.raw.x, p.raw.y) / (2. * PI);
    let run = fract(around - moves() * frame.beat.z * .25 + p.stuff.w);
    let runs = exp(-run * 6.) * (.3 + 1.8 * frame.sound.x);
    s.glow = hue * lines * (.9 + 2.4 * runs) * step(.6, face) + hue * (1. - step(.6, face)) * (.04 + .2 * runs);
    return s;
}

fn tube_(p: Point, plain: Stuff) -> Stuff {
    var s = plain;
    let seed = p.stuff.w;
    let hue = select(gate_hue(1. - seed), CYAN, seed == .1);
    s.glow = hue * (.35 + .9 * heard(.45, abs(p.at.x) * .01) + .2 * frame.sound.x);
    return s;
}

// ---- the plane -------------------------------------------------------------------------------

// A column of one row as the plane mirrors it, over what is seen behind it.
fn row_seen(at: vec3f, way: vec3f, row: vec3f, high: vec2f, k: f32, under: vec3f) -> vec3f {
    let t = (row.x - at.z) / min(way.z, -1e-3);
    if t <= 0. { return under; }
    let hit = at + way * t;
    let count = round(PERIOD / row.y);
    let off = fract((tracked(hit.x) - row.z) / row.y + .5) - .5;
    let n = again(floor((tracked(hit.x) - row.z) / row.y + .5), count);
    let dx = off * row.y;
    let tall = FLOOR + high.x + high.y * fract(n * .618034);
    let wide = .65 - .07 * k;
    // Rough: the farther the ray, the softer the edges.
    let soft = .08 + t * .006;
    let cover = smoothstep(wide + soft, wide - soft, abs(dx)) * smoothstep(tall + soft * 4., tall - soft * 4., hit.y);
    if cover <= 0. { return under; }
    let seed = fract(n * .381966 + k * .27);
    let hue = neon_hue(fract(seed * 5.3));
    let h = hit.y - FLOOR;
    let loud = level(seed, -row.x) * (tall - FLOOR);
    let lit_ = smoothstep(loud + .8, loud - .8, h) * step(abs(dx), wide * .7);
    let edge = exp(-pow((abs(dx) - wide) / soft, 2.));
    let colour = vec3f(.004) + hue * (lit_ * (.22 + .65 * h / (tall - FLOOR)) + edge * .3);
    return mix(under, colour, cover);
}

fn gates_seen(at: vec3f, way: vec3f, under: vec3f) -> vec3f {
    let t = (GATE.x - at.z) / min(way.z, -1e-3);
    if t <= 0. { return under; }
    let hit = at + way * t;
    let n = floor((tracked(hit.x) - GATE.z) / GATE.y + .5);
    let q = vec2f(tracked(hit.x) - GATE.z - n * GATE.y, hit.y - FLOOR - GATE_UP);
    let d = octagon(q, GATE.w);
    let soft = .1 + t * .007;
    let frame_ = smoothstep(soft, -soft, d) * smoothstep(-soft, soft, d + .55);
    let seed = fract(again(n, round(PERIOD / GATE.y)) * .618034);
    return mix(under, vec3f(.004), frame_) + gate_hue(seed) * exp(-pow((d + .1) / (soft + .05), 2.)) * .8;
}

fn range_seen(at: vec3f, way: vec3f, k: u32, range: vec2f, under: vec3f) -> vec3f {
    let t = (range.x - at.z) / min(way.z, -1e-3);
    if t <= 0. { return under; }
    let hit = at + way * t;
    let top = FLOOR - .4 + crest(k, tracked(hit.x), range.y);
    let soft = .2 + t * .004;
    let cover = smoothstep(top + soft, top - soft, hit.y);
    let edge = exp(-pow((hit.y - top) / (soft * 2.), 2.));
    let up = saturate((hit.y - FLOOR) / range.y);
    // The wire in the mirror: only the lines that run up and down, drawn out.
    let wire = ruled(tracked(hit.x) / WIRE, WIRE, .1, soft * 3.) * up * 1.6;
    let dim = 1. - .35 * f32(k);
    let body = vec3f(.012, .003, .03) + mix(VIOLET, CYAN, up) * wire * dim;
    return mix(under, body, cover) + PINK * edge * .1 * dim;
}

fn plane(p: Point, plain: Stuff) -> Stuff {
    var s = plain;
    let x = tracked(p.at.x);
    // Metres along the way, the same again every WAY: the ruling rides under the train.
    let q = vec2f(p.at.x + frame.own[0].y, p.at.z);
    let v = normalize(p.at - frame.at);
    let far = distance(p.at, frame.at);
    // The swell's slope, and a fine unevenness that draws the mirrored lights out.
    let dx = swell(x + .8, p.at.z) - swell(x - .8, p.at.z);
    let dz = swell(x, p.at.z + .8) - swell(x, p.at.z - .8);
    let smooth_ = normalize(vec3f(-dx / 1.6 * .3, 1., -dz / 1.6 * .3));
    var n = smooth_;
    let near = 1. - smoothstep(60., 150., far);
    let ripple = vec2f(ringed(vec3f(q.x * .9, q.y * .35, .5), RING * .9), ringed(vec3f(q.x * .35, q.y * 1.3, 4.5), RING * .35)) - .5;
    n = normalize(n + vec3f(ripple.x, 0., ripple.y) * .02 * near);
    let facing = max(-dot(v, n), .015);

    // Metres of the plane under a pixel, along x and along z.
    let flat_ = normalize(v.xz);
    let px = pixel(p.at) * 1.1;
    let wx = px * length(vec2f(flat_.y, flat_.x / facing));
    let wz = px * length(vec2f(flat_.x, flat_.y / facing));
    const CELL = 6.;
    let lines_z = ruled(q.x / CELL, CELL, .055, wx);
    let lines_x = ruled(q.y / CELL, CELL, .055, wz);
    let off_x = (fract(q.x / CELL + .5) - .5) * CELL;
    let off_z = (fract(q.y / CELL + .5) - .5) * CELL;
    let halo = exp(-off_x * off_x / (.12 + wx * wx)) / (1. + 2.5 * wx)
        + exp(-off_z * off_z / (.12 + wz * wz)) / (1. + 2.5 * wz);

    let out_ = -p.at.z;
    let low = heard(.05, max(out_, 0.) / 55.);
    let tone = mix(PINK, VIOLET, smoothstep(10., 120., out_));
    let cool = mix(CYAN, VIOLET, smoothstep(90., 240., out_));
    let fade = 1. - .55 * smoothstep(90., 300., far);
    var glow = tone * lines_x * (.42 + 1.5 * low * low) + cool * lines_z * (.45 + .9 * low);
    glow += mix(tone, cool, .5) * halo * (.025 + .07 * low);

    // The bass as comets along the lines that run away, one every two beats; neighbours
    // take turns.
    let line = again(floor(q.x / CELL + .5), WAY / CELL);
    let phase = fract(frame.beat.z * .5 - out_ / 66. + .5 * step(.5, fract(line * .5)) + .3 * hash1(line));
    let comet = exp(-phase * 11.) * smoothstep(0., .012, phase) * moves();
    glow += vec3f(.55, .9, 1.) * comet * (lines_z * 2.6 + exp(-off_x * off_x / (.05 + wx * wx)) / (1. + 3. * wx) * .25)
        * (.3 + 1.4 * frame.sound.x) * fade;
    // Across: a band of light that rolls outwards with each loud hit.
    let roll = heard(.04, max(out_ - 8., 0.) / 48.);
    glow += PINK * lines_x * pow(roll, 4.) * 1.6 * fade;

    // What the plane mirrors: bent by the swell and only a little by the ripple.
    var way = reflect(v, normalize(mix(smooth_, n, .16)));
    way.y = max(way.y, .004);
    way = normalize(way);
    var seen = neon_air(way.y);
    seen = range_seen(p.at, way, 1u, RANGE1, seen);
    seen = range_seen(p.at, way, 0u, RANGE0, seen);
    // The sun's path lies over the mountains' image: their shadow would read as holes.
    seen += sun_seen(way);
    seen = row_seen(p.at, way, ROW2, HIGH2, 2., seen);
    seen = row_seen(p.at, way, ROW1, HIGH1, 1., seen);
    seen = gates_seen(p.at, way, seen);
    seen = row_seen(p.at, way, ROW0, HIGH0, 0., seen);
    let shine_ = .16 + .72 * pow(1. - saturate(facing), 4.);

    s.colour = vec3f(.004, .003, .009);
    s.rough = .95;
    s.glow = glow * fade + seen * shine_;
    s.normal = n;
    return s;
}

// ---- sparks ------------------------------------------------------------------------------------

fn neon_spark(g: Grain) -> vec3f {
    return neon_hue(hash1(g.n + .4)) * (.12 + .5 * g.high * g.hot + 1.1 * g.struck);
}

// Motes of light that rise from the plane.
fn neon_drift(spark_: Spark, g: Grain) -> Spark {
    var s = spark_;
    let up = fract(g.r.y + rounds(.02 + .03 * g.r.x));
    s.at.y = FLOOR + up * 13.;
    s.size = (.012 + .03 * g.r.x * g.r.x) * sin(up * PI) * step(g.n, 1400.) * (1. - g.hall);
    return s;
}
