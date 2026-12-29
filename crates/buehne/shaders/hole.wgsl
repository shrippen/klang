// Black hole. Light rays are followed step by step and bend towards it.

const DISC_IN = 5.2;
const DISC_OUT = 21.0;
const DISC_UP = vec3f(.2107, .9576, .1963);
const hole_wet = 0.;
// Nothing of it is seen through.
fn hole_sheet(p: Point, face: vec3f) -> vec4f { return vec4f(0.); }

fn hole_bend(at: vec3f, c: Corner, x: f32, w: f32) -> vec3f {
    // Boulders tumble slowly and rise a little on the deep notes.
    let k = c.stuff.w;
    var d = at - vec3f(x, c.hub.yz);
    let a = swing((k - .5) * .5);
    let xy = turn2(a) * d.xy;
    let xz = turn2(swing(.1 * k)) * vec2f(xy.x, d.z);
    d = vec3f(xz.x, xy.y, xz.y) * smoothstep(.05 + .4 * k, .4 + .5 * k, w);
    let lift = sin(swing(.5) + k * 40.) * .4 + .5 * heard(.1, abs(c.hub.z) * .01);
    return vec3f(x, c.hub.y + lift, c.hub.z) + d;
}

fn boulder(p: Point, plain: Stuff) -> Stuff {
    var s = plain;
    let q = p.raw * 7. + p.stuff.w * 60.;
    let big = fbm(q);
    s.colour *= .4 + 1.1 * big;
    let pits = smoothstep(.62, .75, noise(q * 1.6));
    s.colour *= 1. - .5 * pits;
    s.normal = uneven(uneven(p.normal, q, .8), q * 4., .4);
    // The disc's light around the edge.
    let v = normalize(frame.at - p.at);
    let edge = pow(1. - saturate(dot(p.normal, v)), 4.);
    let deep = .14 + .2 * frame.sound.x + .3 * frame.hits.x + .3 * glory();
    s.glow = vec3f(1., .5, .2) * edge * saturate(dot(p.normal, frame.sun) + .35) * deep;
    return s;
}

fn nebula(way: vec3f) -> vec3f {
    let n = fbm(way * 3. + 2.);
    let m = fbm(way * 6. - 1.);
    let veil = vec3f(.022, .004, .05) * pow(n, 4.) * (2. + frame.beat.w) + vec3f(.002, .022, .034) * pow(m, 5.) * 4.;
    return stars(way) * .7 + veil;
}

// The gas within goes round faster than without, so its streams wind up. Every WOUND seconds
// (a whole part of TURN) they begin anew, melting over the last MELTS of them.
const WOUND = 240.;
const MELTS = 20.;

// Clumps and bands of the gas `t` seconds after its streams began.
// Drawn out along the orbit; over the radius nothing finer than several pixels.
fn streams(angle: f32, far: f32, t: f32) -> vec2f {
    let swirl = angle - t * 6. / pow(far, 1.15);
    let round_ = vec2f(cos(swirl), sin(swirl));
    return vec2f(noise(vec3f(round_ * 1.6, far * .55)), noise(vec3f(round_ * .7, far * .9 + 4.)));
}

// Gas of the disc at `at` (measured from the hole), moving round; light and how thick.
// `fine`: how much of its structure may show; where light was bent far it would shimmer.
fn disc(at: vec3f, way: vec3f, fine: f32) -> vec4f {
    let far = length(at);
    // A build draws the disc in.
    let build = frame.course.y;
    let outer = DISC_OUT - 6. * build;
    if far < DISC_IN || far > outer { return vec4f(0.); }
    let e1 = normalize(cross(DISC_UP, vec3f(0., 0., 1.)));
    let e2 = cross(DISC_UP, e1);
    let angle = atan2(dot(at, e2), dot(at, e1));
    let t = again(frame.own[0].w, WOUND);
    var gases = streams(angle, far, t);
    if t > WOUND - MELTS {
        gases = mix(gases, streams(angle, far, t - WOUND), smoothstep(WOUND - MELTS, WOUND, t));
    }
    let clumps = gases.x;
    let bands = gases.y;
    // Rings carry the spectrum outwards: lows inside first, each ring a little later. Wide
    // enough that neighbouring bands run into each other.
    let ring = saturate((far - DISC_IN) / (outer - DISC_IN));
    let sings = (heard(ring - .08, ring * .5) + heard(ring, ring * .5) + heard(ring + .08, ring * .5)) / 3.;
    let body = smoothstep(outer, outer * .4, far) * smoothstep(DISC_IN, DISC_IN + .8, far);
    var gas = mix(.75, smoothstep(.2, .8, clumps) * .9 + bands * bands * .9, fine);
    // A rough sound: torn gas.
    gas = mix(gas, gas * gas * 1.3, frame.course.w);
    // White gold inside, orange, then a deep red that turns violet at the rim.
    // Building, the heat reaches further out.
    let heat = ring * (1. - .45 * build);
    var hot = mix(vec3f(1.5, 1.05, .6), vec3f(1., .3, .035), smoothstep(.0, .25, heat));
    hot = mix(hot, vec3f(.36, .035, .02), smoothstep(.22, .55, heat));
    hot = mix(hot, vec3f(.1, .02, .14), smoothstep(.55, .95, heat));
    // Calm: cooler. Bright sound: whiter blue.
    hot *= mix(vec3f(1.), vec3f(.6, .75, 1.1), frame.course.x);
    hot *= mix(vec3f(1.), vec3f(.75, 1., 1.6), .7 * frame.course.z);
    // What moves towards the eye is brighter and bluer.
    let v = dot(normalize(cross(DISC_UP, at)), -way) * .72 / sqrt(far / DISC_IN);
    let beam = pow(1. + v, 2.5);
    let tint = mix(vec3f(1.), vec3f(.85, .95, 1.25), saturate(v));
    var light = (.55 + .25 * frame.sound.x + 1.6 * sings * sings) * (1. - .4 * frame.course.x)
        * (1. + .5 * build + .25 * glory());
    light += beat_wave(ring);
    // Hits: the bass within, the mids halfway out, the hi-hat in grains of the rim.
    light += frame.hits.x * .8 * (1. - smoothstep(.1, .45, ring))
        + frame.hits.y * .8 * smoothstep(.15, .3, ring) * smoothstep(.65, .45, ring)
        + frame.hits.z * 2.5 * smoothstep(.2, .5, ring) * smoothstep(.55, .75, bands);
    // The side turned to the eye glows more than the far one.
    let toward = 1. + .35 * saturate(dot(at / far, normalize(-frame.own[HOLE_AT].xyz)));
    return vec4f(hot * tint * body * gas * beam * light * toward * .85, body * saturate(gas * 1.3) * .9);
}

// The beat in the disc. Moving: a wave from the inner edge out, two beats long. Standing:
// every second quarter of the disc's width brightens softly.
fn beat_wave(ring: f32) -> f32 {
    let front = fract(frame.beat.z * .5);
    let off = ring - front;
    let wave = exp(-off * off * 70.) * saturate(frame.sound.w * 2. + frame.beat.x * 4.);
    return mix(.8 * pulse(ring * 4.), 1.4 * wave, moves());
}

// A drop: an arc of light over the shadow that slowly goes out. `off`: how close the ray
// passed; `up`: how high over the hole it looks.
fn drop_arc(off: f32, up: f32) -> vec3f {
    let radius = 10.5 + 4. * (1. - glory()) * moves();
    let d = off - radius;
    return vec3f(.8, .55, .4) * glory() * (exp(-d * d * 5.) + .18 * exp(-d * d * .4)) * smoothstep(-.02, .14, up);
}

fn hole_sky(way: vec3f) -> vec3f {
    let middle = frame.own[HOLE_AT].xyz;
    var p = -middle;
    var v = way;
    let turns = cross(p, v);
    let h2 = dot(turns, turns);
    if h2 > 40. * 40. || dot(p, v) > 0. { return nebula(way); }
    let arc = drop_arc(sqrt(h2), way.y - normalize(middle + vec3f(0., 0., -1e-3)).y);

    var sum = vec3f(0.);
    var through = 1.;
    p += v * max(-dot(p, v) - 38., 0.);
    // The first step begins a little differently in each direction: no rings of steps.
    p += v * hash3(way * 911.) * clamp(length(p) * .06, .1, .6);
    for (var i = 0; i < 150; i++) {
        let r2 = dot(p, p);
        let r = sqrt(r2);
        if r < 2.02 { through = 0.; break; }
        if (r > 42. && dot(p, v) > 0.) || through < .02 { break; }
        let step_ = clamp(r * .08, .07, 1.6);
        v = normalize(v - 3. * h2 * p / (r2 * r2 * r) * step_);
        let q = p + v * step_;
        let a = dot(p, DISC_UP);
        let b = dot(q, DISC_UP);
        if a * b < 0. {
            let fine = smoothstep(.55, .9, dot(v, way));
            let gas = disc(mix(p, q, a / (a - b)), v, fine);
            sum += through * gas.rgb;
            through *= 1. - gas.a;
        }
        p = q;
    }
    // Light that went round before it left draws two thin rings around the shadow.
    let off = sqrt(h2);
    let rings = exp(-(off - 5.45) * (off - 5.45) * 30.) + .45 * exp(-(off - 6.3) * (off - 6.3) * 14.);
    let struck = 1.5 * frame.hits.z + frame.hits.x + .5 * glory() + .6 * frame.beat.x * (1. - moves());
    let glow = vec3f(1.6, .95, .45) * rings * (.8 + .4 * frame.sound.x + struck);
    return sum + arc + through * (nebula(v) + glow);
}

fn hole_glance(way: vec3f) -> vec3f {
    let to = saturate(dot(way, frame.sun));
    return vec3f(.002, .002, .007) + vec3f(1.2, .55, .2) * (.7 + .3 * frame.sound.x) * pow(to, 9.) * .25;
}

// Dust that hangs.
fn hole_spark(g: Grain) -> vec3f {
    return vec3f(.55, .7, 1.1) * (.2 + 2.6 * g.high * g.hot + 2. * g.struck);
}

fn hole_drift(s: Spark, g: Grain) -> Spark { return s; }
