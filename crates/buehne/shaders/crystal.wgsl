// The crystal garden (`ride/crystal.rs`). A crystal is solid but shows what lies behind and
// around it: the garden's light bent through it, each colour a little differently, so its
// edges are rainbows. It rings with its own band of the sound.

const crystal_wet = 0.;
// `Kind::Crystal`.
const CRYSTAL = 6u;

fn crystal_bend(at: vec3f, c: Corner, x: f32, w: f32) -> vec3f {
    let what = c.home.z;
    var p = at;
    if what >= 3. && what < 9. {
        // `at` has been carried along the way already: take that back.
        p.x -= x - c.hub.x;
        let b = frame.own[1][u32(what) - 3u];
        p.x += b;
        let left = of_world(weights(b - HALFSPAN), CRYSTAL);
        let right = of_world(weights(b + HALFSPAN), CRYSTAL);
        let two = frame.own[PLATFORMS];
        if abs(left - right) < .5 || min(abs(b - two.x), abs(b - two.y)) < 30. { p.y -= 300.; }
        return p;
    }
    let there = select(w, of_world(weights(p.x), CRYSTAL), what < 0.);
    // Nothing stands where a platform is.
    let two = frame.own[PLATFORMS];
    if what != -1. && at.z > -10. && min(abs(x - two.x), abs(x - two.y)) < 27. { p.y -= 60.; }
    let gone = 1. - smoothstep(.1, .9, there);
    p.y -= gone * gone * 70.;
    return p;
}

// ---- the light around ---------------------------------------------------------------------

// What surrounds the garden, seen towards `d`: an opal sky, long soft bands of light that
// the crystals catch, the pale sand below.
fn opal(d: vec3f) -> vec3f {
    let up = d.y;
    var c = mix(vec3f(.82, .46, .36), vec3f(.24, .22, .50), smoothstep(-.02, .2, up));
    c = mix(c, vec3f(.028, .05, .19), smoothstep(.15, .6, up));
    let low = mix(vec3f(.36, .26, .34), vec3f(.07, .05, .12), smoothstep(0., -.6, up));
    c = mix(low, c, smoothstep(-.06, .03, up));
    let s = max(dot(d, normalize(vec3f(-.62, .16, -.77))), 0.);
    c += vec3f(1., .72, .48) * (pow(s, 14.) * .5 + pow(s, 300.) * 2.);
    return c;
}

// Bright windows of light in many places, for what mirrors and bends: the facets differ.
fn sparkle_light(d: vec3f) -> f32 {
    let a = atan2(d.x, d.z);
    let bands = pow(.5 + .5 * sin(a * 7. + d.y * 9.), 6.) + .8 * pow(.5 + .5 * sin(a * 3. - d.y * 17. + 2.), 14.);
    return bands * smoothstep(-.5, .1, d.y);
}

fn crystal_env(d: vec3f) -> vec3f { return opal(d) * (.55 + .9 * sparkle_light(d)); }

fn hue_of(share: f32) -> vec3f {
    return clamp(abs(fract(share + vec3f(0., .667, .333)) * 6. - 3.) - 1., vec3f(0.), vec3f(1.));
}

// ---- what things are made of -----------------------------------------------------------------

fn clear(p: Point, plain: Stuff, face: vec3f) -> Stuff {
    var s = plain;
    let v = normalize(p.at - frame.at);
    var n = normalize(p.normal);
    if dot(n, v) > 0. { n = -n; }
    let band = p.home.w;
    let tall = p.uv.y;
    // In through this face and out through another, which turns the way once more.
    let other = normalize(vec3f(sin(band * 40. + p.raw.y * 2.), .35 - p.raw.y * .5, cos(band * 27. + p.uv.x * 2.4)));
    var seen = vec3f(0.);
    var index = vec3f(.70, .665, .625);
    for (var i = 0u; i < 3u; i++) {
        var d = refract(v, n, index[i]);
        if dot(d, d) < 1e-3 { d = reflect(v, n); }
        d = normalize(reflect(d, other) + d * .7);
        seen[i] = crystal_env(d)[i];
    }
    let facing = saturate(-dot(n, v));
    let dim = noise(vec3f(p.uv.x * 2.2 + band * 9., p.raw.y * 3.5, p.raw.x * 6.));
    seen *= .45 + 1.1 * smoothstep(.2, .8, dim);
    let fresnel = .04 + .96 * pow(1. - facing, 4.);
    let mirrored = crystal_env(reflect(v, n));
    var c = mix(seen * mix(vec3f(1.), p.tint.rgb * p.tint.rgb, .9) * 1.25, mirrored, fresnel);
    // Milky at the foot, clouds and flaws within.
    let flaw = noise(p.raw * vec3f(9., 4., 9.) + band * 31.);
    let milk = smoothstep(.55, .0, tall) * .6 + smoothstep(.62, .85, flaw) * .25;
    c = mix(c, p.tint.rgb * vec3f(.55, .52, .62), milk);
    // Its edges: thin, bright, the colours spread out.
    let edge = 1. - smoothstep(0., .07, min(p.uv.x, 1. - p.uv.x));
    c += hue_of(facing * 1.7 + tall * .8 + band) * edge * .28 + edge * .12;
    // It rings: its own band, heard a moment later the farther it stands.
    let ring = heard(.08 + .9 * band, distance(p.at, frame.at) * .008);
    let rung = smoothstep(.1, .7, ring);
    let core = saturate(1. - abs(p.uv.x - .5) * 1.6) * (.35 + .65 * facing);
    let glow = mix(p.tint.rgb * p.tint.rgb, hue_of(.55 + .6 * band), .55);
    c += glow * rung * sqrt(rung) * (.2 + 1.25 * core) * (.6 + .4 * sin(tall * 9. - swing(3.) + band * 20.)) * 1.1;
    // And its foot lights the sand's mist.
    c += glow * rung * smoothstep(.5, 0., tall) * .3;
    s.colour = vec3f(0.);
    s.glow = c;
    s.rough = .08;
    s.normal = n;
    return s;
}

// Raked sand: furrows that run with the way and swerve round what lies there.
fn gravel(p: Point, plain: Stuff) -> Stuff {
    var s = plain;
    let q = vec3f(p.at.x + frame.own[0].y, p.at.y, p.at.z);
    let broad = ringed(q * .2, RING * .2);
    let grains = ringed(q * 13., RING * 13.) - .5;
    let far = distance(p.at, frame.at);
    let seen = 1. - smoothstep(16., 44., far);
    let phase = q.z * 11. + broad * 26.;
    let furrow = sin(phase) * seen;
    s.colour = mix(vec3f(.25, .21, .27), vec3f(.40, .30, .31), smoothstep(.3, .7, broad)) * (1. + .14 * furrow + .5 * grains * seen);
    s.normal = normalize(p.normal - vec3f(0., 0., 1.) * cos(phase) * .34 * seen);
    s.rough = .92;
    // Grains of crystal catch the eye here and there.
    let fleck = step(.995, hash3(floor(q * 28.)));
    s.glow = hue_of(hash3(floor(q * 28.) + 7.)) * fleck * seen * (.15 + 1.2 * frame.sound.z);
    return s;
}

// Banks of mist, soft on every side.
fn crystal_sheet(p: Point, face: vec3f) -> vec4f {
    let u = p.uv;
    let drift = swing(.05) * 2.;
    let n = noise(vec3f((p.at.x + frame.own[0].y) * .22, p.at.y * .9, p.home.w * 30. + drift * .2));
    let across = sin(u.x * PI);
    let along = smoothstep(0., .25, u.y) * smoothstep(1., .3, u.y);
    let much = across * across * along * smoothstep(.2, .8, n) * .65;
    let colour = mix(vec3f(.50, .32, .44), vec3f(.46, .42, .66), u.y) * tint();
    return vec4f(colour * much, much);
}

// ---- behind everything ----------------------------------------------------------------------

fn crystal_sky(way: vec3f) -> vec3f {
    var c = opal(way);
    // Thin high clouds.
    let up = max(way.y, 0.) + .1;
    let at = way.xz / up;
    let turned = swing(2. * PI / TURN);
    let wisps = fbm(vec3f(at.x * .35, at.y * 1.6, 3.) + vec3f(cos(turned), 0., sin(turned)) * 3.);
    c = mix(c, vec3f(.90, .52, .48), smoothstep(.5, .75, wisps) * smoothstep(.02, .14, way.y) * .5);
    // Ranges of crystal peaks, far beyond.
    let az = atan2(way.x, -way.z);
    for (var i = 0u; i < 3u; i++) {
        let k = f32(i);
        let scale = 16. + 9. * k;
        let cell = az * scale + k * 3.7 + frame.own[0].x * .0;
        let id = floor(cell);
        let f = fract(cell) - .5;
        let high = (.02 + .12 * hash3(vec3f(id, k, 1.)) * hash3(vec3f(id, k, 4.))) * (1. - .25 * k);
        let wide = .16 + .3 * hash3(vec3f(id, k, 2.));
        let ridge = -.015 + high * saturate((1. - abs(f) / wide) * 1.6) - .006 * k;
        if way.y < ridge {
            let lit = step(0., f);
            let body = mix(vec3f(.12, .12, .30), vec3f(.36, .22, .40), lit);
            let mist_ = smoothstep(ridge - .07, -.02, way.y);
            c = mix(c, body, (.55 + .13 * k) * (1. - .7 * mist_));
        }
    }
    // The haze at the horizon.
    c = mix(c, vec3f(.62, .36, .42), exp(-abs(way.y) * 26.) * .6);
    return c;
}

fn crystal_glance(way: vec3f) -> vec3f { return opal(normalize(vec3f(way.x, abs(way.y), way.z))) * .8; }

// ---- motes of light ------------------------------------------------------------------------------

fn crystal_spark(g: Grain) -> vec3f {
    let much = step(.6, g.r.x);
    return (hue_of(g.r.y) * .6 + .5) * (.05 + 2.6 * g.high * g.hot + 1.5 * g.struck) * much;
}

fn crystal_drift(spark_: Spark, g: Grain) -> Spark {
    var s = spark_;
    s.at.z = -5. - g.r.z * 22.;
    s.at.y = -3.2 + fract(g.r.y + rounds(.012 + .01 * g.r.z)) * 8.;
    s.size = (.01 + .03 * g.r.x * g.r.x * g.r.x) * (1. + g.high * g.hot) * step(.5, of_world(weights(s.at.x), CRYSTAL)) * (1. - g.hall);
    return s;
}
