// An alpine pass in the evening. The valley lies in blue shadow; the high snow still has the
// sun. The range's light is worked out here (its shadows are baked, `alps.rs`), the near
// things are lit as everything is.

const alps_wet = 0.;
// `Kind::Alps`; `SUN`, `FLOOR`, `RANGE` of `alps.rs`.
const ALPS = 4u;
const ALPS_SUN = vec3f(.86, .2, .42);
const ALPS_FLOOR = -70.;
const ALPS_ALPENGLOW = vec3f(6.6, 2.3, .8);
// Gold on the summits, rose lower down.
fn alps_glow(y: f32) -> vec3f { return mix(vec3f(4.4, 1.25, 1.15), vec3f(10., 3.1, .5), smoothstep(5., 105., y)); }

// Metres gone along a way `span` long at about 7 m/s.
fn swing_way(span: f32) -> f32 { return rounds(7. / span) * span; }

// Metres from the train of a place of the range.
fn alps_round(x: f32) -> f32 { return fract((x - frame.own[0].y) / WAY + .5) * WAY - WAY * .5; }

fn alps_bend(at: vec3f, c: Corner, x: f32, w: f32) -> vec3f {
    var p = at;
    let code = c.home.z;
    var there = w;
    if code == 2. {
        // The range goes round in WAY, not in PERIOD.
        p = c.at;
        p.x += alps_round(c.hub.x) - c.hub.x;
        there = of_world(weights(p.x), ALPS);
        let gone = 1. - smoothstep(0., .6, there);
        p.y -= gone * gone * 420.;
        return p;
    }
    if code == 3. {
        // The little train: `home.w` its car's place in it. Over the bridge (`BRIDGE`) and
        // into the rock, whole crossings in a TURN.
        let span = 135. + 8.;
        let s_ = 224. + fract((c.home.w + swing_way(span)) / span) * span;
        let to = near(s_);
        p.x = c.at.x - c.home.w + to;
        p.y -= select(0., 300., of_world(weights(to), ALPS) < .6);
        return p;
    }
    let two = frame.own[PLATFORMS];
    if p.z > -10. && min(abs(x - two.x), abs(x - two.y)) < 27. { p.y -= 60.; }
    if code == 1. { there = of_world(weights(p.x), ALPS); }
    let gone = 1. - smoothstep(.1, .9, there);
    p.y -= gone * gone * 110.;
    return p;
}

// ---- the clouds in the valleys -------------------------------------------------------------

// The top of the sea of cloud, and how thick it is there, 0..1.
fn alps_billows(q: vec2f) -> f32 {
    let drift = vec2f(6. * sin(swing(.02)), 0.);
    let p = vec3f(q.x * (1. / 60.) + drift.x * .1, q.y * .022, 0.);
    return ringed(p, RING / 60.) * .62 + ringed(p * 2.6, RING * (2.6 / 60.)) * .26
        + ringed(p * 7., RING * (7. / 60.)) * .12;
}

// What lies of cloud before the place `at`: colour, and how much it covers.
fn alps_sea(at: vec3f) -> vec4f {
    let way = at - frame.at;
    let top = -30.;
    if at.y > top + 16. || way.y > -1e-3 { return vec4f(0.); }
    // Where the look goes into the layer.
    let t = saturate((top - frame.at.y) / way.y);
    let q = frame.at + way * t;
    let n = alps_billows(vec2f(q.x + frame.own[0].y, q.z));
    let swell = -66. + 62. * n + 4. * frame.course.y;
    let lies = smoothstep(250., 390., -at.z);
    let cover = smoothstep(0., 14., swell - at.y) * lies * smoothstep(.28, .5, n);
    // Bright on the heaps' sun side.
    let side = alps_billows(vec2f(q.x + frame.own[0].y + 14., q.z + 8.));
    let lit = saturate((n - side) * 3.5 + .3);
    var c = mix(vec3f(.11, .13, .27), vec3f(.36, .3, .46), smoothstep(.4, .75, n));
    c += vec3f(.55, .2, .14) * lit * smoothstep(.45, .75, n);
    return vec4f(c * tint(), cover * .96);
}

// ---- what things are made of -------------------------------------------------------------

// Noise round the way, for the edges of things.
fn grit_at(q: vec3f) -> f32 { return ringed(q, RING * .35); }

// Where snow lies on the range: by the slope over some metres (`paint.x`), in the gullies
// (`paint.y`), on tilted beds of the rock, and in runnels down the fall line. Closed high up,
// drawn out long in the walls below.
fn alps_lies(p: Point, q: vec3f, far: f32) -> f32 {
    let steep = p.paint.x;
    let gully = p.paint.y * 2. - 1.;
    let high = smoothstep(10., 150., p.at.y);
    let wander = ringed(q * .06, RING * .06) - .5;
    // Across the fall line: along x on walls that face us, along z on those that face aside.
    let aside = smoothstep(.35, .65, abs(normalize(p.normal).x) / (length(normalize(p.normal).xz) + 1e-3));
    let down = q.y * .022;
    let runnel = mix(ringed(vec3f((q.x + wander * 14.) * .3, down, q.z * .02), vec3f(RING.x * .3, 0., 0.)),
        ringed(vec3f(q.x * .02, down, q.z * .3), RING * .02), aside);
    // Beds that dip to one side: thin ledges hold a line of snow.
    let bed = q.y + 14. * sin(q.x * (2. * PI / 175.)) + q.z * .12 + wander * 24.;
    let broken = ringed(q * vec3f(.09, .2, .09), RING * .09);
    let row = abs(fract(bed / 11.) - .5) * 11.;
    let ledge = smoothstep(2.4, .4, row + (broken - .5) * 5. + (grit_at(q * .35) - .5) * 3.) * smoothstep(.45, .68, broken);
    // Fields: where it is not too steep, the more the higher.
    let field = smoothstep(.5, .64, steep + high * .13 + wander * .1 + gully * .18);
    let couloir = smoothstep(.54, .72, runnel + gully * .34 + high * .05) * smoothstep(.04, .2, steep);
    let band = ledge * smoothstep(.06, .3, steep);
    // Far off the thin lines are only a tone.
    let thin = mix(band, .28 * smoothstep(.2, .42, steep), smoothstep(520., 760., far));
    let grit = (ringed(q * .8, RING * .8) - .5) * .7 + (ringed(q * .27, RING * .27) - .5) * .5;
    return smoothstep(.22, .8, max(max(field, couloir), thin) + grit * (1. - field * .75) * smoothstep(750., 350., far));
}

// The range: rock and snow by how steep, lit by the low sun, sunk into the clouds.
fn alps_peak(p: Point, plain: Stuff) -> Stuff {
    var s = plain;
    let q = vec3f(p.at.x + frame.own[0].y, p.at.y, p.at.z);
    let far = distance(p.at, frame.at);
    let big = ringed(q * .05, RING * .05);
    let mid = ringed(q * vec3f(.19, .11, .19), RING * .19);
    let fine = ringed(q * .62, RING * .62);
    var n = uneven_ring(normalize(p.normal), q * .11, 11., RING * .11);
    n = uneven_ring(n, q * .34, 4., RING * .34);
    let snow = alps_lies(p, q, far);
    // Rock: beds that dip, and dark seams down the walls.
    let beds = ringed(vec3f(q.x * .01, (q.y + q.z * .12) * .13 + mid * 1.5, .5), RING * .01);
    let seams = ringed(vec3f((q.x + q.z) * .21, q.y * .018, 3.), vec3f(RING.x * .21, 0., 0.));
    var rock = mix(vec3f(.028, .03, .045), vec3f(.085, .074, .08), smoothstep(.25, .8, beds));
    rock *= (.75 + .5 * fine) * (.55 + .9 * seams);
    var colour = mix(rock, vec3f(.74, .78, .88) * (.9 + .2 * big), snow);
    // Woods on the lower slopes, sprinkled with snow.
    let patch_ = ringed(q * vec3f(.03, .05, .03), RING * .03) + (mid - .5) * .35;
    let wood = smoothstep(-6., -30., p.at.y + (big - .5) * 40.) * smoothstep(.55, .75, p.paint.x) * smoothstep(.55, .68, patch_) * smoothstep(-69.5, -62., p.at.y);
    // Single crowns only where the pixels can follow them.
    let crowns = mix(ringed(q * vec3f(.4, .2, .4), RING * .4), .45, smoothstep(230., 480., far));
    colour = mix(colour, mix(vec3f(.05, .07, .09), vec3f(.2, .24, .34), smoothstep(.42, .8, crowns)), wood * .7);
    let sun_ = normalize(ALPS_SUN);
    let lifted = normalize(mix(n, normalize(p.normal), .2));
    // The range behind the train keeps the low places in its shadow: the glow ends in a line.
    let line = smoothstep(-22., 34., p.at.y + (big - .5) * 26.);
    let direct = saturate(dot(lifted, sun_) * .9 + .1) * p.uv.x * line;
    let around = mix(frame.ground, frame.skylight, lifted.y * .5 + .5) * p.uv.y;
    var lit_ = colour * (alps_glow(p.at.y) * direct * (1. + .25 * frame.hits.w + .2 * glory()) / PI + around * .82);
    // The snow glitters where the sun still is, when the highs do.
    var cell = floor(q * 1.4);
    cell.x = again(cell.x, WAY * 1.4);
    let wink = step(.9965, hash3(cell)) * pow(.5 + .5 * sin(swing(3.) + hash3(cell + 3.) * 6.28), 10.);
    lit_ += alps_glow(p.at.y) * wink * snow * direct * frame.sound.z * smoothstep(520., 250., far);
    // The farther, the bluer and flatter.
    lit_ = mix(lit_, vec3f(.2, .19, .38) * tint(), smoothstep(380., 850., far) * .45);
    let sea = alps_sea(p.at);
    s.glow = mix(lit_, sea.rgb, sea.a);
    s.colour = vec3f(0.);
    s.rough = 1.;
    s.normal = normalize(p.normal);
    return s;
}

// The slope by the track: deep snow, rock where it is steep.
fn alps_snow(p: Point, plain: Stuff) -> Stuff {
    var s = plain;
    let q = vec3f(p.at.x + frame.own[0].y, p.at.y, p.at.z);
    let far = distance(p.at, frame.at);
    let fine = ringed(q * 1.3, RING * 1.3);
    let mid = ringed(q * .27, RING * .27);
    var n = uneven_ring(p.normal, q * .8, 5., RING * .8);
    if far < 50. { n = uneven_ring(n, q * 3.5, 1.6, RING * 3.5); }
    let holds = p.normal.y + (mid - .5) * .4 + (fine - .5) * .3;
    let snow = smoothstep(.56, .68, holds);
    var rock = vec3f(.05, .042, .045) * (.4 + 1.2 * fine) * (.7 + .6 * noise(vec3f(q.y * 1.4 + mid * 4., mid, 0.)));
    s.colour = mix(rock, vec3f(.76, .8, .9) * (.9 + .16 * mid), snow);
    // Tracks of animals and old drifts.
    s.colour *= 1. - .14 * smoothstep(.62, .7, ringed(q * vec3f(.09, .09, .5), RING * .09)) * snow;
    s.normal = n;
    s.rough = .82;
    // The frozen river on the floor.
    let bend = -172. - 9. * sin(q.x * (2. * PI / 210.)) - 5. * sin(q.x * (2. * PI / 70.));
    let river = smoothstep(3.6, 2.4, abs(p.at.z - bend)) * smoothstep(-66., -68., p.at.y);
    s.colour = mix(s.colour, vec3f(.02, .05, .085) * (.7 + .6 * fine), river);
    s.rough = mix(s.rough, .08, river);
    // Single crystals flash with the highs.
    var cell = floor(q * 14.);
    cell.x = again(cell.x, WAY * 14.);
    let dot_ = smoothstep(.34, .1, length(fract(q * 14.) - .5));
    let wink = dot_ * step(.985, hash3(cell)) * pow(.5 + .5 * sin(swing(2.) + hash3(cell + 3.) * 6.28), 12.);
    s.glow = vec3f(.6, .75, 1.) * wink * snow * (.15 + 2.4 * frame.sound.z + 1.5 * frame.hits.z) * smoothstep(45., 12., far);
    return s;
}

// A fir: snow lies on top of the boughs.
fn alps_fir(p: Point, plain: Stuff) -> Stuff {
    var s = plain;
    let under = step(p.uv.y, -.5);
    let q = p.raw * vec3f(34., 50., 34.) + p.home.w * 37.;
    let load = noise(q) * .7 + noise(q * 2.7) * .3;
    let top = (1. - under) * step(-.3, p.uv.y);
    // More on the tips than by the trunk, less in the notches.
    let reach = length(p.raw.xz) * 3.6;
    let snow = smoothstep(.5, .66, load + reach * .28 - p.uv.y * .06) * top;
    s.colour = mix(s.colour * (.9 + 1.4 * noise(q * .7)) * (.5 + .7 * saturate(reach)), vec3f(.68, .73, .86), snow);
    s.rough = .9;
    return s;
}

// Masonry.
fn alps_stone(p: Point, plain: Stuff) -> Stuff {
    var s = plain;
    let q = vec3f(p.at.x + frame.own[0].y, p.at.y, p.at.z);
    let row = floor(q.y / .55);
    let along = (q.x + q.z) / 1.2 + row * .5;
    let joint = max(smoothstep(.88, .98, abs(fract(q.y / .55) * 2. - 1.)), smoothstep(.93, .99, abs(fract(along) * 2. - 1.)));
    let far = distance(p.at, frame.at);
    s.colour *= .65 + .7 * hash3(vec3f(again(floor(along), round(WAY / 1.2)), row, 2.)) * smoothstep(220., 90., far) + .35 * smoothstep(90., 220., far);
    s.colour *= (.7 + .6 * ringed(q * 2., RING * 2.)) * (1. - .5 * joint * smoothstep(160., 40., far));
    // Snow on what lies level.
    s.colour = mix(s.colour, vec3f(.7, .75, .86), smoothstep(.7, .9, p.normal.y));
    s.rough = .9;
    return s;
}

// ---- sky ----------------------------------------------------------------------------------

fn alps_air(way: vec3f) -> vec3f {
    let y = way.y;
    // Away from the sun: the pink band of the evening over the earth's blue shadow.
    var c = mix(vec3f(.19, .2, .36), vec3f(.58, .27, .34), smoothstep(.02, .14, y));
    c = mix(c, vec3f(.21, .22, .48), smoothstep(.14, .3, y));
    c = mix(c, vec3f(.025, .055, .17), smoothstep(.28, .75, y));
    // Warmer towards where the sun went.
    let towards = saturate(dot(normalize(way.xz + 1e-5), normalize(ALPS_SUN.xz)) * .5 + .5);
    c += vec3f(.5, .18, .03) * pow(towards, 3.) * exp(-abs(y) * 6.);
    return c * mix(vec3f(1.06, .97, .93), vec3f(.93, 1.01, 1.1), frame.course.z);
}

// Long thin clouds that still have the sun.
fn alps_veils(way: vec3f) -> f32 {
    let at = way.xz / (max(way.y, 0.) + .11);
    let turned = swing(2. * PI / TURN);
    let drift = vec3f(cos(turned), 0., sin(turned)) * 3.;
    let n = fbm(vec3f(at.x * .2 + at.y * .1, at.y * 1.5, 4.) + drift);
    let rag = fbm(vec3f(at.x * 1.1, at.y * 4., 8.) + drift);
    return smoothstep(.52, .75, n + (rag - .5) * .25) * smoothstep(.1, .2, way.y) * smoothstep(.75, .35, way.y);
}

// Ranges farther than the land goes: two pale ridges with snow.
fn alps_beyond(way: vec3f, behind: vec3f) -> vec3f {
    let a = atan2(way.x, -way.z) + frame.own[0].y * (2. * PI / WAY);
    var c = behind;
    let round_ = vec2f(cos(a), sin(a));
    for (var i = 0u; i < 2u; i++) {
        let k = f32(i);
        let r = round_ * (7. + 4. * k);
        let sharp = 1. - abs(noise(vec3f(r, k * 7.)) * 2. - 1.);
        let teeth = 1. - abs(noise(vec3f(r * 3.1, k * 9.)) * 2. - 1.);
        let ridge = .05 - .03 * k + .1 * sharp * sharp + .035 * teeth;
        if way.y < ridge {
            let high = saturate((way.y - ridge) / .05 + 1.);
            let flank = noise(vec3f(round_ * 110., way.y * 90. + noise(vec3f(round_ * 40., way.y * 30.)) * 3.));
            let snowy = smoothstep(.35, .7, flank + high * .5 - .2);
            let tone = mix(vec3f(.12, .13, .28), mix(vec3f(.22, .2, .38), vec3f(.85, .36, .3), smoothstep(.55, .8, noise(vec3f(round_ * 26., way.y * 14.)) + high * .3)), snowy * smoothstep(.02, .08, way.y));
            c = mix(tone, behind, .35 + .25 * (1. - k));
        }
    }
    return c;
}

fn alps_sky(way: vec3f) -> vec3f {
    let flat_ = normalize(vec3f(way.x, max(way.y, 0.), way.z));
    var c = alps_air(flat_);
    let veil = alps_veils(flat_);
    let warm = mix(vec3f(.72, .3, .28), vec3f(1.15, .52, .24), saturate(way.x + .4));
    c = mix(c, mix(vec3f(.16, .15, .33), warm, smoothstep(.6, .15, flat_.y)) + vec3f(.2, .1, .05) * frame.hits.y, veil * .85);
    c += stars(way) * smoothstep(.22, .5, way.y) * (1. - veil) * .8;
    // The moon, up early on the left.
    let moon = normalize(vec3f(-.42, .34, -.84));
    let off = length(way - moon);
    let dark = length(way - moon - vec3f(.009, .004, 0.));
    c += vec3f(.9, .93, 1.) * smoothstep(.0135, .012, off) * smoothstep(.0105, .0135, dark) * 2.4;
    c += vec3f(.2, .24, .4) * exp(-off * 40.) * .35;
    c = alps_beyond(way, c);
    if way.y < 0. {
        let sea = alps_sea(frame.at + way * (FAR / length(way.xz) * .8));
        c = mix(c, sea.rgb, sea.a);
    }
    return c;
}

fn alps_glance(way: vec3f) -> vec3f {
    return alps_air(normalize(vec3f(way.x, abs(way.y) + .05, way.z)));
}

// ---- snow in the air ----------------------------------------------------------------------

// The first of them are banners off the summits, the rest flakes.
const ALPS_BANNERS = 2100.;

fn alps_spark(g: Grain) -> vec3f { return vec3f(.001); }

fn alps_drift(spark_: Spark, g: Grain) -> Spark {
    var s = spark_;
    let loud = smoothstep(.2, .85, frame.sound.w + .35 * frame.course.y);
    if g.n < ALPS_BANNERS {
        let which = u32(g.n) % ALPS_PEAKS;
        let tip = ALPS_TIPS[which];
        // Thick at the summit, thinning out down the wind.
        let t = fract(rounds(.07 + .03 * g.r.z) + g.r.x);
        let age = t * sqrt(t);
        let long = 25. + 130. * loud;
        let gust = sin(age * 9. - swing(1.1) + f32(which)) * age;
        let x = alps_round(tip.x) - age * long + (g.r.y - .5) * 5.;
        s.at = vec3f(x, tip.y - 4. + age * (6. + 12. * loud) + gust * 5. + (g.r.z - .5) * (3. + age * 24.), tip.z + (g.r.y - .5) * 6.);
        s.size = 3.5 + 15. * age;
        let fade = smoothstep(0., .05, t) * (1. - age) * (1. - age);
        s.colour = vec3f(.8, .42, .32) * fade * (.02 + .2 * loud) * step(of_world(weights(alps_round(tip.x)), ALPS), 2.);
        return s;
    }
    // Flakes, driven slant across the window; more of them when it is loud.
    let fall = fract(g.r.y - rounds(.07 + .02 * g.r.z));
    let gust = sin(swing(.7) + g.n) * .5 + sin(swing(1.9) + g.n * .3) * .2;
    s.at.y = fall * 15. - 7.;
    s.at.x += gust;
    s.size = (.022 + .045 * g.r.x * g.r.x) * step(g.r.z, .25 + .75 * loud);
    s.colour = vec3f(.45, .5, .68) * (.45 + .45 * loud);
    // Some catch the lantern light or flash with a hi-hat.
    s.colour += vec3f(.5, .6, .9) * g.struck;
    return s;
}
