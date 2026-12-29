// Under water: a glass tunnel along a reef (`ride/reef.rs`). Everything that lives moves
// here: kelp sways, schools circle, jellyfish beat with the bass.

const reef_wet = 0.;
// `Kind::Reef`, `AXIS` of `reef.rs`.
const REEF = 4u;
const REEF_AXIS = 0.4;

// One beat's swing for every second thing: up and back within a third of it.
fn knock(id: f32) -> f32 { return takes_turn(id) * sin(saturate(frame.beat.y * 2.2) * PI) * moves(); }

// ---- where things stand --------------------------------------------------------------------

fn reef_portal(at: vec3f, x: f32, border: u32) -> vec3f {
    let b = frame.own[1][border];
    let left = of_world(weights(b - HALFSPAN), REEF);
    let right = of_world(weights(b + HALFSPAN), REEF);
    var side = 0.;
    if left < .5 && right > .5 { side = 1.; }
    if left > .5 && right < .5 { side = -1.; }
    var p = at;
    p.x += b + side * 2. - x;
    let two = frame.own[PLATFORMS];
    if side == 0. || min(abs(b - two.x), abs(b - two.y)) < 30. { p.y -= 300.; }
    return p;
}

// A fish of a school: it circles the school's middle, nose first.
fn reef_fish(d: vec3f, c: Corner, centre: vec3f) -> vec3f {
    let seed = c.home.w;
    let school = floor(seed);
    let r = vec3f(hash1(seed * 13.), hash1(seed * 29. + 1.), hash1(seed * 47. + 2.));
    let dir = select(-1., 1., fract(school * .5) < .25);
    let rx = 3.5 + 3.5 * hash1(school);
    let rz = 1.6;
    let a = swing((.12 + .07 * hash1(school + 3.)) * dir * moves()) + r.x * 2.2 + school * 1.9;
    var off = vec3f(cos(a) * rx + (r.y - .5) * 2.2,
        (r.z - .5) * 2.4 + sin(a * 2. + school) * .5 + sin(swing(1.4) + r.x * 30.) * .12,
        sin(a) * rz + (hash1(seed * 71.) - .5) * 1.8);
    // The bass startles them: the school opens and closes again.
    off *= 1. + .11 * knock(school) * frame.sound.x * (.5 + r.y);

    let fwd = normalize(vec3f(-sin(a) * rx, cos(a * 2. + school) * 1.0, cos(a) * rz) * dir);
    let side = normalize(cross(fwd, vec3f(0., 1., 0.)));
    let up = cross(side, fwd);
    var q = d;
    let size = length(d) / max(length(c.raw), 1e-3);
    q.z += sin(swing(9. + 3. * r.y) + seed * 40. + c.raw.x * 7.) * max(.35 - c.raw.x, 0.) * .13 * size;
    return centre + off + fwd * q.x + up * q.y + side * q.z;
}

fn reef_jelly(d: vec3f, c: Corner, centre: vec3f) -> vec3f {
    let seed = c.home.w;
    let size = length(d) / max(length(c.raw), 1e-3);
    // Breathes by itself; the bass squeezes it.
    let breath = .5 + .5 * sin(swing(1.7) + seed * 20.);
    let squeeze = .1 * breath + .2 * knock(floor(seed * 8.)) * smoothstep(.15, .7, frame.sound.x);
    var q = d;
    if c.uv.x < .5 {
        q = vec3f(q.x * (1. - squeeze), q.y * (1. + squeeze * .9), q.z * (1. - squeeze));
    } else {
        let u = c.uv.y;
        q.x = q.x * (1. - squeeze * (1. - u)) + sin(swing(1.2) - u * 5. + seed * 9.) * u * .14 * size;
        q.z = q.z * (1. - squeeze * (1. - u)) + cos(swing(.9) - u * 4. + seed * 5.) * u * .1 * size;
    }
    let drift = vec3f(sin(swing(.17) + seed * 11.) * .7, sin(swing(.23 + .12 * seed) + seed * 30.) * .9, 0.) * moves();
    return centre + drift + q;
}

fn reef_bend(at: vec3f, c: Corner, x: f32, w: f32) -> vec3f {
    var p = at;
    let what = c.home.z;
    let seed = c.home.w;
    if what >= 3. && what < 9. { return reef_portal(p, x, u32(what) - 3u); }
    let centre = vec3f(x, c.hub.yz);
    let two = frame.own[PLATFORMS];

    if what == 13. {
        // Round a platform the tunnel widens to a dome.
        let near_ = min(abs(p.x - two.x), abs(p.x - two.y));
        let out_ = p.yz - vec2f(REEF_AXIS, 0.);
        let dome = 1. + 1.15 * smoothstep(40., 26., near_) * step(4.2, length(out_));
        p = vec3f(p.x, vec2f(REEF_AXIS, 0.) + out_ * dome);
        if of_world(weights(x), REEF) < .5 { p.y -= 300.; }
        return p;
    }
    if what == 14. {
        p.x += sin(swing(.21) + seed * 17.) * .6 * saturate(c.raw.y);
        if w < .5 { p.y -= 300.; }
        return p;
    }

    // The ground by each place; all else by where it stands.
    let there = select(w, of_world(weights(p.x), REEF), what < 0.);
    let gone = 1. - smoothstep(.1, .9, there);
    let sunk = gone * gone * 70.;
    if what == 1. {
        let up = max(p.y - c.hub.y, 0.);
        let much = (.01 * up * up + .025 * up) * (1. + 1.2 * frame.sound.x);
        p.x += sin(swing(1.1) + c.hub.x * .7 - up * .55 + seed * 6.) * much;
        p.z += cos(swing(.8) + c.hub.x * .9 - up * .45 + seed * 9.) * much * .6;
    }
    if what == 2. { p = reef_fish(p - centre, c, centre); }
    if what == 10. { p = reef_jelly(p - centre, c, centre); }
    if what == 11. {
        let size = length(p - centre) / max(length(c.raw), 1e-3);
        let out = saturate(abs(c.raw.z) * 2.);
        let beat = sin(swing(1.25) + seed * 9. - out * 1.9);
        p += vec3f(0., .83, .55) * beat * out * out * .17 * size * moves();
        p += vec3f(sin(swing(.09) + seed * 9.) * 8., sin(swing(.21) + seed * 4.) * .9, 0.) * moves();
    }
    if what == 12. {
        let size = length(p - centre) / max(length(c.raw), 1e-3);
        p.y += sin(swing(.7) + c.raw.x * 4.5) * max(.1 - c.raw.x, 0.) * .09 * size * moves();
        p.x += sin(swing(.045) + seed * 7.) * 16. * moves();
    }
    p.y -= sunk;
    return p;
}

// ---- light under water ----------------------------------------------------------------------

// Thin soft lines where the noise crosses its middle: they meet and part as the waves do.
fn threads_of_light(at: vec2f, t: f32) -> f32 {
    let n = noise(vec3f(at, t));
    let line = saturate(1. - abs(n - .5) * 5.5);
    return line * line * line;
}

// Light gathered by the waves above, on what faces up. Brighter here, fainter there, and
// gone far off, where it would only flicker.
fn caustic(at: vec3f) -> f32 {
    let far = 1. - smoothstep(9., 34., distance(at, frame.at));
    if far <= 0. { return 0.; }
    let p = vec2f(at.x + frame.own[0].y, at.z) + at.y * vec2f(.21, .13);
    let t = frame.own[0].w;
    let bent = p + .5 * vec2f(noise(vec3f(p * .9, t * .21)), noise(vec3f(p * .9 + 5., t * .19)));
    let lines = threads_of_light(bent * 2.1, t * .45) + .7 * threads_of_light(bent * 3.4 + 7., t * .6);
    let patch_ = noise(vec3f(p * .35, t * .13));
    return lines * (.25 + 1.5 * patch_ * patch_) * far * far;
}

// Water takes the red first.
fn reef_water(colour: vec3f, at: vec3f) -> vec3f {
    return colour * exp(-max(distance(at, frame.at) - 4., 0.) * vec3f(.035, .006, .002));
}

fn lit_from_above(stuff: Stuff, at: vec3f, n: vec3f, much: f32) -> Stuff {
    var s = stuff;
    let up = saturate(n.y * .8 + .2);
    s.glow += s.colour * vec3f(.35, .8, .85) * caustic(at) * up * much * (.55 + .85 * frame.sound.w);
    return s;
}

fn toward_eye(n: vec3f, at: vec3f) -> vec3f { return select(-n, n, dot(n, frame.at - at) >= 0.); }

// ---- what things are made of ------------------------------------------------------------------

fn seabed(p: Point, plain: Stuff, face: vec3f) -> Stuff {
    var s = plain;
    let q = vec3f(p.at.x + frame.own[0].y, p.at.y, p.at.z);
    let fine = ringed(q * 1.7, RING * 1.7);
    let broad = ringed(q * .25, RING * .25);
    let lumps = ringed(q * .7, RING * .7);
    let n = normalize(p.normal);
    // Sand with ripples where it lies flat and low, rock overgrown elsewhere.
    let sandy = smoothstep(.72, .9, n.y + (broad - .5) * .2) * (1. - smoothstep(-4.3, -3.0, p.at.y + (lumps - .5) * 2.))
        * step(.5, -p.home.z);
    var rock = mix(vec3f(.035, .042, .04), vec3f(.11, .095, .07), smoothstep(.3, .7, broad));
    // Crusts of many colours, small and ragged.
    let crust = ringed(q * 4.3, RING * 4.3) - .5;
    rock = mix(rock, vec3f(.16, .05, .085), smoothstep(.58, .72, ringed(q * 1.5 + 3., RING * 1.5) + crust * .3) * .8);
    rock = mix(rock, vec3f(.05, .11, .04), smoothstep(.58, .75, ringed(q * 1.9 + 11., RING * 1.9) + crust * .3) * .7);
    rock = mix(rock, vec3f(.26, .13, .03), smoothstep(.66, .76, ringed(q * 2.7 + 5., RING * 2.7) + crust * .25) * .8);
    let pores = ringed(q * 11., RING * 11.);
    rock *= (.35 + 1.2 * fine) * (.65 + .7 * pores);
    // Ripples that wander and fork; they fade before the pixels lose them.
    let across = vec2f(.45, .89);
    let phase = dot(vec2f(q.x, q.z), across) * 13. + broad * 14. + lumps * 4.;
    let seen = 1. - smoothstep(16., 36., distance(p.at, frame.at));
    let ripple = sin(phase) * seen;
    let grains = ringed(q * 14., RING * 14.) - .5;
    let sand = vec3f(.46, .37, .23) * (.82 + .2 * ripple + .3 * (fine - .5) + .25 * grains);
    s.colour = reef_water(mix(rock * p.paint, sand, sandy), p.at);
    var normal = uneven_ring(n, q * 2.2, mix(11., 1.5, sandy), RING * 2.2);
    if distance(p.at, frame.at) < 35. { normal = uneven_ring(normal, q * 7., 4. * (1. - sandy), RING * 7.); }
    normal = normalize(normal - vec3f(across.x, 0., across.y) * cos(phase) * .32 * seen * sandy);
    s.normal = normal;
    s.rough = .9;
    return lit_from_above(s, p.at, normal, 1.);
}

fn coral(p: Point, plain: Stuff) -> Stuff {
    var s = plain;
    let q = p.raw * 9. + p.stuff.w * 37.;
    let speck = noise(q * 2.6);
    let patch_ = noise(q * .45);
    s.colour *= .5 + .7 * patch_ + .45 * step(.68, speck);
    let look = u32(p.stuff.z + .5);
    if look == LOOK_BRAIN {
        // Winding grooves.
        let wind = sin(noise(q * .9) * 34.);
        s.colour *= .55 + .65 * smoothstep(-.3, .5, wind);
        s.normal = uneven(p.normal, q * 2.5, 1.4);
    } else {
        s.normal = uneven(p.normal, q * 2., 1.2);
    }
    // Pale tips: young growth.
    let tip = smoothstep(.55, 1.15, p.raw.y);
    s.colour = mix(s.colour, s.colour * 1.4 + .1, tip * .5);
    s.colour = reef_water(s.colour, p.at);
    s.rough = .65;
    let v = normalize(frame.at - p.at);
    let rim = pow(1. - abs(dot(normalize(p.normal), v)), 3.);
    s.glow = s.colour * (vec3f(.1, .34, .4) * rim + .05);
    if look == LOOK_ANEMONE {
        // Their fingertips light with the mids.
        s.glow += s.colour * smoothstep(.3, .5, p.raw.y) * (.35 + 1.1 * frame.sound.y);
    }
    return lit_from_above(s, p.at, s.normal, .8);
}

// A leaf of kelp: the light from above shines through it.
fn frond(p: Point, plain: Stuff) -> Stuff {
    var s = plain;
    let rib_ = smoothstep(.12, 0., abs(p.uv.x - .5));
    s.colour *= .75 + .5 * noise(p.raw * 60. + p.stuff.w * 9.) + .3 * rib_;
    s.colour = reef_water(s.colour, p.at);
    let high = saturate((p.at.y + 6.) / 10.);
    s.glow = s.colour * frame.sunlight * (.08 + .3 * high * high);
    return lit_from_above(s, p.at, vec3f(0., 1., 0.), .5 * high);
}

fn fish(p: Point, plain: Stuff, face: vec3f) -> Stuff {
    var s = plain;
    let n = toward_eye(face, p.at);
    s.normal = n;
    // Countershading: dark back, pale belly, bars on some.
    let y = p.raw.y;
    s.colour *= mix(1.5, .5, smoothstep(-.06, .12, y));
    let school = floor(p.home.w);
    if fract(school / 3.) > .2 {
        s.colour *= 1. - .6 * smoothstep(.55, .75, sin(p.raw.x * 28. + school));
    }
    if length(vec2f(p.raw.x - .3, p.raw.y - .03)) < .032 { s.colour = vec3f(.005); }
    s.colour = reef_water(s.colour, p.at);
    // Flanks flash as they turn through the light.
    let flash = pow(saturate(dot(reflect(normalize(p.at - frame.at), n), normalize(vec3f(.3, .9, .3)))), 6.);
    s.glow = s.colour * (vec3f(.08, .2, .24) + flash * (.6 + 1.6 * frame.sound.z));
    return s;
}

fn rib(p: Point, plain: Stuff) -> Stuff {
    var s = plain;
    let q = vec3f(p.at.x + frame.own[0].y, p.at.yz);
    let worn = ringed(q * 3., RING * 3.);
    let green = smoothstep(.55, .72, ringed(q * 1.1 + 5., RING * 1.1));
    s.colour *= .6 + .8 * worn;
    s.colour = mix(s.colour, vec3f(.04, .13, .11), green * .75);
    s.metal = p.stuff.x * (1. - green);
    s.rough = .32 + .3 * worn;
    return s;
}

fn beast(p: Point, plain: Stuff, face: vec3f) -> Stuff {
    var s = plain;
    let n = toward_eye(face, p.at);
    s.normal = normalize(mix(normalize(p.normal) * sign(dot(p.normal, n) + 1e-3), n, .5));
    let blotch = noise(p.raw * vec3f(24., 24., 24.) + p.home.w);
    s.colour *= .75 + .5 * blotch;
    s.colour += vec3f(.14, .18, .2) * smoothstep(.74, .8, noise(p.raw * 40. + 3.)) * step(.3, p.paint.y * 20.);
    // A soft seam of light along what stands against the water.
    let v = normalize(frame.at - p.at);
    let rim = pow(1. - saturate(dot(n, v)), 2.5);
    s.glow = vec3f(.008, .06, .085) * rim * (1. + frame.sound.w);
    s.rough = .6;
    return lit_from_above(s, p.at, s.normal, .5);
}

// ---- glass, jellyfish, shafts ---------------------------------------------------------------

// Seen through: colour times cover, and cover.
fn reef_sheet(p: Point, face: vec3f) -> vec4f {
    let what = p.home.z;
    let v = normalize(frame.at - p.at);
    let far = distance(p.at, frame.at);
    let clear = exp(-frame.density * far);
    if what == 10. {
        let n = toward_eye(face, p.at);
        let hue = p.tint.rgb;
        let seed = p.home.w;
        let beat = knock(floor(seed * 8.)) * smoothstep(.15, .7, frame.sound.x);
        let lit = .55 + .45 * frame.sound.x + .5 * beat;
        if p.uv.x >= .5 {
            let edge = 1. - abs(p.uv.x - 1.5) * 1.2;
            return vec4f(hue * edge * (1. - p.uv.y * .8) * .3 * lit * clear, .03);
        }
        let rim = pow(1. - saturate(dot(n, v)), 1.8);
        let a = atan2(p.raw.z, p.raw.x);
        let r = length(p.raw.xz);
        let canals = pow(abs(cos(a * 8.)), 24.) * smoothstep(.1, .45, r);
        let heart = smoothstep(.07, .02, abs(r - .14)) * pow(abs(cos(a * 2. + seed * 6.)), 1.5);
        let lip = smoothstep(.06, .0, abs(p.raw.y + .02));
        let c = hue * (.07 + .55 * rim + .22 * canals + .55 * heart + .5 * lip) * lit;
        return vec4f(c * clear, .09 + .25 * rim);
    }
    if what == 14. {
        let across = sin(p.uv.x * PI);
        let streaks = noise(vec3f(p.uv.x * 5. + p.home.w * 40., swing(.3) * 2., 0.));
        let streaks2 = noise(vec3f(p.uv.x * 13. - p.home.w * 17., swing(.21) * 3. + 4., p.uv.y * 2.));
        let along = smoothstep(.08, .55, p.uv.y) * smoothstep(1., .75, p.uv.y);
        let much = across * across * along * (.35 + streaks * streaks * 1.3) * (.6 + .8 * streaks2);
        let loud = .025 + .085 * smoothstep(.05, .9, frame.beat.w) + .03 * glory();
        let near_ = smoothstep(6., 14., far);
        return vec4f(vec3f(.22, .75, .82) * much * loud * near_ * exp(-frame.density * far * .5), 0.);
    }
    // The tunnel's glass: a breath of the lamps inside, and what slants across it.
    let n = normalize(p.normal);
    let graze = pow(1. - saturate(abs(dot(n, v))), 3.);
    let a = p.uv.y;
    let streak = smoothstep(.09, 0., abs(a - .62 + .04 * sin(p.uv.x * 2.3))) + .5 * smoothstep(.035, 0., abs(a - .8));
    let low = smoothstep(.25, 0., abs(a + .6));
    let ends = smoothstep(0., .08, p.uv.x) * smoothstep(1., .92, p.uv.x);
    var c = vec3f(.012, .05, .06) * graze * 2.5 + vec3f(.3, .55, .6) * streak * .014 * ends
        + vec3f(.05, .45, .5) * low * .03 * (.5 + frame.sound.x);
    let seam = 1. - ends;
    c += vec3f(.02, .09, .1) * seam;
    return vec4f(c, graze * .12);
}

// ---- behind everything ----------------------------------------------------------------------

fn reef_sky(way: vec3f) -> vec3f {
    let deep = frame.fog / max(tint(), vec3f(.2));
    let up = way.y;
    var c = mix(deep, deep * .18, smoothstep(0., -.45, up));
    c += vec3f(.005, .09, .12) * smoothstep(-.02, .55, up);
    let loud = .7 + .9 * smoothstep(.05, .9, frame.beat.w) + .5 * glory();
    if up > .04 {
        // The surface from below: a bright, moving skin far above.
        let t = 18. / up;
        let hit = way.xz * t + vec2f(frame.own[0].y, 0.);
        let near_ = exp(-t * .022);
        let waves = web(hit * .16, frame.own[0].w * .7) + .5 * web(hit * .37 + 3., frame.own[0].w * .9);
        let window_ = smoothstep(.45, .95, up);
        let soft = fbm(vec3f(hit * .09, swing(.11) * 2.));
        c += vec3f(.09, .4, .48) * (waves * .28 * (.5 + soft) + window_ * (.5 + soft)) * near_ * loud * .5;
    }
    // Rays fanning out from where the light comes in.
    let fan_ = way.xy / max(1.1 - way.y, .2) - vec2f(.35, 1.6);
    let a = atan2(fan_.x, -fan_.y);
    let rays = noise(vec3f(a * 17., swing(.19) * 2., 0.)) * noise(vec3f(a * 41. + 7., swing(.27) * 2., 1.));
    c += vec3f(.02, .2, .24) * rays * rays * smoothstep(-.12, .5, up) * loud * .45;
    // Ridges of the reef beyond.
    let az = atan2(way.x, -way.z);
    for (var i = 0u; i < 2u; i++) {
        let k = f32(i);
        let ridge = -.075 + .045 * k + (.11 - .05 * k) * (fbm(vec3f(az * (3.5 + 2. * k) + k * 9., k, 0.)) - .35);
        if up < ridge { c = mix(c, deep * (.55 + .2 * (1. - k)), .5 - .12 * k); }
    }
    return c;
}

fn reef_glance(way: vec3f) -> vec3f {
    return vec3f(.004, .05, .07) + vec3f(.05, .3, .36) * pow(saturate(way.y), 2.);
}

// ---- snow and bubbles -----------------------------------------------------------------------

const BUBBLES = 620.;

fn reef_spark(g: Grain) -> vec3f {
    if g.n < BUBBLES { return vec3f(.12, .34, .38) * (.5 + 1.6 * frame.sound.z + 1.2 * frame.hits.z); }
    return vec3f(.07, .22, .24) * (.35 + 2.8 * g.high * g.hot + 2.5 * g.struck);
}

fn reef_drift(spark_: Spark, g: Grain) -> Spark {
    var s = spark_;
    if g.n < BUBBLES {
        // Strings of bubbles that rise from the floor; more of them with the highs.
        let string_ = floor(g.n / 20.);
        let x = near(hash1(string_ * 1.7) * PERIOD) + sin(swing(2.1) + g.n) * .12;
        let rise = fract(rounds(.1 + .04 * hash1(string_)) + g.r.y);
        let z = -6. - 12. * hash1(string_ + .5);
        s.at = vec3f(x + (g.r.x - .5) * .5 * rise, -5.6 + rise * 13., z + cos(swing(1.7) + g.n) * .1);
        let there = smoothstep(g.r.z - .15, g.r.z + .15, .2 + 1.1 * frame.sound.z);
        s.size = (.02 + .05 * g.r.x * g.r.x) * there;
        s.size *= step(.5, of_world(weights(x), REEF));
        return s;
    }
    s.at.z = -5.3 - g.r.z * 20.;
    s.at.y = (g.r.y - .5) * 11. + sin(swing(.4) + g.n) * .3;
    s.size = (.008 + .016 * g.r.x * g.r.x) * (1. + 1.2 * g.high * g.hot);
    s.size *= step(.5, of_world(weights(s.at.x), REEF)) * (1. - g.hall);
    return s;
}
