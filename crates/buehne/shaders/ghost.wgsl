// Ghost forest (draft). Cold moonlight, mist over the ground that the bass drags about,
// will-o'-wisps (`wisp` of `ghost.rs`), and here and there a warm light.

const ghost_wet = .15;
// `Kind::Ghost`.
const GHOST = 5u;

fn ghost_bend(at: vec3f, c: Corner, x: f32, w: f32) -> vec3f {
    var p = at;
    let grounded = c.home.z < 0.;
    let there = select(w, of_world(weights(p.x), GHOST), grounded);
    let gone = 1. - smoothstep(.1, .9, there);
    p.y -= gone * gone * 60.;
    if grounded { return p; }
    // Nothing of the woods reaches into a station.
    let two = frame.own[PLATFORMS];
    if c.hub.z > -13.5 && min(abs(x - two.x), abs(x - two.y)) < 27. { p.y -= 60.; }
    let seed = c.home.w;
    let kind = u32(c.stuff.z + .5);
    if c.home.z == 1. {
        // Dead grass stirs.
        let up = max(c.raw.y, 0.);
        p.x += up * up * .16 * (sin(swing(1.3) + x * .4 + p.z * .3) + .4 * frame.sound.x);
    }
    if c.home.z == 2. {
        // A raven on the wing: beats, glides, circles.
        let beat = sin(swing(8. + 2. * seed) + seed * 40.);
        let gliding = smoothstep(-.2, .5, sin(swing(.6) + seed * 17.));
        let tip = saturate(abs(c.raw.z) / .62);
        p.y += tip * beat * .3 * (1. - gliding * .85);
        let a = swing(.3 + .12 * seed) + seed * 6.28;
        p += vec3f(cos(a) * 3.5, sin(a * 2.) * .5, sin(a) * 2.5);
    }
    if c.home.z == 3. {
        // A shade drifts by.
        p.x += sin(swing(.13) + seed * 6.) * 3.;
        p.y += .2 * sin(swing(.7) + seed * 20.);
    }
    if kind == LOOK_EYE {
        // A blink every few seconds; some close for longer.
        let phase = fract(rounds(.19) + c.stuff.w);
        if phase < .035 || (phase > .5 && phase < .62 && c.stuff.w > .6) { p.y -= 60.; }
    }
    return p;
}

// ---- mist ------------------------------------------------------------------------------------

// The colour of the mist looking along `way`: brighter towards the moon.
fn mist_light(way: vec3f) -> vec3f {
    let s = saturate(dot(way, normalize(MOON_WAY)));
    return mix(vec3f(.009, .022, .03), vec3f(.052, .088, .105), pow(s, 5.));
}

// How thick the mist is at `q`.
fn mist_at(q: vec3f, top: f32) -> f32 {
    let low = saturate((top - q.y) / 1.8);
    if low <= 0. { return 0.; }
    // It creeps along, and the bass drags it.
    let drag = 2.6 * frame.beat.w + .9 * frame.sound.x;
    let x = q.x + frame.own[0].y + frame.own[0].w * .625;
    let broad = ringed(vec3f((x + drag) * .09, q.z * .14, q.y * .5), RING * .09);
    let fine = ringed(vec3f((x + drag * 2.) * .3, q.z * .42, q.y * 1.3 + 7.), RING * .3);
    return low * smoothstep(.46, .7, broad * .55 + fine * .45) * 1.5;
}

// What the mist between the eye and `at` lets through, and its own light.
fn veiled(at: vec3f, plain: Stuff) -> Stuff {
    var s = plain;
    let top = -1.75 + .45 * frame.sound.x + .35 * frame.beat.w;
    let way = at - frame.at;
    let far = length(way);
    let dir = way / max(far, 1e-3);
    if at.y >= top || dir.y > -1e-3 { return s; }
    let entry = clamp((top - frame.at.y) / dir.y, 0., far);
    let long = min(far - entry, 45.);
    var thick = .0;
    for (var i = 0u; i < 3u; i++) {
        let t = far - long * (f32(i) + .5) / 3.;
        thick += mist_at(frame.at + dir * t, top);
    }
    let through = max(exp(-thick * long / 3. * .14 * (.8 + .5 * frame.beat.w)), .1);
    s.colour *= through;
    s.glow = s.glow * through + mist_light(dir) * (1. - through);
    s.rough = mix(1., s.rough, through);
    return s;
}

// The moon catching an edge from behind.
fn rimmed(p: Point, n: vec3f) -> vec3f {
    let v = normalize(frame.at - p.at);
    let edge = pow(1. - saturate(dot(n, v)), 3.);
    return vec3f(.09, .15, .2) * edge * saturate(dot(n, normalize(MOON_WAY)) + .55);
}

// ---- what things are made of -------------------------------------------------------------

fn bark(p: Point, plain: Stuff) -> Stuff {
    var s = plain;
    let far = distance(p.at, frame.at);
    var n = normalize(p.normal);
    if far < 55. {
        // Furrows that run up the wood.
        let q = vec3f(p.uv.x * 22. + noise(p.at * 1.7) * 1.5, p.uv.y * 2.6, p.stuff.w * 9.);
        let ridge = noise(q);
        s.colour *= .45 + 1.1 * ridge;
        n = uneven(n, p.raw * 9. + p.stuff.w * 40., 2.5);
    }
    let moss = smoothstep(.45, .8, n.y + noise(p.at * 2.3) * .5 - .3);
    s.colour = mix(s.colour, vec3f(.028, .055, .03), moss * .8);
    s.normal = n;
    // Grass is too fine for a lit edge: it would stand out white.
    s.glow = rimmed(p, n) * (.35 + .5 * moss) * select(1., .08, p.home.z == 1.);
    return veiled(p.at, s);
}

fn soil(p: Point, plain: Stuff) -> Stuff {
    var s = plain;
    let q = vec3f(p.at.x + frame.own[0].y, p.at.y, p.at.z);
    let far = distance(p.at, frame.at);
    let broad = ringed(q * .2, RING * .2);
    let fine = ringed(q * 1.1, RING * 1.1);
    let close = 1. - smoothstep(22., 40., far);
    // Dark earth, damp moss in the hollows, straw on the rises: close in tone.
    var c = mix(vec3f(.03, .029, .024), vec3f(.024, .042, .027), smoothstep(.42, .62, broad));
    c = mix(c, vec3f(.062, .052, .033), smoothstep(.55, .72, fine) * smoothstep(.6, .4, broad));
    // Heather and dead bracken in ragged patches, so the open moor is no smooth sheet.
    let heath = smoothstep(.5, .66, ringed(q * .5 + 5., RING * .5) * .7 + fine * .3);
    c = mix(c, vec3f(.012, .009, .012), heath * .8 * smoothstep(70., 30., far));
    var n = uneven_ring(p.normal, q * 1.3, 3.5, RING * 1.3);
    if far < 40. {
        // Fallen leaves and pebbles.
        let leaf = ringed(q * 7., RING * 7.);
        c = mix(c, vec3f(.11, .062, .028), smoothstep(.72, .8, leaf) * close * .7);
        c *= 1. + (leaf - .5) * .5 * close;
    }
    // The path, trodden pale, wet in its ruts.
    let off = abs(p.uv.y + (fine - .5) * 1.3);
    let on = smoothstep(1.5, .85, off);
    c = mix(c, vec3f(.07, .062, .048) * (.4 + 1.2 * fine), on);
    let wet = on * smoothstep(.56, .66, broad);
    s.colour = c;
    s.rough = mix(.95, .6, wet);
    s.normal = mix(n, p.normal, wet);
    return veiled(p.at, s);
}

fn headstone(p: Point, plain: Stuff) -> Stuff {
    var s = plain;
    let seed = p.stuff.w;
    let q = p.raw * 3. + seed * 30.;
    let blotch = fbm(q * 1.4);
    s.colour *= .55 + .9 * blotch;
    // Rain has run down it.
    s.colour *= 1. - .45 * smoothstep(.55, .8, noise(vec3f(p.raw.x * 14. + seed * 9., p.raw.y * 1.2, p.raw.z * 14.)));
    // Lines of an old inscription.
    let front = step(.9, abs(p.normal.z));
    let row = fract((p.raw.y - .4) / .13);
    let letters = step(.45, noise(vec3f(p.raw.x * 38., floor((p.raw.y - .4) / .13) * 3., seed)));
    let carved = front * step(abs(p.raw.x), .2) * step(.4, p.raw.y) * step(p.raw.y, .8) * step(.35, row) * step(row, .7) * letters;
    s.colour *= 1. - .65 * carved * smoothstep(45., 20., distance(p.at, frame.at));
    let moss = smoothstep(.5, .72, noise(q * .9) + .35 * p.normal.y - .25 * p.raw.y);
    s.colour = mix(s.colour, vec3f(.035, .07, .032), moss);
    s.normal = uneven(p.normal, q * 4., 1.5);
    s.glow = rimmed(p, p.normal) * .5;
    return veiled(p.at, s);
}

fn manor(p: Point, plain: Stuff) -> Stuff {
    var s = plain;
    let n = normalize(p.normal);
    let foot = pixel(p.at);
    if n.y > .2 {
        // Shingles in rows, some missing.
        let row = p.at.y / .34;
        let cell = vec2f(floor(row), floor((p.at.x + frame.own[0].y) / .4 + .5 * floor(row)));
        let shade = .55 + .8 * hash3(vec3f(cell, 4.)) - .35 * stripe((fract(row) - .1) * .34, .04, foot);
        s.colour *= shade;
    } else {
        // Weathered boards.
        let board = p.at.y / .26;
        s.colour *= .75 + .5 * hash1(floor(board)) - .5 * stripe((fract(board) - .5) * .26, .018, foot);
        s.colour *= .7 + .6 * noise(vec3f((p.at.x + frame.own[0].y) * 3., p.at.y * .7, 0.));
    }
    s.glow = rimmed(p, n) * .7;
    return veiled(p.at, s);
}

// A lit window or lantern: its bars, and a flame that breathes.
fn flame(p: Point, plain: Stuff) -> Stuff {
    var s = plain;
    let bars = max(step(abs(p.raw.x), .045), step(abs(p.raw.y), .03));
    let breath = .85 + .3 * noise(vec3f(swing(2.) * 1.5, p.stuff.w * 9., 0.));
    let low = smoothstep(.5, -.5, p.raw.y);
    s.glow *= (1. - .85 * bars) * breath * (.55 + .8 * low);
    s.colour = vec3f(.01);
    return s;
}

fn eye_(p: Point, plain: Stuff) -> Stuff {
    var s = plain;
    // A slit of a pupil.
    s.glow *= 1. - .85 * step(abs(p.raw.x), .09) * step(0., p.raw.z);
    s.glow *= .55 + .45 * smoothstep(.5, 0., length(p.raw.xy));
    s.colour = vec3f(.005);
    return s;
}

fn raven(p: Point, plain: Stuff) -> Stuff {
    var s = plain;
    s.glow = rimmed(p, normalize(p.normal)) * .6;
    return veiled(p.at, s);
}

// A hooded shade, thin as breath, its hem in tatters. Only where the song is full.
fn shade_(p: Point) -> vec4f {
    let seed = p.home.w;
    let t = swing(.8) + seed * 20.;
    let y = p.raw.y;
    // Its head bowed, its train drawn out behind it.
    let trail = smoothstep(2.3, .3, y);
    let u = p.raw.x - .14 * sin(y * 2.1 + t) * trail - .35 * trail * trail - .08 * smoothstep(2.3, 2.9, y);
    let torn = noise(vec3f(u * 5., y * 2.2 - rounds(.5) * 8., seed * 9.));
    let rags = noise(vec3f(u * 11., y * 5. - rounds(.7) * 16., seed * 4.));
    // A pointed hood that runs into the shoulders, a gown that widens and falls apart.
    let head = .2 * sqrt(saturate((3.02 - y) / .35));
    let shoulders = .2 + .2 * smoothstep(2.62, 2.3, y) + max(2.3 - y, 0.) * .2;
    let wide = mix(shoulders, head, step(2.62, y)) + (torn - .5) * .2 * trail + (rags - .5) * .14 * trail;
    let body = (1. - smoothstep(wide * .45, wide + .05, abs(u))) * smoothstep(3.04, 2.9, y)
        * smoothstep(0., 1.7, y - torn * 1.1);
    // Folds, and a dark under the hood.
    let fold = .65 + .6 * noise(vec3f(u * 13. + sin(y * 2.) * .6, y * .8, seed));
    let hollow = 1. - smoothstep(.05, .17, length(vec2f(u + .02, (y - 2.7) * .7)));
    let comes = smoothstep(.45, .8, frame.beat.w) * of_world(weights(p.at.x), GHOST);
    let a = body * fold * (.22 + .2 * rags) * (1. - .55 * hollow) * comes;
    let colour = mix(vec3f(.12, .26, .3), vec3f(.5, .75, .72), smoothstep(1.2, 2.9, y)) * (1. + .6 * glory());
    return vec4f(colour * a, a * .75);
}

// ---- sky ----------------------------------------------------------------------------------

fn ghost_air(y: f32) -> vec3f {
    let h = max(y, 0.);
    var c = mix(vec3f(.042, .08, .095), vec3f(.016, .035, .057), smoothstep(0., .14, h));
    return mix(c, vec3f(.004, .008, .02), smoothstep(.1, .42, h));
}

fn ghost_sky(way: vec3f) -> vec3f {
    let moon = normalize(MOON_WAY);
    let y = way.y;
    var c = ghost_air(y);
    let m = max(dot(way, moon), 0.);
    // Clouds in long torn banks, round a wide circle once a TURN.
    let turned = swing(2. * PI / TURN);
    let drift = vec3f(cos(turned), 0., sin(turned)) * 7.;
    let at = way.xz / (max(y, 0.) + .12);
    let q = vec3f(at.x * .9, at.y * 2.6, 1.) + drift;
    let torn = fbm(q + .6 * noise(q * 2.3));
    let cloud = smoothstep(.42, .66, torn) * smoothstep(0., .07, y);
    let off = way - moon;
    let disc = smoothstep(.035, .0335, length(off));
    var face = 1.;
    if disc > 0. { face = .72 + .4 * fbm(off * 75. + 4.) - .18 * smoothstep(.5, .65, fbm(off * 40.)); }
    c += stars(way) * .35 * smoothstep(.08, .3, y) * (1. - cloud);
    c += vec3f(.20, .33, .40) * (pow(m, 60.) * .5 + pow(m, 900.) * .7);
    c = mix(c, vec3f(1.5, 1.75, 1.7) * face * (1. + .5 * glory()), disc);
    // Streaks pass before it.
    var veil = 0.;
    if m > .99 { veil = smoothstep(.4, .68, noise(vec3f(off.x * 14. + drift.x * 3., off.y * 75. + drift.z, 6.))) * smoothstep(.14, .03, length(off)); }
    c = mix(c, vec3f(.075, .12, .14), veil * .72);
    // Dark against the sky, lined with silver near the moon.
    let thin = smoothstep(.62, .42, torn);
    let lining = vec3f(.3, .45, .52) * pow(m, 25.) * (.15 + thin);
    c = mix(c, vec3f(.012, .024, .037) + lining, cloud * .86);
    // Far woods on far hills, two ranks of them.
    let a = atan2(way.x, -way.z);
    for (var i = 0u; i < 2u; i++) {
        if y > .13 { break; }
        let k = f32(i);
        let hill = .038 - .024 * k + (.05 - .022 * k) * noise(vec3f(a * (3.2 + 2. * k), k * 9., 2.));
        let crowns = noise(vec3f(a * (85. + 45. * k), k * 5., 0.));
        let twigs = noise(vec3f(a * 320., y * 320., k));
        let top = hill + .02 * crowns * crowns + .009 * (twigs - .5);
        let cover = smoothstep(top + .0012, top - .0012, y);
        c = mix(c, mix(ghost_air(0.) * (.72 - .3 * k), vec3f(.006, .012, .016), .25 * k), cover);
    }
    return mix(c, mist_light(way) * .8, exp(-abs(y) * 55.) * .7);
}

fn ghost_glance(way: vec3f) -> vec3f {
    let m = max(dot(way, normalize(MOON_WAY)), 0.);
    return ghost_air(abs(way.y)) + vec3f(.2, .33, .4) * pow(m, 30.);
}

// ---- wisps ------------------------------------------------------------------------------------

// As `wisp` of `ghost.rs`, `ago` seconds earlier: along the track, height, depth.
fn wispat(i: f32, ago: f32) -> vec3f {
    let t = frame.own[0].w - ago;
    let at = vec3f(
        fract(t * round(.31 / (2. * PI) * TURN) / TURN),
        fract(t * round(.9 / (2. * PI) * TURN) / TURN),
        fract(t * round(.23 / (2. * PI) * TURN) / TURN),
    ) * 2. * PI;
    let mid = frame.sound.y;
    let x = (i + .7 * fract(i * .7548777)) * PERIOD / WISPS + 1.6 * sin(at.x + i * 2.4);
    let y = -2.5 + 1.3 * fract(i * .4142136) + sin(at.y + i * 1.7) * (.15 + .5 * mid) + mid;
    let z = -(10. + 30. * fract(i * .618034)) + 1.4 * cos(at.z + i);
    return vec3f(x, y, z);
}

// Sparks of each wisp: its heart, its halo, what trails it.
const EACH = 9.;

fn ghost_spark(g: Grain) -> vec3f { return vec3f(.0); }

fn ghost_drift(spark_: Spark, g: Grain) -> Spark {
    var s = spark_;
    s.size = 0.;
    if g.n >= EACH * WISPS { return s; }
    let i = floor(g.n / EACH);
    let k = g.n - i * EACH;
    let trail = max(k - 1., 0.);
    let mid = frame.sound.y;
    var at = wispat(i, trail * .16);
    at.x = near(at.x);
    let tone = mix(vec3f(.16, 1., .62), vec3f(.3, .72, 1.), fract(i * .27));
    let glow = .75 + .45 * mid + .25 * sin(swing(3.) + i * 4.);
    if k < 1. {
        s.size = .1;
        s.colour = mix(tone, vec3f(1.), .55) * 4. * glow;
    } else if k < 2. {
        at = wispat(i, 0.);
        at.x = near(at.x);
        s.size = .55 + .25 * mid;
        s.colour = tone * .16 * glow;
    } else {
        at += (vec3f(g.r.x, g.r.y, g.r.z) - .5) * .09 * trail;
        s.size = .06 * (1. - trail / EACH);
        s.colour = tone * 1.6 * glow * (1. - trail / EACH);
    }
    s.at = at;
    let two = frame.own[PLATFORMS];
    s.size *= step(HALF, min(abs(at.x - two.x), abs(at.x - two.y)));
    return s;
}
