// Coast in the morning (draft). own[DAWN].x: which of the three mornings.

const coast_wet = 0.;
const DAWN = 16u;
// `Kind::Coast`, `SEA` of `coast.rs`.
const COAST = 3u;
const SEA = -28.;

fn dawn() -> u32 { return u32(frame.own[DAWN].x + .5); }
// Metres along the track of what is at `x`.
fn abeam(x: f32) -> f32 { return x + frame.own[0].x; }

fn cape(x: f32, place: f32, reach: f32, wide: f32) -> f32 {
    let off = (fract((x - place) / PERIOD + .5) - .5) * PERIOD / wide;
    let o2 = off * off;
    return reach * exp(-o2 * o2);
}
// As `shore` of `coast.rs`.
fn shore(x: f32) -> f32 {
    let turn = x * 2. * PI / PERIOD;
    let ragged = 9. * sin(3. * turn + 1.) + 5. * sin(7. * turn) + 2.5 * sin(17. * turn + 2.) + 3.5 * sin(41. * turn);
    return -68. + ragged - cape(x, 62., 58., 17.) - cape(x, 268., 96., 24.) - cape(x, 168., 44., 36.);
}

fn coast_bend(at: vec3f, c: Corner, x: f32, w: f32) -> vec3f {
    var p = at;
    let gone = 1. - smoothstep(.1, .9, w);
    p.y -= gone * gone * 70.;
    if c.home.z == 1. {
        // Marram in the breeze: the tips go farthest.
        let up = max(c.raw.y, 0.);
        let gust = sin(swing(1.9) + x * .35 + p.z * .2) * .6 + sin(swing(3.1) + c.home.w * 30. + x * .9) * .3;
        p.x += up * up * (.16 + gust * (.1 + .14 * frame.sound.y));
        p.z += up * up * gust * .06;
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
    let q = vec3f(abeam(p.at.x), p.at.y, p.at.z);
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
    // Turf where it lies flat, thinning into bare earth.
    let level = smoothstep(.62, .86, p.normal.y + (lumps - .5) * .35);
    var turf = mix(vec3f(.055, .085, .022), vec3f(.20, .17, .055), smoothstep(.35, .7, broad + fine * .35 - .15));
    turf = mix(turf, vec3f(.26, .17, .085), smoothstep(.62, .75, ringed(q * .11 + 7., RING * .11)));
    turf *= .6 + .8 * fine;
    s.colour = mix(rock, turf, level);
    // Dark and glossy where the sea washes, white with lime above where birds sit.
    let wash = 1. - smoothstep(.3, 2.3 + lumps * 1.5 + frame.sound.x, p.at.y - SEA);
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
    switch dawn() {
        case 1u: {
            return Morning(vec3f(.045, .065, .23), vec3f(.26, .17, .42), vec3f(.84, .34, .36),
                vec3f(.9, .34, .2), vec3f(.95, .34, .42), vec3f(.13, .1, .29), vec3f(.15, .11, .27));
        }
        case 2u: {
            return Morning(vec3f(.035, .13, .48), vec3f(.18, .38, .76), vec3f(.62, .74, .86),
                vec3f(.5, .4, .25), vec3f(1., .98, .95), vec3f(.5, .6, .78), vec3f(.24, .36, .54));
        }
        default: {
            return Morning(vec3f(.045, .09, .27), vec3f(.27, .19, .29), vec3f(.78, .31, .11),
                vec3f(.95, .36, .06), vec3f(1.1, .34, .09), vec3f(.16, .08, .15), vec3f(.17, .08, .13));
        }
    }
}

// Long bands and ragged heaps of cloud, 0..1.
fn clouds_at(way: vec3f) -> f32 {
    let up = max(way.y, 0.) + .09;
    let at = way.xz / up;
    let drift = vec3f(swing(2. * PI / TURN) * 3., 0., 0.);
    switch dawn() {
        case 1u: {
            let n = fbm(vec3f(at.x * .16, at.y * .75, 2.) + drift);
            return smoothstep(.50, .72, n) * smoothstep(.04, .14, way.y);
        }
        case 2u: {
            // Small heaps in rows, and combed threads higher up.
            let heaps = fbm(vec3f(at * 2.6, 5.) + drift);
            let where_ = smoothstep(.42, .6, fbm(vec3f(at * .55, 9.) + drift));
            let threads = fbm(vec3f(at.x * .35 + at.y * .2, at.y * 3.2 - at.x * .9, 11.) + drift);
            return max(smoothstep(.54, .66, heaps) * where_ * .9, smoothstep(.55, .85, threads) * .6)
                * smoothstep(.06, .16, way.y);
        }
        default: {
            let n = fbm(vec3f(at.x * .22, at.y * 1.15, 0.) + drift);
            return smoothstep(.53, .72, n) * smoothstep(.015, .09, way.y) * smoothstep(.55, .2, way.y);
        }
    }
}

// The far side of the bay, at the horizon to the left: two ridges, a lighthouse, lights.
fn far_coast(way: vec3f, behind: vec3f) -> vec3f {
    let m = morning();
    let a = atan2(way.x, -way.z);
    var c = behind;
    for (var i = 0u; i < 2u; i++) {
        let k = f32(i);
        let span = smoothstep(.12 - .08 * k, -.22 - .1 * k, a);
        let ridge = span * (.012 + .022 * (1. - k * .45) * fbm(vec3f(a * (5. + 4. * k), k * 7., 1.)) + .006 * noise(vec3f(a * 60., k, 0.)));
        if way.y < ridge - .004 && way.y > -.05 {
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
        c += vec3f(1., .55, .2) * (.25 + 1.2 * frame.sound.y) * select(1., .25, dawn() == 2u);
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
        c = mix(c, lit + m.glow * pow(s, 30.) * .8, cloud * .88);
    }
    if dawn() != 1u {
        let disc = smoothstep(.99982, .99990, dot(way, sun_));
        c += vec3f(1., .82, .55) * disc * select(13., 30., dawn() == 2u);
    } else {
        // Not up yet: a band of light where it will come.
        c += vec3f(.9, .46, .25) * exp(-abs(way.y) * 38.) * pow(flat_, 5.) * .8;
    }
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
        // Bursts at a few places of the shore, thrown higher by the bass.
        let burst = floor(g.n / 76.);
        var along = hash1(burst * 3.1) * PERIOD;
        if burst % 2. < 1. {
            let tip = array<f32, 2>(62., 268.)[u32(burst * .5) % 2u];
            along = tip + (hash1(burst * 3.1) - .5) * 34.;
        }
        let x = near(along);
        let z = shore(along + (g.r.x - .5) * 3.) - 6. - hash1(burst) * 5.;
        let age = fract(rounds(.23 + .1 * hash1(burst + .5)) + hash1(burst + .7) + g.r.y * .1);
        let up = sin(saturate(age * 2.2) * PI);
        let strong = .2 + 5. * frame.sound.x + 1.5 * frame.hits.x;
        let spread = (g.r.x - .5) * (1.2 + 4. * age);
        s.at = vec3f(x + spread, SEA + up * strong * (.3 + 1.6 * g.r.z * g.r.z), z + (g.r.z - .5) * 2. + age * 1.5);
        s.size = (.12 + .4 * g.r.y * g.r.y) * (.4 + .9 * frame.sound.x);
        s.colour = (vec3f(.5) + frame.sunlight * .2) * up * (.05 + 1.1 * frame.sound.x);
        return s;
    }
    // Glints where the sun's path lies.
    let toward = normalize(frame.sun.xz);
    let far = 28. + 420. * g.r.y * g.r.y;
    let across = (g.r.x + g.r.z - 1.) * far * .14;
    let p = frame.at.xz + toward * far + vec2f(-toward.y, toward.x) * across;
    let wink = pow(.5 + .5 * sin(swing(2.5 + 3. * g.r.z) + g.n * 1.7), 14.);
    s.at = vec3f(p.x, SEA + .35, p.y);
    s.size = far * (.0009 + .0012 * frame.sound.z);
    let much = select(1., .25, dawn() == 1u);
    s.colour = frame.sunlight * wink * (.05 + 4. * frame.sound.z) * much * step(p.y, shore(abeam(p.x)) - 4.);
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
    let calm = select(1., .45, dawn() == 1u);
    l.waves[0] = surge(26., .25, (.07 + .34 * bass) * calm, .55);
    l.waves[1] = surge(13., -.5, (.04 + .13 * bass) * calm, .6);
    l.waves[2] = surge(6., .9, .024 * calm, .7);
    l.waves[3] = surge(3.1, -1.2, (.012 + .02 * frame.sound.y) * calm, .8);
    l.ripple = vec2f((.09 + .17 * frame.sound.y) * calm, frame.own[0].w * .5);
    l.web = vec2f(0.);
    l.absorb = vec3f(.45, .16, .13);
    switch dawn() {
        case 1u: { l.murk = vec3f(.04, .055, .1); }
        case 2u: { l.murk = vec3f(.006, .07, .11); }
        default: { l.murk = vec3f(.018, .042, .055); }
    }
    return l;
}

fn foam(w: u32, at: vec3f, deep: f32) -> f32 {
    let x = abeam(at.x);
    let t = swing(.9);
    let bass = frame.sound.x + .6 * frame.hits.x;
    let off = shore(x) - at.z;
    // The wash at the rocks, lines of broken waves that run in, lace everywhere in it.
    let wash = smoothstep(.8 + 3.8 * bass, .2, deep);
    let torn = noise(vec3f(x * .12, at.z * .12, .3));
    let line = pow(.5 + .5 * sin(off * .55 + t + torn * 5.), 8.) * smoothstep(8. + 30. * bass, 3., off) * smoothstep(.3, .65, torn);
    let ragged = lace(vec2f(x, at.z) * .55, frame.own[0].w * .7);
    let body = saturate(wash * (.45 + .8 * ragged) + line * (ragged * 1.3) * (.3 + 1.1 * bass));
    return body * smoothstep(48., 20., off);
}
