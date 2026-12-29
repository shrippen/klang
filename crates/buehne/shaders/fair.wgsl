// Abandoned fairground (draft), at dusk. Wheels and carousels turn by `own[FAIR_SPIN].x`,
// the bulbs run with the beat.

const fair_wet = 0.;
// `Kind::Fair`.
const FAIR = 6u;

fn spin() -> f32 { return frame.own[FAIR_SPIN].x; }

// The angle by which a thing of a turning ride stands turned: about z (wheels, `x`) and
// about y (carousels, `y`).
fn turned_by(code: f32, at_: f32, radius: f32) -> vec2f {
    // A greater wheel turns as fast round its axle; the far one the other way.
    if code == 1. || code == 2. { return vec2f(select(spin(), -spin(), radius > 14.) + at_, 0.); }
    if code == 3. || code == 4. { return vec2f(0., spin() * 4. + at_); }
    return vec2f(0.);
}

fn about_y(v: vec3f, a: f32) -> vec3f {
    let xz = turn2(a) * v.xz;
    return vec3f(xz.x, v.y, xz.y);
}

fn fair_bend(at: vec3f, c: Corner, x: f32, w: f32) -> vec3f {
    var p = at;
    let grounded = c.home.z < 0.;
    let there = select(w, of_world(weights(p.x), FAIR), grounded);
    let gone = 1. - smoothstep(.1, .9, there);
    let code = c.home.z;
    let mid = vec3f(x, c.hub.y, c.hub.z);
    let off = p - mid;
    let a = c.home.w;
    let kind = u32(c.stuff.z + .5);
    if code == 1. {
        // The wheel and its bulbs about the axle; a rim's bulb sits on it at its angle.
        let out = select(vec3f(0.), vec3f(c.stuff.w, 0., .97), kind == LOOK_BULB);
        let r = turned_by(1., select(0., a, kind == LOOK_BULB), c.stuff.w).x;
        let v = off + out;
        let xy = turn2(r) * v.xy;
        p = mid + vec3f(xy.x, xy.y, v.z);
    }
    if code == 2. {
        // A gondola hangs from its place on the rim and sways.
        let r = turned_by(2., a, c.stuff.w).x;
        let pivot = vec3f(cos(r), sin(r), 0.) * c.stuff.w;
        let sway = sin(swing(1.2) + a * 3.) * .06 * (.3 + frame.beat.w);
        let xy = turn2(sway) * off.xy;
        p = mid + pivot + vec3f(xy.x, xy.y, off.z);
    }
    if code == 3. {
        let out = select(vec3f(0.), vec3f(c.stuff.w, 0., 0.), kind == LOOK_BULB);
        p = mid + about_y(off + out, turned_by(3., select(0., a, kind == LOOK_BULB), 0.).y);
    }
    if code == 4. {
        // A horse: out on the deck, facing the way round, up and down.
        let turn = turned_by(4., a, 0.).y;
        let v = about_y(off, 1.5708) + vec3f(c.stuff.w, 0., 0.);
        p = mid + about_y(v, turn);
        p.y += .32 * sin(spin() * 40. + a * 3.);
    }
    if code == 5. {
        let up = max(c.raw.y, 0.);
        p.x += up * up * .14 * (sin(swing(1.6) + x * .4 + p.z * .3) + .5 * frame.sound.x);
    }
    p.y -= gone * gone * 80.;
    // Nothing of the fair reaches into a station.
    let two = frame.own[PLATFORMS];
    if !grounded && c.hub.z > -13.5 && min(abs(x - two.x), abs(x - two.y)) < 27. { p.y -= 60.; }
    return p;
}

// ---- what things are made of -------------------------------------------------------------

// The normal of what turns.
fn turned_normal(p: Point) -> vec3f {
    let n = normalize(p.normal);
    let code = p.home.z;
    if code == 1. {
        let xy = turn2(turned_by(1., 0., p.stuff.w).x) * n.xy;
        return vec3f(xy, n.z);
    }
    if code == 3. { return about_y(n, turned_by(3., 0., 0.).y); }
    if code == 4. { return about_y(about_y(n, 1.5708), turned_by(4., p.home.w, 0.).y); }
    return n;
}

// Paint that has stood in the weather: faded, peeling to rust and bare wood.
fn weathered(colour: vec3f, q: vec3f, much: f32) -> vec3f {
    let fade = noise(q * .9);
    var c = mix(colour, vec3f(dot(colour, vec3f(.3, .6, .1))), .35 * fade);
    let peel = smoothstep(.66 - .12 * much, .72, noise(q * 3.3) * .7 + noise(q * 9.) * .3);
    c = mix(c, vec3f(.11, .045, .022) * (.6 + noise(q * 14.)), peel);
    // Streaks of rain.
    return c * (1. - .3 * smoothstep(.55, .85, noise(vec3f(q.x * 6., q.y * .5, q.z * 6.))));
}

fn paint(p: Point, plain: Stuff) -> Stuff {
    var s = plain;
    let q = p.raw * select(1., .5, p.home.z == 1.) + p.stuff.w;
    s.colour = weathered(s.colour, q, 1.);
    s.normal = turned_normal(p);
    s.glow = vec3f(0.);
    return s;
}

// Striped cloth, gored and faded. `stuff.w`: stripes round a tent; -1: along an awning.
fn canvas(p: Point, plain: Stuff) -> Stuff {
    var s = plain;
    let stripes = p.stuff.w;
    let cream = vec3f(.5, .43, .3);
    var at_ = atan2(p.raw.z, p.raw.x) / (2. * PI) * stripes;
    if stripes < 0. { at_ = p.raw.x * 2.6; }
    let foot = pixel(p.at);
    let soft = max(foot * 2., .02);
    let band = smoothstep(-soft, soft, sin(at_ * PI));
    s.colour = mix(s.colour, cream, band);
    let q = p.raw * select(3., 1.2, stripes < 0.) + 11.;
    // Stains and mould from the ground up.
    let blot = fbm(q * 1.7);
    s.colour *= .62 + .7 * blot;
    s.colour = mix(s.colour, vec3f(.04, .055, .025), smoothstep(.5, .1, p.raw.y + (blot - .5) * .5) * step(0., stripes) * .7);
    // Tears: the dark inside.
    if stripes > 0. && noise(q * 2.3 + 5.) > .8 && p.raw.y < .55 { s.colour *= .12; }
    s.colour *= .85 + .15 * abs(sin(at_ * PI));
    s.rough = .9;
    s.normal = turned_normal(p);
    s.glow = vec3f(0.);
    return s;
}

// A bulb of a chain: every third bright, the chain moving on one a beat.
fn lightbulb(p: Point, plain: Stuff) -> Stuff {
    var s = plain;
    let n = p.stuff.x;
    let place = fract((n - counted() * moves()) / 3.);
    let runs = step(place, .1);
    let much = .34 + .66 * runs * (.55 + .45 * frame.beat.w) + .12 * frame.sound.x + .3 * glory();
    // A dead one is grey glass.
    let alive = step(.01, dot(p.tint.rgb * p.stuff.y, vec3f(1.)));
    s.glow = p.tint.rgb * p.stuff.y * much * alive;
    s.colour = mix(vec3f(.12, .12, .13), p.tint.rgb * .2, alive);
    s.metal = 0.;
    s.rough = .15;
    return s;
}

fn leaf(p: Point, plain: Stuff) -> Stuff {
    var s = plain;
    let up = saturate(p.uv.y);
    // Grass and bushes: dark at the foot, lit through by what is left of the sun.
    s.colour *= .55 + .7 * up + .4 * (hash1(p.home.w * 91.) - .5);
    s.rough = .8;
    let v = normalize(p.at - frame.at);
    let through = .1 + .5 * pow(saturate(dot(v, frame.sun)), 3.);
    s.glow += s.colour * frame.sunlight * through * .14;
    return s;
}

fn meadow(p: Point, plain: Stuff) -> Stuff {
    var s = plain;
    let q = vec3f(p.at.x + frame.own[0].y, p.at.y, p.at.z);
    let far = distance(p.at, frame.at);
    let broad = ringed(q * .12, RING * .12);
    let mid = ringed(q * .55, RING * .55);
    let fine = ringed(q * 1.9, RING * 1.9);
    // Grass in clumps, dry where it is high, bare earth between.
    var c = mix(vec3f(.04, .066, .022), vec3f(.135, .11, .036), smoothstep(.38, .68, broad + (mid - .5) * .6));
    c = mix(c, vec3f(.085, .058, .038), smoothstep(.62, .72, mid * .7 + fine * .3) * .7);
    c *= .75 + .5 * fine;
    var n = uneven_ring(p.normal, q * 2.2, 2.5, RING * 2.2);
    let close = 1. - smoothstep(25., 45., far);
    if close > 0. {
        // Streaks of blades, longer than wide.
        let blades = ringed(q * vec3f(11., 11., 3.5), RING * 11.);
        c *= 1. + (blades - .5) * .9 * close;
    }
    // The trodden way, bare earth with grass that comes back, and litter.
    let off = abs(p.uv.y + (mid - .5) * 3.4);
    let on = smoothstep(2.4, .9, off);
    c = mix(c, vec3f(.155, .105, .07) * (.6 + .5 * mid + .3 * fine), on);
    if far < 40. {
        let bits = hash3(floor(vec3f(again(q.x, WAY) * 6., q.z * 6., 0.)));
        if bits > .988 { c = mix(c, mix(vec3f(.45, .1, .07), vec3f(.55, .5, .36), step(.5, fract(bits * 317.))), on * .8); }
    }
    s.colour = c;
    // Puddles that hold the sky, in the way and in hollows.
    // Few and near: far off they would only speckle.
    let pool = ringed(q * .3 + 7., RING * .3) + on * .05 + (mid - .5) * .12 + (fine - .5) * .05;
    let wet = smoothstep(.705, .725, pool) * smoothstep(34., 18., far);
    s.colour = mix(c, vec3f(.012, .012, .02), wet);
    s.rough = mix(.95, .2, wet);
    c = mix(c, c * .5, smoothstep(.66, .705, pool));
    s.colour = mix(c, vec3f(.012, .012, .02), wet);
    s.normal = normalize(mix(n, vec3f(0., 1., 0.), wet));
    let back = reflect(normalize(p.at - frame.at), s.normal);
    let glance = .08 + .92 * pow(1. - saturate(back.y), 4.);
    s.glow = fair_air(vec3f(back.x, max(back.y, 0.), back.z)) * glance * wet * .4;
    return s;
}

// ---- sky ----------------------------------------------------------------------------------

fn fair_air(way: vec3f) -> vec3f {
    let y = max(way.y, 0.);
    let toward = max(dot(normalize(way.xz + 1e-5), normalize(frame.sun.xz + 1e-5)), 0.);
    var c = mix(vec3f(.62, .2, .16), vec3f(.33, .13, .27), smoothstep(0., .09, y));
    c = mix(c, vec3f(.09, .085, .24), smoothstep(.06, .24, y));
    c = mix(c, vec3f(.022, .032, .11), smoothstep(.2, .55, y));
    // Where the sun went down.
    c += vec3f(.75, .3, .04) * pow(toward, 4.) * exp(-y * 14.);
    return c;
}

fn fair_sky(way: vec3f) -> vec3f {
    let y = way.y;
    var c = fair_air(way);
    let turned = swing(2. * PI / TURN);
    let drift = vec3f(cos(turned), 0., sin(turned)) * 6.;
    let at = way.xz / (max(y, 0.) + .1);
    let q = vec3f(at.x * .5, at.y * 1.9, 4.) + drift;
    let puff = fbm(q + .7 * noise(q * 2.6));
    let cloud = smoothstep(.5, .68, puff) * smoothstep(.02, .08, y) * smoothstep(.5, .24, y);
    // Lit from below: rose under, slate above.
    let under = smoothstep(.68, .52, puff);
    c = mix(c, mix(vec3f(.11, .07, .17), vec3f(.85, .27, .22), under * smoothstep(.3, .04, y)), cloud * .9);
    c += stars(way) * .35 * smoothstep(.14, .4, y) * (1. - cloud);
    // A thin moon.
    let moon = normalize(vec3f(-.42, .2, -.885));
    let off = way - moon;
    let lit = smoothstep(.0175, .0165, length(off)) * smoothstep(.0155, .0168, length(off - vec3f(-.008, .004, 0.)));
    c += vec3f(1.3, 1.15, .85) * lit * (1. - cloud * .7) + vec3f(.1, .09, .12) * exp(-dot(off, off) * 900.);
    // Woods on the hills far off.
    if y < .06 {
        let a = atan2(way.x, -way.z);
        let top = .004 + .018 * noise(vec3f(a * 5., 3., 0.)) + .007 * noise(vec3f(a * 46., 1., 0.)) + .003 * noise(vec3f(a * 170., 2., 0.));
        c = mix(c, vec3f(.085, .05, .095), smoothstep(top + .001, top - .001, y));
    }
    return c;
}

fn fair_glance(way: vec3f) -> vec3f { return fair_air(vec3f(way.x, abs(way.y), way.z)); }

// ---- fireflies ------------------------------------------------------------------------------

fn fair_spark(g: Grain) -> vec3f {
    let wink = pow(.5 + .5 * sin(swing(1.1 + g.r.x) + g.n), 6.);
    return vec3f(1., .72, .16) * wink * (.25 + 1.2 * g.high * g.hot) * step(g.n, 700.);
}

fn fair_drift(spark_: Spark, g: Grain) -> Spark {
    var s = spark_;
    s.at.y = -3.6 + g.r.y * 3.6 + .3 * sin(swing(.9) + g.n * 2.);
    s.size = .022 * step(g.n, 700.) * (1. - g.hall);
    return s;
}
