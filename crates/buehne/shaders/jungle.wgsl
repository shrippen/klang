// A rain forest at dusk. Quiet: fireflies, a fine drizzle, warm light. Loud: the rain sets
// in, steam rises with the bass, blossoms and toadstools answer the beat, lightning far off.

const jungle_wet = .7;
// `Kind::Jungle`, `RIVER` of `jungle.rs`.
const JUNGLE = 5u;
const JUNGLE_RIVER = -16.4;
const JUNGLE_SUN = vec3f(.58, .56, -.59);

fn jungle_loud() -> f32 { return smoothstep(.2, .8, frame.sound.w + .25 * frame.course.y); }

// A soft flash far off now and then when it is loud: up within half a second, then out.
fn jungle_flash() -> f32 {
    let t = fract(rounds(.11));
    let nth = floor(t * 1.);
    return .6 * smoothstep(0., .1, t) * exp(-t * 9.) * smoothstep(.35, .8, frame.sound.w) * (1. - nth);
}

// Metres from the train of a place that goes round in `span` (a whole part of WAY).
fn jungle_round(x: f32, span: f32) -> f32 { return fract((x - frame.own[0].y) / span + .5) * span - span * .5; }

fn jungle_bend(at: vec3f, c: Corner, x: f32, w: f32) -> vec3f {
    var p = at;
    let code = c.home.z;
    var there = w;
    if code == 4. {
        // Rain: a box of it round the train; as much of it as it rains.
        let heavy = .12 + .88 * saturate(jungle_loud() * .7 + frame.sound.z * .5);
        let along = jungle_round(c.home.w * 52.5, 52.5);
        let fall = fract(c.stuff.w - rounds(.55 + .2 * c.home.w));
        p = c.at;
        p.x = c.at.x - c.hub.x + along - fall * 2.4;
        p.y += fall * -20. + 11.;
        let there_ = of_world(weights(along), JUNGLE);
        if fract(c.stuff.w * 13.7) > heavy * smoothstep(.3, .9, there_) { p.y -= 500.; }
        // None under a platform's roof.
        let roofs = frame.own[PLATFORMS];
        if min(abs(along - roofs.x), abs(along - roofs.y)) < 27. { p.y -= 500.; }
        // Leaning with the wind, longer in a downpour.
        p.x -= (at.y - c.hub.y) * .14;
        p.y += (p.y - (c.hub.y + fall * -20. + 11.)) * jungle_loud();
        return p;
    }
    let two = frame.own[PLATFORMS];
    if p.z > -10. && min(abs(x - two.x), abs(x - two.y)) < 27. { p.y -= 60.; }
    if code == 1. { there = of_world(weights(p.x), JUNGLE); }
    let gone = 1. - smoothstep(.1, .9, there);
    p.y -= gone * gone * 110.;
    let seed = c.home.w;
    if code == 2. {
        // Leaves and vines move with the air; the bass pushes.
        let out = length(c.raw.xz) + abs(c.raw.y) * .5;
        let push = .025 + .1 * frame.sound.x + .09 * frame.hits.x;
        let sway = sin(swing(1.3) + seed * 40. + c.hub.x * .2) + .5 * sin(swing(3.4) + seed * 17. + out * 4.);
        let size = length(c.at - c.hub);
        p.x += sway * push * out * min(size, 2.5);
        p.y += sin(swing(2.2) + seed * 23. + out * 5.) * push * .5 * out * min(size, 2.);
    }
    if code == 3. {
        // A macaw: beats and glides, circles; livelier with the highs.
        let beat = sin(swing(9. + 3. * seed) + seed * 40.);
        let gliding = smoothstep(.2, .8, sin(swing(.6) + seed * 17.));
        p.y += saturate(abs(c.raw.z) / .68) * beat * .3 * (1. - gliding * .8);
        let a = swing(.3 + .14 * seed) + seed * 6.28;
        p += vec3f(cos(a) * 5., sin(a * 2.) * 1.1 + frame.sound.z * 1.5 * seed, sin(a) * 2.5);
    }
    return p;
}

// ---- air ----------------------------------------------------------------------------------

// Shafts of light that fall through a hole in the canopy, up right: bands round that spot.
fn jungle_shafts(way: vec3f) -> f32 {
    let off = way - normalize(JUNGLE_SUN);
    // Out of their reach nothing needs asking.
    if dot(off, off) > 2.5 { return 0.; }
    let a = atan2(off.y, off.x);
    let turn = swing(.05);
    let n = noise(vec3f(a * 7. + sin(turn) * 1.5, 2., 0.)) * .7 + noise(vec3f(a * 16. - sin(turn) * 2., 5., 0.)) * .3;
    let reach = exp(-dot(off, off) * 1.1) * smoothstep(.1, .5, length(off));
    return smoothstep(.5, .8, n) * reach * (1. - .75 * jungle_loud());
}

// Mist that lies in the ravine and climbs with the bass, over what is at `at`.
fn jungle_air(at: vec3f, stuff: Stuff) -> Stuff {
    var s = stuff;
    let way = at - frame.at;
    let far = length(way);
    var mist = 0.;
    // Near things stay clear: no need to ask the noise.
    if far > 22. {
        let q = vec3f(at.x + frame.own[0].y, at.y, at.z);
        let rise = frame.course.y;
        let top = -12. + 8. * max(rise, jungle_loud() * .7);
        let puffs = ringed(q * vec3f(.05, .2, .06), RING * .05) * .7 + ringed(q * vec3f(.17, .5, .2), RING * .17) * .3;
        mist = smoothstep(top + 3., top - 6., at.y + (puffs - .5) * 16.) * smoothstep(.4, .72, puffs);
        mist *= smoothstep(22., 48., far) * (.55 + .35 * jungle_loud());
        // A veil behind the first crowns parts near from far.
        let veil = smoothstep(52., 75., far) * smoothstep(8., -6., at.y + (puffs - .5) * 26.);
        mist = max(mist, veil * .3 * smoothstep(.3, .7, puffs));
    }
    let haze = mix(vec3f(.018, .1, .13), vec3f(.05, .1, .2), jungle_loud());
    let warm = vec3f(.9, .55, .18) * jungle_shafts(way / max(far, 1e-3)) * smoothstep(8., 90., far) * .2;
    s.colour *= 1. - mist;
    s.glow = mix(s.glow, haze * tint(), mist) + warm + vec3f(.08, .1, .16) * jungle_flash() * smoothstep(40., 140., far);
    s.rough = mix(s.rough, 1., mist);
    return s;
}

// ---- what things are made of -------------------------------------------------------------

// The floor of the forest, rock where it is steep, the river in its bed.
fn jungle_soil(p: Point, plain: Stuff) -> Stuff {
    var s = plain;
    let q = vec3f(p.at.x + frame.own[0].y, p.at.y, p.at.z);
    let fine = ringed(q * 1.4, RING * 1.4);
    let mid = ringed(q * .3, RING * .3);
    var n = uneven_ring(p.normal, q * .9, 8., RING * .9);
    var moss = mix(vec3f(.008, .028, .012), vec3f(.05, .11, .018), smoothstep(.3, .75, mid + fine * .3 - .15));
    let beds = ringed(vec3f(q.x * .06, q.y * .55 + mid * 2., q.z * .06), RING * .06);
    let seams = ringed(vec3f((q.x + q.z) * .5, q.y * .06, 1.), vec3f(RING.x * .5, 0., 0.));
    let rock = mix(vec3f(.02, .03, .03), vec3f(.13, .11, .075), smoothstep(.25, .8, beds)) * (.5 + .9 * seams) * (.7 + .6 * fine);
    let steep = smoothstep(.72, .5, p.normal.y + (mid - .5) * .3);
    s.colour = mix(moss, mix(rock, moss, smoothstep(.55, .75, ringed(q * .9, RING * .9)) * .6), steep);
    s.rough = .75;
    let wet = smoothstep(JUNGLE_RIVER + 1.2, JUNGLE_RIVER, p.at.y);
    s.colour *= 1. - .5 * wet;
    if p.at.y < JUNGLE_RIVER && p.at.z < -12. {
        // Water: dark and smooth, its ripples running, the sky's last light on it.
        let run = frame.own[0].y * 0.;
        n = uneven_ring(vec3f(0., 1., 0.), q * vec3f(.9, 1., 2.2) + vec3f(run, sin(swing(.7)) * .6, 0.), .7 + frame.sound.x, RING * .9);
        s.colour = vec3f(.004, .02, .022);
        s.rough = .06;
        // Threads of foam at the banks and glow of the toadstools.
        let foam = smoothstep(.55, .75, ringed(q * vec3f(.5, 1., 1.6), RING * .5)) * smoothstep(JUNGLE_RIVER - .6, JUNGLE_RIVER, p.at.y);
        s.glow = vec3f(.1, .2, .2) * foam;
    }
    if p.at.z > -5.5 {
        s.colour = vec3f(.05, .04, .028) * (.4 + 1.3 * ringed(q * 7., RING * 7.));
        n = p.normal;
    }
    s.normal = n;
    return jungle_air(p.at, s);
}

// A leaf: waxy, with its veins, light shining through from behind.
fn jungle_leaf(p: Point, plain: Stuff) -> Stuff {
    var s = plain;
    let rib = smoothstep(.1, 0., abs(p.uv.x - .5));
    s.colour *= (1. + .5 * rib) * (.85 + .3 * fract(p.stuff.w + p.home.w * 7.));
    let v = normalize(p.at - frame.at);
    let through = pow(saturate(dot(v, frame.sun)), 3.);
    s.glow = s.colour * (frame.sunlight * (.05 + .5 * through) + frame.skylight * .22);
    s.rough = .5;
    return jungle_air(p.at, s);
}

fn jungle_bark(p: Point, plain: Stuff) -> Stuff {
    var s = plain;
    let turn = atan2(p.raw.z, p.raw.x);
    let grooves = noise(vec3f(turn * 9., p.raw.y * 9., 1.));
    let fine = noise(vec3f(turn * 31., p.raw.y * 90., 4.));
    s.colour *= .45 + .9 * grooves + .3 * fine;
    let q = vec3f(p.at.x + frame.own[0].y, p.at.y, p.at.z);
    let moss = smoothstep(.5, .66, ringed(q * .6, RING * .6) + (ringed(q * 2.3, RING * 2.3) - .5) * .3 - (p.raw.y - .25) * .5);
    s.colour = mix(s.colour, vec3f(.035, .1, .016) * (.6 + fine), moss);
    // Seen against the gap in the canopy its edge lights up.
    let v = normalize(frame.at - p.at);
    let rim = pow(1. - saturate(dot(normalize(p.normal), v)), 3.);
    s.glow = vec3f(.5, .32, .1) * rim * saturate(p.normal.x * .8 + .2) * .25;
    s.normal = uneven_ring(p.normal, q * vec3f(3., .8, 3.), 8., RING * 3.);
    return jungle_air(p.at, s);
}

// A blossom: it breathes with the sound and flares on a beat, every second one in turn.
fn jungle_bloom(p: Point, plain: Stuff) -> Stuff {
    var s = plain;
    let loud = jungle_loud();
    let heart = 1. - p.uv.y;
    let turn = takes_turn(p.stuff.w * 37.);
    let hit = .25 * (frame.beat.x * loud + frame.hits.y) * turn;
    let glow = .07 + .4 * loud + 2.4 * hit + .6 * glory();
    s.glow = mix(s.colour, vec3f(1., .85, .5), heart * heart * .7) * glow * (.35 + heart);
    s.colour *= .5;
    s.rough = .6;
    return jungle_air(p.at, s);
}

// A toadstool: its cap glows from within, with the bass.
fn jungle_shroom(p: Point, plain: Stuff) -> Stuff {
    var s = plain;
    let cap = smoothstep(.55, .62, p.raw.y);
    let spots = step(.72, noise(p.raw * 9. + p.stuff.w * 31.));
    let turn = takes_turn(p.stuff.w * 53.);
    let loud = jungle_loud();
    let glow = .16 + loud * (.7 + .3 * frame.sound.x + .5 * frame.hits.x * turn);
    s.glow = s.colour * glow * (cap * (.75 + 1.5 * spots) + .2);
    s.colour *= .25;
    s.rough = .5;
    return jungle_air(p.at, s);
}

// Old stone: joints, moss on what lies level.
fn jungle_stone(p: Point, plain: Stuff) -> Stuff {
    var s = plain;
    let q = vec3f(p.at.x + frame.own[0].y, p.at.y, p.at.z);
    let fine = ringed(q * 2., RING * 2.);
    let mid = ringed(q * .5, RING * .5);
    let row = floor(q.y / 1.4);
    let joint = max(smoothstep(.9, .99, abs(fract(q.y / 1.4) * 2. - 1.)), smoothstep(.93, .99, abs(fract(q.x / 2.1 + row * .4) * 2. - 1.)));
    s.colour *= (.5 + mid * .7 + fine * .4) * (1. - .55 * joint);
    let moss = smoothstep(.45, .7, mid + (fine - .5) * .5 + (p.normal.y - .3) * .4);
    s.colour = mix(s.colour, vec3f(.025, .09, .016) * (.5 + fine), moss);
    s.normal = uneven_ring(p.normal, q * 2.5, 5., RING * 2.5);
    s.rough = .85;
    return jungle_air(p.at, s);
}

// Falling water: streaks that run down, white where it breaks.
fn jungle_falls(p: Point, plain: Stuff) -> Stuff {
    var s = plain;
    let u = p.uv.x;
    let v = p.uv.y;
    let run = rounds(.6) * 64.;
    let streak = noise(vec3f(u * 34., v * 14. - run * .25, 1.)) * .6 + noise(vec3f(u * 80., v * 30. - run * .5, 2.)) * .4;
    // The sides fade out over a wide band that sways slowly and tears into threads.
    let side = abs(u - .5) * 2.;
    let sway = (noise(vec3f(v * 5. - run * .1, step(.5, u) * 7., 7.)) - .5) * .22;
    let edge = 1. - smoothstep(.34, .96, side + sway + (streak - .5) * .5);
    let ends = smoothstep(0., .07, v + (streak - .5) * .06) * (1. - .7 * smoothstep(.9, 1., v));
    let body = smoothstep(.15, .8, streak + .25 * v + .12 * jungle_loud());
    // A grain fixed to the screen stands for seeing through: no hard rim.
    let grain = fract(52.9829189 * fract(dot(floor(p.screen.xy), vec2f(.06711056, .00583715))));
    if edge * ends * (.55 + .45 * body) <= grain * .92 + .04 { discard; }
    s.colour = mix(vec3f(.06, .18, .2), vec3f(.55, .75, .76), body);
    s.glow = vec3f(.14, .27, .3) * (body + .15) * (.8 + .8 * jungle_loud()) + vec3f(.3, .4, .5) * jungle_flash() * body;
    s.rough = .35;
    return jungle_air(p.at, s);
}

// A drop on its way: it catches the light.
fn jungle_rain(p: Point, plain: Stuff) -> Stuff {
    var s = plain;
    s.glow = vec3f(.14, .24, .27) * (.5 + .7 * jungle_loud()) * (1. - .6 * p.uv.y) + vec3f(.4, .5, .7) * jungle_flash();
    s.colour = vec3f(0.);
    s.rough = 1.;
    return s;
}

fn jungle_macaw(p: Point, plain: Stuff) -> Stuff {
    var s = plain;
    s.colour *= .8;
    s.glow = s.colour * (.12 + .06 * frame.sound.z);
    s.rough = .55;
    return jungle_air(p.at, s);
}

// ---- sky ----------------------------------------------------------------------------------

// A skyline of treetops of kind `k`: how high it reaches at azimuth `a`.
fn jungle_treeline(a: f32, k: f32) -> f32 {
    let r = vec2f(cos(a), sin(a));
    let hills = noise(vec3f(r * (4. + 2. * k), k * 7.));
    let crowns = abs(noise(vec3f(r * (38. + 17. * k), k)) - .5);
    let leaves = noise(vec3f(r * 190., k * 3.));
    return (.055 + .06 * k) * (hills - .3) + .03 * crowns + .008 * leaves;
}

fn jungle_air_sky(way: vec3f) -> vec3f {
    let y = max(way.y, 0.);
    let loud = jungle_loud();
    var c = mix(vec3f(.5, .3, .08), vec3f(.04, .2, .23), smoothstep(.0, .22, y));
    c = mix(c, vec3f(.008, .045, .09), smoothstep(.18, .65, y));
    c = mix(c, c * vec3f(.35, .5, .75), loud);
    // The gap through which the last sun comes.
    let s = max(dot(way, normalize(JUNGLE_SUN)), 0.);
    c += vec3f(1.1, .62, .2) * (pow(s, 24.) * .6 + pow(s, 4.) * .16) * (1. - .7 * loud);
    return c;
}

fn jungle_sky(way: vec3f) -> vec3f {
    let flat_ = normalize(vec3f(way.x, max(way.y, 0.), way.z));
    var c = jungle_air_sky(flat_);
    let a = atan2(way.x, -way.z) + frame.own[0].y * (2. * PI / WAY);
    let r = vec2f(cos(a), sin(a));
    // Heaped cloud, darker when it pours; lightning lives in it.
    let heap = fbm(vec3f(r * 2.3, way.y * 7.));
    let cloud = smoothstep(.45, .72, heap) * smoothstep(.08, .24, way.y);
    c = mix(c, mix(vec3f(.1, .11, .13), vec3f(.012, .03, .055), jungle_loud()), cloud * .85);
    c += vec3f(.7, .8, 1.3) * jungle_flash() * cloud * smoothstep(.35, .7, noise(vec3f(r * 5., floor(frame.own[0].w * .11))));
    // Table mountains with falls, then two walls of treetops in the haze.
    let mesa = smoothstep(.46, .62, noise(vec3f(r * 3.1, 9.))) * (.175 + .02 * noise(vec3f(r * 11., 2.)));
    if way.y < mesa {
        let rock = mix(vec3f(.025, .085, .105), vec3f(.04, .12, .13), noise(vec3f(r * 9., way.y * 12.)));
        // Paler towards its foot, where the haze lies.
        c = mix(rock, c, .3 + .25 * smoothstep(.12, 0., way.y));
    }
    for (var i = 0u; i < 2u; i++) {
        let k = f32(i);
        let line = .105 - .075 * k + jungle_treeline(a, k);
        if way.y < line {
            let tufts = noise(vec3f(r * 260., way.y * 210.));
            let tone = mix(vec3f(.018, .08, .085), vec3f(.006, .032, .032), k) * (.75 + .5 * tufts);
            // Mist gathers at the foot of each wall.
            c = mix(tone, vec3f(.05, .14, .13), smoothstep(.0, -.09 - .02 * k, way.y - line + .05) * .7);
        }
    }
    c += vec3f(.9, .55, .18) * jungle_shafts(way) * .14;
    return c;
}

fn jungle_glance(way: vec3f) -> vec3f {
    return jungle_air_sky(normalize(vec3f(way.x, abs(way.y) + .12, way.z))) * .8;
}

// ---- fireflies and steam ------------------------------------------------------------------

// Fireflies first, then steam from the river and the falls' feet.
const JUNGLE_FLIES = 1000.;

fn jungle_spark(g: Grain) -> vec3f { return vec3f(.001); }

fn jungle_drift(spark_: Spark, g: Grain) -> Spark {
    var s = spark_;
    let loud = jungle_loud();
    if g.n < JUNGLE_FLIES {
        let along = jungle_round(g.r.x * 70., 70.);
        let z = -5. - g.r.z * g.r.z * 26.;
        let a = swing(.25 + .3 * g.r.y) + g.n;
        let b = swing(.4 + .2 * g.r.x) + g.n * 1.7;
        s.at = vec3f(along + sin(a) * 1.3, -6.5 + g.r.y * 10. + sin(b) * .8 - (-z) * .12, z + cos(a) * .9);
        // Each lights and fades at its own slow pace; on a beat every second one swells.
        let own_ = pow(.5 + .5 * sin(swing(1.1 + g.r.z) + g.n * 2.3), 3.);
        let beat = .4 * (frame.beat.x * loud + frame.hits.y) * takes_turn(g.n);
        let much = own_ * (.55 + .5 * loud) + 1.1 * beat;
        let tone = mix(vec3f(.75, 1., .18), vec3f(.15, .95, .8), step(.72, hash1(g.n * .37)));
        s.size = (.035 + .04 * g.r.z) * (1. + .7 * beat);
        s.colour = tone * much * 2.2;
        return s;
    }
    let k = g.n - JUNGLE_FLIES;
    let age = fract(rounds(.06 + .04 * g.r.x) + g.r.y);
    let falls = array<vec3f, 3>(vec3f(92., -13., -64.), vec3f(236., -9., -83.), vec3f(340., -12., -54.));
    var at = vec3f(0.);
    var much = 0.;
    if k < 300. {
        // Spray at the feet of the falls.
        let foot = falls[u32(k) % 3u];
        at = vec3f(near(foot.x) + (g.r.x - .5) * (9. + 8. * age), foot.y + age * (6. + 7. * loud) + g.r.z * 2., foot.z + (g.r.z - .5) * 6.);
        much = (.05 + .09 * loud);
        s.size = 1. + 3.5 * age;
    } else {
        // Steam off the river, thick and high with the bass.
        let along = jungle_round(g.r.x * 140., 140.);
        let z = -36. + (g.r.z - .5) * 16.;
        let bass = max(frame.course.y, loud * .7);
        at = vec3f(along + sin(swing(.3) + g.n) * 1.5, JUNGLE_RIVER + age * (2. + 17. * bass), z);
        much = .008 + .055 * bass;
        s.size = 1.2 + 4. * age;
    }
    s.at = at;
    s.colour = vec3f(.45, .75, .7) * much * smoothstep(0., .12, age) * (1. - age);
    return s;
}
