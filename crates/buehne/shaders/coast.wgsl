// Coast in the morning. own[DAWN].xyz: how much there is of each of the three mornings
// (`Dawn`: gold, pastel, clear). Between two coasts one becomes the other.

const coast_wet = 0.;

fn dawns() -> vec3f { return frame.own[DAWN].xyz; }
// Of three values, one a morning, what holds now.
fn told_by(gold: f32, pastel: f32, clear: f32) -> f32 { return dot(dawns(), vec3f(gold, pastel, clear)); }
fn mixed(gold: vec3f, pastel: vec3f, clear: vec3f) -> vec3f { return mat3x3f(gold, pastel, clear) * dawns(); }
// Metres along the track of what is at `x`.
fn abeam(x: f32) -> f32 { return x + frame.own[0].x; }

// How much `cape` (place, reach, wide) pushes the shore out at `x`.
fn cape(x: f32, cape_: vec3f) -> f32 {
    let off = (fract((x - cape_.x) / PERIOD + .5) - .5) * PERIOD / cape_.z;
    let o2 = off * off;
    return cape_.y * exp(-o2 * o2);
}
// As `shore` of `coast.rs`.
fn shore(x: f32) -> f32 {
    let turn = x * 2. * PI / PERIOD;
    let ragged = 9. * sin(3. * turn + 1.) + 5. * sin(7. * turn) + 2.5 * sin(17. * turn + 2.) + 3.5 * sin(41. * turn);
    return SHORE + ragged - cape(x, NEAR_CAPE) - cape(x, FAR_CAPE) - cape(x, vec3f(VILLAGE, BAY, BAY_WIDE));
}

// The wall between city and sea stands at its border, on the sea's side of it. `hub.x`: how
// far out; nothing where the border is not one of city and sea.
fn quay(at: vec3f, c: Corner, x: f32, border: u32) -> vec3f {
    let b = frame.own[1][border];
    let left = weights(b - HALFSPAN);
    let right = weights(b + HALFSPAN);
    var side = 0.;
    if of_world(left, CITY) > .5 && of_world(right, COAST) > .5 { side = 1.; }
    if of_world(left, COAST) > .5 && of_world(right, CITY) > .5 { side = -1.; }
    var p = at;
    p.x += b + side * c.hub.x - x;
    if side == 0. { p.y -= 300.; }
    return p;
}

fn coast_bend(at: vec3f, c: Corner, x: f32, w: f32) -> vec3f {
    var p = at;
    if c.home.z >= 3. { return quay(p, c, x, u32(c.home.z) - 3u); }
    // Nothing grows or stands where a platform is.
    let two = frame.own[PLATFORMS];
    if p.z > -10. && min(abs(x - two.x), abs(x - two.y)) < 27. { p.y -= 60.; }
    // The ground and what is built along it: each place by itself, or they come apart.
    var there = w;
    if c.home.z < 0. { there = of_world(weights(p.x), COAST); }
    // A window sinks with its house, not by its own place beside its middle.
    if c.home.z == 0. && c.home.w != 0. { there = of_world(weights(x - c.home.w), COAST); }
    let gone = 1. - smoothstep(.1, .9, there);
    p.y -= gone * gone * 70.;
    if c.home.z == 1. {
        // Marram in the breeze: the tips go farthest.
        let up = max(c.raw.y, 0.);
        let gust = sin(swing(1.9) + x * .35 + p.z * .2) * .6 + sin(swing(3.1) + c.home.w * 30. + x * .9) * .3;
        p.x += up * up * (.16 + gust * (.1 + .14 * frame.sound.y));
        p.z += up * up * gust * .06;
        // Without smoothed edges (LOW and PLAIN, which march no air either) a blade thinner
        // than a pixel falls into bright dots: none is left thinner (one of the usual size;
        // `tuft` tapers it).
        if frame.airsteps == 0u {
            let side = normalize(vec3f(-c.normal.z, 0., c.normal.x));
            let half = BLADE_HALF * (1. - c.uv.y * BLADE_TAPER);
            p += side * (c.uv.x * 2. - 1.) * max(.5 * pixel(p) - half, 0.);
        }
    }
    if c.home.z == 2. {
        // A gull: beats its wings, glides, circles; the highs make it livelier.
        let seed = c.home.w;
        let beat = sin(swing(7. + 2. * seed) + seed * 40.);
        let gliding = smoothstep(-.2, .5, sin(swing(.55) + seed * 17.));
        let tip = saturate(abs(c.raw.z) / .75);
        p.y += tip * (beat * .34 * (1. - gliding * .85) + .06) * (.8 + .4 * frame.sound.z);
        let a = swing(.22 + .1 * seed) + seed * 6.28;
        p += vec3f(cos(a) * 4.5, sin(a * 2.) * .8 + frame.sound.z * 1.2 * seed, sin(a) * 3.);
        // A fuller song brings more of them up over the edge.
        if seed > .3 { p.y -= (1. - smoothstep(seed * .7, seed * .7 + .25, frame.beat.w)) * 45.; }
    }
    return p;
}

// ---- what things are made of -------------------------------------------------------------

fn cliff(p: Point, plain: Stuff) -> Stuff {
    var s = plain;
    // By the way, not the land: `abeam` starts anew every PERIOD, which no noise does.
    let q = vec3f(p.at.x + frame.own[0].y, p.at.y, p.at.z);
    let fine = ringed(q * 1.6, RING * 1.6);
    let broad = ringed(q * .2, RING * .2);
    let lumps = ringed(q * .6, RING * .6);
    let far = distance(p.at, frame.at);
    // Rock in slanting beds, ochre and grey.
    let bed = noise(vec3f((p.at.y + broad * 5.) * .85, broad * 2., .5));
    var rock = mix(vec3f(.085, .062, .052), vec3f(.30, .21, .135), smoothstep(.25, .75, bed));
    rock *= .55 + .55 * fine + .4 * lumps;
    var n = uneven_ring(p.normal, q * vec3f(.8, 1.9, .8), 9. - 7. * smoothstep(.75, .95, p.normal.y), RING * .8);
    if far < 70. { n = uneven_ring(n, q * 3., 3. - 2. * smoothstep(.75, .95, p.normal.y), RING * 3.); }
    // Cracks and tufts for those close by.
    if far < 45. {
        let close = 1. - smoothstep(25., 45., far);
        n = uneven_ring(n, q * 8., 2.2 * close, RING * 8.);
        rock *= 1. + (ringed(q * vec3f(2.5, 6., 2.5), RING * 2.5) - .5) * .9 * close;
    }
    // Turf where it lies flat, thinning into bare earth.
    let level = smoothstep(.62, .86, p.normal.y + (lumps - .5) * .35);
    var turf = mix(vec3f(.08, .115, .03), vec3f(.25, .21, .07), smoothstep(.35, .7, broad + fine * .35 - .15));
    turf = mix(turf, vec3f(.26, .17, .085), smoothstep(.62, .75, ringed(q * .11 + 7., RING * .11)));
    turf *= .6 + .8 * fine;
    if far < 45. {
        let tufts = smoothstep(.4, .7, ringed(q * 2.3, RING * 2.3));
        turf = mix(turf, vec3f(.24, .18, .065), tufts * .7);
        turf *= .5 + ringed(q * 5., RING * 5.);
    }
    s.colour = mix(rock, turf, level);
    // Dark and glossy where the sea washes, white with lime above where birds sit.
    let top = mix(2.3 + lumps * 1.5, .5, smoothstep(.85, .97, p.normal.y)) + frame.sound.x;
    let wash = 1. - smoothstep(.2, top, p.at.y - SEA);
    s.colour = mix(s.colour, s.colour * .28, wash);
    s.colour += vec3f(.2) * step(.78, lumps) * step(.55, fine) * (1. - level) * smoothstep(3., 9., p.at.y - SEA);
    // Sand in the bay.
    let sandy = (1. - smoothstep(.7, 1.5, p.at.y - SEA + lumps - .5)) * smoothstep(.8, .95, p.normal.y);
    s.colour = mix(s.colour, vec3f(.45, .34, .2) * (.8 + .4 * fine) * (1. - .45 * wash), sandy);
    // The track's bed: gravel.
    if p.at.z > -5. {
        s.colour = vec3f(.09, .075, .062) * (.4 + 1.3 * ringed(q * 7., RING * 7.));
        n = p.normal;
    }
    s.normal = n;
    s.rough = mix(.92, .3, wash);
    return s;
}

// Marram: dark at the foot, straw at the tip; the low sun shines through it.
fn blade(p: Point, plain: Stuff) -> Stuff {
    var s = plain;
    let up = saturate(p.uv.y);
    s.colour *= .3 + 1.1 * up;
    s.rough = .75;
    let v = normalize(p.at - frame.at);
    let through = .12 + .75 * pow(saturate(dot(v, frame.sun)), 3.);
    s.glow = s.colour * frame.sunlight * through * up * .3;
    return s;
}

fn feathers(p: Point, plain: Stuff) -> Stuff {
    var s = plain;
    s.rough = .6;
    let v = normalize(p.at - frame.at);
    s.glow = s.colour * (frame.sunlight * (.04 + .16 * pow(saturate(dot(v, frame.sun)), 2.)) + frame.skylight * .3);
    return s;
}

// ---- sky ----------------------------------------------------------------------------------

// A window of the village: the fuller the middle of the sound, the more are lit.
fn window(p: Point, plain: Stuff) -> Stuff {
    var s = plain;
    let turn = fract(p.stuff.w * 7.31) * .8;
    let lit_ = smoothstep(turn, turn + .2, frame.sound.y + .12);
    s.glow *= .04 + lit_ * (.7 + .7 * frame.sound.y);
    s.colour = vec3f(.02);
    return s;
}

struct Morning { zenith: vec3f, middle: vec3f, horizon: vec3f, glow: vec3f, cloud: vec3f, shade: vec3f, far: vec3f }

fn morning() -> Morning {
    return Morning(
        mixed(vec3f(.045, .09, .27), vec3f(.045, .065, .23), vec3f(.035, .13, .48)),
        mixed(vec3f(.27, .19, .29), vec3f(.26, .17, .42), vec3f(.18, .38, .76)),
        mixed(vec3f(.78, .31, .11), vec3f(.84, .34, .36), vec3f(.46, .62, .82)),
        mixed(vec3f(.95, .36, .06), vec3f(.9, .34, .2), vec3f(.22, .18, .12)),
        mixed(vec3f(1.1, .34, .09), vec3f(.95, .34, .42), vec3f(1., .98, .95)),
        mixed(vec3f(.16, .08, .15), vec3f(.13, .1, .29), vec3f(.5, .6, .78)),
        mixed(vec3f(.17, .08, .13), vec3f(.15, .11, .27), vec3f(.24, .36, .54)),
    );
}

// Long bands and ragged heaps of cloud, 0..1: each morning its own.
// `fbm`, left off after two of its four layers where the other two cannot lift it over `lo`,
// below which no cloud shows: most of a clear sky.
fn cloudy(p: vec3f, lo: f32) -> f32 {
    let broad = .5 * noise(p) + .27 * noise(p * 2.1);
    if broad + .21 <= lo { return broad; }
    return broad + .14 * noise(p * 4.3) + .07 * noise(p * 8.7);
}

fn clouds_at(way: vec3f) -> f32 {
    let up = max(way.y, 0.) + .09;
    let at = way.xz / up;
    // Round a wide circle once a TURN: a straight way would start anew with a jump.
    let turned = swing(2. * PI / TURN);
    let drift = vec3f(cos(turned), 0., sin(turned)) * 3.;
    let d = dawns();
    var sum = 0.;
    if d.x > 0. && way.y > .015 && way.y < .55 {
        let n = cloudy(vec3f(at.x * .22, at.y * 1.15, 0.) + drift, .53);
        sum += d.x * smoothstep(.53, .72, n) * smoothstep(.015, .09, way.y) * smoothstep(.55, .2, way.y);
    }
    if d.y > 0. && way.y > .04 {
        let n = cloudy(vec3f(at.x * .16, at.y * .75, 2.) + drift, .50);
        sum += d.y * smoothstep(.50, .72, n) * smoothstep(.04, .14, way.y);
    }
    if d.z > 0. && way.y > .06 {
        // Small heaps in rows, and combed threads higher up.
        let where_ = smoothstep(.42, .6, cloudy(vec3f(at * .55, 9.) + drift, .42));
        var heaps = 0.;
        if where_ > 0. { heaps = cloudy(vec3f(at * 2.6, 5.) + drift, .54); }
        let threads = cloudy(vec3f(at.x * .35 + at.y * .2, at.y * 3.2 - at.x * .9, 11.) + drift, .55);
        sum += d.z * max(smoothstep(.54, .66, heaps) * where_ * .9, smoothstep(.55, .85, threads) * .6)
            * smoothstep(.06, .16, way.y);
    }
    return sum;
}

// The far side of the bay, at the horizon to the left: two ridges, a lighthouse, lights.
fn far_coast(way: vec3f, behind: vec3f) -> vec3f {
    let a = atan2(way.x, -way.z);
    // Most of the sky is above the ridges and the lamp, or right of them: nothing to ask.
    if way.y > .05 || a > .12 { return behind; }
    let m = morning();
    var c = behind;
    for (var i = 0u; i < 2u; i++) {
        let k = f32(i);
        let span = smoothstep(.12 - .08 * k, -.22 - .1 * k, a);
        let ridge = span * (.012 + .022 * (1. - k * .45) * fbm(vec3f(a * (5. + 4. * k), k * 7., 1.)) + .006 * noise(vec3f(a * 60., k, 0.)));
        // Where it ends it dips under the horizon and leaves the open sea.
        if way.y < ridge - .004 - (1. - span) * .06 && way.y > -.05 {
            c = mix(m.far, m.horizon, .55 - .3 * k);
        }
    }
    // The tower on the point, its lamp turning.
    let off = vec2f(a + .2, way.y - .012);
    if abs(off.x) < .0022 && off.y > 0. && off.y < .022 { c = mix(m.far, vec3f(.8, .7, .65), .35); }
    let lamp = length(off - vec2f(0., .024));
    let turned = pow(max(sin(swing(1.3)), 0.), 6.);
    c += vec3f(1., .75, .4) * exp(-lamp * lamp * 250000.) * (1.5 + 5. * turned + 2. * frame.sound.y);
    // Windows awake on the far shore.
    let cell = floor(vec2f(a * 260., way.y * 500.));
    if way.y > .001 && way.y < .009 && a < -.3 && a > -.75 && hash3(vec3f(cell, 3.)) > .86 {
        c += vec3f(1., .55, .2) * (.25 + 1.2 * frame.sound.y) * told_by(1., 1., .25);
    }
    return c;
}

fn skyward(way: vec3f, fine: bool) -> vec3f {
    let m = morning();
    let y = max(way.y, 0.);
    var c = mix(m.horizon, m.middle, smoothstep(0., .16, y));
    c = mix(c, m.zenith, smoothstep(.12, .6, y));
    let sun_ = normalize(frame.sun);
    let s = max(dot(way, sun_), 0.);
    let low = exp(-y * 9.);
    let flat_ = max(dot(normalize(way.xz + 1e-5), normalize(sun_.xz)), 0.);
    c += m.glow * (pow(s, 16.) * .4 + pow(s, 260.) * .8 + pow(flat_, 6.) * low * .35);
    if fine {
        let cloud = clouds_at(way);
        // Lit from below near the sun, shaded away from it.
        let lit = mix(m.shade, m.cloud, saturate(.25 + pow(s, 5.) * 1.2 + low * .35));
        // The clouds warm up with a hit of the mids.
        c = mix(c, lit + m.glow * pow(s, 30.) * .8 + vec3f(.3, .16, .1) * frame.hits.y, cloud * .88);
    }
    let disc = smoothstep(.99982, .99990, dot(way, sun_));
    c += vec3f(1., .82, .55) * disc * told_by(13., 0., 30.);
    // The sun's halo grows with a build, flares with a drop and breathes with the beat,
    // one side of it at a time.
    let halo = pow(s, 12.);
    let side = step(way.x, sun_.x);
    c += vec3f(.55, .3, .14) * halo * (.3 * frame.course.y + .45 * frame.hits.w + .2 * pulse(side));
    // A bright sound cools the air, a dark one warms it; a calm one pales it.
    c *= mix(vec3f(1.08, .98, .9), vec3f(.92, 1.01, 1.14), frame.course.z);
    c = mix(c, vec3f(dot(c, vec3f(.3, .6, .1))), .3 * frame.course.x);
    // Not up yet before sunrise: a band of light where it will come.
    c += vec3f(.9, .46, .25) * exp(-abs(way.y) * 38.) * pow(flat_, 5.) * told_by(0., .8, 0.);
    return c;
}

fn coast_sky(way: vec3f) -> vec3f {
    // Below the horizon beyond the sea's end: its haze.
    let flat_ = normalize(vec3f(way.x, max(way.y, 0.), way.z));
    let c = skyward(flat_, way.y > 0.);
    return far_coast(way, c);
}

fn coast_glance(way: vec3f) -> vec3f {
    return skyward(normalize(vec3f(way.x, abs(way.y) + .01, way.z)), false) * .92;
}

// ---- spray and glitter --------------------------------------------------------------------

// The first of them are spray on the rocks, the rest glints on the water.
const SPRAY = 1900.;

fn coast_spark(g: Grain) -> vec3f { return vec3f(.001); }

fn coast_drift(spark_: Spark, g: Grain) -> Spark {
    var s = spark_;
    if g.n < SPRAY {
        // Bursts where the sea meets rock: at the capes' tips and the bay's two corners,
        // thrown higher the louder the bass.
        let burst = floor(g.n / 76.);
        let rocks = array<f32, 4>(NEAR_CAPE.x, FAR_CAPE.x, VILLAGE - 42., VILLAGE + 44.);
        let along = rocks[u32(burst) % 4u] + (hash1(burst * 3.1) - .5) * 30.;
        let x = near(along);
        let z = shore(along) - 8. - hash1(burst) * 4.;
        let age = fract(rounds(.23 + .1 * hash1(burst + .5)) + hash1(burst + .7) + g.r.y * .1);
        let up = sin(saturate(age * 1.8) * PI);
        let loud = smoothstep(.25, .8, frame.sound.x + .4 * frame.hits.x);
        let spread = (g.r.x - .5) * (2. + 6. * age);
        s.at = vec3f(x + spread, SEA + up * (1. + 8. * loud) * (.2 + g.r.z), z + (g.r.z - .5) * 3. + age * 2.);
        s.size = (.2 + .8 * g.r.y * g.r.y) * (.5 + .8 * loud);
        s.colour = (vec3f(.55) + frame.sunlight * .22) * up * (.04 + .8 * loud);
        return s;
    }
    // Glints where the sun's path lies.
    let toward = normalize(frame.sun.xz);
    let far = 28. + 420. * g.r.y * g.r.y;
    let across = (g.r.x + g.r.z - 1.) * far * .14;
    let p = frame.at.xz + toward * far + vec2f(-toward.y, toward.x) * across;
    let wink = pow(.5 + .5 * sin(swing(2.5 + 3. * g.r.z) + g.n * 1.7), 14.);
    s.at = vec3f(p.x, SEA + .35, p.y);
    let high = frame.sound.z + 2.2 * frame.hits.z;
    s.size = far * (.0009 + .0022 * high);
    let much = told_by(1., .25, 1.);
    s.colour = frame.sunlight * wink * (.05 + 4. * high) * much * step(p.y, shore(abeam(p.x)) - 4.);
    return s;
}

// ---- the sea ------------------------------------------------------------------------------

// A swell that rides with the land: whole ones in PERIOD.
fn surge(long: f32, turn: f32, high: f32, pace: f32) -> vec4f {
    let k = 2. * PI / long;
    let kx = round(k * sin(turn) * PERIOD / (2. * PI)) * 2. * PI / PERIOD;
    let kz = k * cos(turn);
    return vec4f(kx, kz, high, kx * frame.own[0].x - swing(sqrt(9.81 * k) * pace));
}

fn liquid(w: u32) -> Liquid {
    var l = Liquid();
    let bass = frame.sound.x;
    let calm = told_by(1., .45, 1.);
    l.waves[0] = surge(26., .25, (.07 + .34 * bass) * calm, .55);
    l.waves[1] = surge(13., -.5, (.04 + .13 * bass) * calm, .6);
    l.waves[2] = surge(6., .9, .024 * calm, .7);
    l.waves[3] = surge(3.1, -1.2, (.012 + .02 * frame.sound.y) * calm, .8);
    // To and fro, for the same reason as the clouds' circle.
    let stirred = .09 + .17 * frame.sound.y + .16 * frame.hits.x + .12 * frame.course.w;
    l.ripple = vec2f(stirred * calm * (1. - .6 * frame.course.x), 8. * sin(swing(.06)));
    l.web = vec2f(0.);
    l.absorb = vec3f(.45, .16, .13);
    l.murk = mixed(vec3f(.018, .042, .055), vec3f(.04, .055, .1), vec3f(.006, .07, .11));
    return l;
}

// Long flat banks of fog that drift with the land, 0..1.
fn mist(at: vec3f) -> f32 {
    let much = dawns().y;
    if much <= 0. { return 0.; }
    let q = vec3f(abeam(at.x) * (3. / PERIOD) * 3., at.z * .045, 0.);
    let n = ringed(q, vec3f(9., 0., 0.)) * .7 + ringed(q * 3., vec3f(27., 0., 0.)) * .3;
    let lies = smoothstep(45., 90., -at.z) * smoothstep(520., 250., -at.z);
    return smoothstep(.45, .72, n) * lies * much;
}

// Ragged threads of foam that come back with the way (`ringed`), 0..1.
fn threads(at: vec2f, t: f32) -> f32 {
    let a = ringed(vec3f(at.x * 1.3, at.y * 1.3, t * .5), RING * 1.3);
    let b = ringed(vec3f(at.x * 3.4 + 3., at.y * 3.4, t * .8), RING * 3.4);
    return saturate(1. - abs(a + b * .6 - .8) * 2.4);
}

// The sea goes as the coast does. Near, by the place: at a border it is there up to where
// the coast outweighs the other world, the street's edge. Farther than the street reaches,
// by the way one looks, as the sky does (`sky` of `ride.wgsl`), or a strip of it stays in
// another world's sky. Beyond `SIGHT` as at it: there nobody asks whether there is a coast.
fn water_shows(w: u32, at: vec3f) -> f32 {
    let off = at - frame.at;
    let far = smoothstep(STREET_REACH, 2. * STREET_REACH, length(off.xz));
    let x = mix(clamp(at.x, -SIGHT, SIGHT), normalize(off).x * SKY_SPREAD, far);
    return smoothstep(0., .5, of_world(weights(x), COAST));
}

fn foam(w: u32, at: vec3f, deep: f32) -> f32 {
    let x = abeam(at.x);
    let t = swing(.9);
    let bass = frame.sound.x + .6 * frame.hits.x;
    let off = shore(x) - at.z;
    // The wash at the rocks, lines of broken waves that run in, lace everywhere in it.
    let wash = smoothstep(.8 + 3.8 * bass, .2, deep);
    let way = at.x + frame.own[0].y;
    let torn = ringed(vec3f(way * .12, at.z * .12, .3), RING * .12);
    let line = pow(.5 + .5 * sin(off * .55 + t + torn * 5.), 8.) * smoothstep(8. + 30. * bass, 3., off) * smoothstep(.3, .65, torn);
    let ragged = threads(vec2f(way, at.z), 9. * sin(swing(.08)));
    let body = saturate(wash * (.45 + .8 * ragged) + line * (ragged * 1.3) * (.3 + 1.1 * bass));
    return max(body * smoothstep(48., 20., off), mist(at) * .55);
}
