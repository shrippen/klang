// City at night.

// Its rain on the pane.
const city_wet = 1.;

fn city_bend(at: vec3f, c: Corner, x: f32, w: f32) -> vec3f {
    // Where the city ends its houses sink into the ground.
    var p = at;
    // What stands on a roof goes by its house (`ON_TOP` of `city.rs`), or it stays behind.
    let house = x + select(0., c.home.z, c.home.w < 0.);
    let there = weights(house);
    let up = smoothstep(.12, .95, select(w, of_world(there, CITY), c.home.w < 0.));
    // Towards the sea they have sunk into the street before the quay, so none stands in
    // the water.
    let sea = of_world(there, COAST);
    let stands = up * (1. - smoothstep(.02, .3, sea));
    // Before the alps the valley lies far below: what is left of the city goes under it.
    let under = 130. * smoothstep(.02, .45, of_world(there, ALPS) + of_world(there, JUNGLE));
    p.y = STREET + (p.y - STREET) * stands - (1. - stands) * 3. - select(0., 90., sea > .45) - under;
    return p;
}

// A lit room behind a window: where the look through it meets the walls inside.
fn room(uv: vec2f, look: vec3f, seed: f32) -> vec3f {
    let size = vec3f(1., 1., 1.3);
    let into = vec3f(look.xy, max(look.z, .05));
    let start = vec3f(uv, 0.);
    let to = select(start, size - start, into > vec3f(0.)) / max(abs(into), vec3f(1e-3));
    let t = min(to.x, min(to.y, to.z));
    let hit = start + into * t;
    var wall = .55 + .35 * step(to.z, t + 1e-3);
    wall *= mix(.55, 1., hit.y) * (1. - .35 * hit.z);
    // Something stands before the back wall.
    let thing = step(hit.y, .25 + .5 * hash1(seed + floor(hit.x * 4.))) * step(to.z, t + 1e-3);
    return vec3f(wall * (1. - .7 * thing));
}

// How much of a pixel `wide` metres a line `half_` metres to each side covers, `off` from its
// middle: a line thinner than a pixel dims instead of jumping as the eye moves.
fn stripe(off: f32, half_: f32, wide: f32) -> f32 {
    return max(min(off + wide * .5, half_) - max(off - wide * .5, -half_), 0.) / wide;
}

fn house(p: Point, plain: Stuff) -> Stuff {
    var s = plain;
    let size = p.home.zw;
    let id = floor(p.stuff.w * 977.);
    let front = abs(p.normal.z) > .5;
    if p.normal.y > .5 { s.rough = .9; return s; }

    let along = select(p.raw.z * size.x * .8, p.raw.x * size.x, front);
    let q = vec2f(along + 200., (p.raw.y + .5) * size.y);
    let pane = vec2f(1.5 + .9 * hash1(id), 2.7);
    let count = max(floor(size.x / pane.x), 2.);
    let cell = floor(q / pane);
    let f = fract(q / pane);
    let far = distance(p.at, frame.at);
    let blur = clamp(far * .0006, .004, .2);
    let inside = smoothstep(.16 - blur, .16 + blur, f.x) * smoothstep(.84 + blur, .84 - blur, f.x)
        * smoothstep(.22 - blur, .22 + blur, f.y) * smoothstep(.82 + blur, .82 - blur, f.y);
    let ledge = smoothstep(.1, .0, f.y);
    let grime = .7 + .6 * fbm(vec3f(q * .35, id));
    s.colour *= grime * (1. + .5 * ledge);

    let r = hash1(cell.x * 3.1 + cell.y * 17.7 + id);
    let v = normalize(p.at - frame.at);
    let look = select(vec3f(v.z * sign(p.normal.x), v.y, abs(v.x)), vec3f(v.x, v.y, abs(v.z)), front);
    // Some lights follow the middle of the sound, some stay.
    let alive = mix(1., .6 + .7 * heard(.3 + .4 * hash1(r * 91.), far * .008), step(.6, hash1(r * 37.)));
    // Few rooms are bright, most dim: amber, straw, now and then a cold screen.
    // A build fills house after house with light, a drop all of them; a calm part has fewer.
    let turn = hash1(id + 17.);
    let filled = max(smoothstep(turn, turn + .2, frame.course.y * 1.2), glory());
    let on = step(.62 + .2 * frame.course.x - .5 * filled, r) * (.07 + .9 * pow(hash1(r * 53.), 2.) + .3 * filled)
        * (1. - .35 * frame.course.x);
    var cosy = mix(vec3f(1., .34, .07), vec3f(1., .66, .28), hash1(r * 29.));
    cosy = mix(cosy, vec3f(.3, .55, 1.), step(.92, hash1(r * 71.)));
    // Bright sound, colder rooms.
    cosy = mix(cosy, vec3f(.6, .78, 1.), .45 * frame.course.z);
    // The hi-hat flickers in single rooms.
    let struck = frame.hits.z * step(.9, hash1(r * 97. + counted()));
    var light = cosy * (on * alive + .28 * struck);
    let within = saturate((f - vec2f(.16, .22)) / vec2f(.68, .6));
    if far < 90. { light *= room(within, look, r * 40.) * 1.5; }
    // A blind half drawn, and the frame's cross.
    light *= 1. - .6 * step(1. - hash1(r * 13.) * .8, within.y);
    light *= 1. - .7 * smoothstep(.03 + blur, .0, abs(within.x - .5)) * step(far, 70.);

    // One band of the sound as a column of light: every third gap between windows.
    let band = hash1(id + 5.);
    // Every second column jumps up on the beat, all a little with a hit of the bass.
    // Each a little later than its neighbour: the street answers a hit as a wave.
    let sung = heard(band, far * .008 + .2 * hash1(id + 21.));
    // No lamp of their own: they jump while the lanterns duck.
    let turn_ = 1. - takes_turn(id * 977.);
    let height = sung + (.65 * frame.beat.x + .5 * frame.hits.x) * turn_;
    // Metres of the wall under one pixel, and a little more.
    let wide = 1.4 * pixel(p.at);
    let across = wide / max(abs(dot(p.normal, v)), .25);
    let border = .5 - abs(f.x - .5);
    let line = stripe((border - .03) * pane.x, .03 * pane.x, across) * step(.5, fract(cell.x / 2. + .25));
    let up = (p.raw.y + .5);
    // Dashes, 0.9 m apart; far off, only their mean is left.
    let dash = stripe((fract(q.y / .9) - .59) * .9, .37, wide);
    let steps = mix(dash, .82, saturate(wide * 3. - .5));
    var neon = mix(vec3f(.05, .85, .75), mix(vec3f(1., .12, .42), vec3f(1., .45, .05), step(.6, hash1(id + 11.))), step(.42, hash1(id + 9.)));
    neon = mix(neon, vec3f(.45, .7, 1.), .4 * frame.course.z);
    let shown = step(.35, hash1(id + 13.)) * select(.35, 1., front);
    // Its pieces: struck by the hi-hat one by one, broken up by a rough sound.
    let piece = hash1(floor(q.y / .9) + id * 7.);
    let struck_ = frame.hits.z * step(.7, fract(piece + counted() * .618));
    // A jump adds length more than light: the city must not flash.
    let lit_ = smoothstep(height + .02, height - .02, up) * max(sung, min(height, .11)) * (1. - .6 * frame.course.x)
        * (1. - .8 * frame.course.w * step(.55, piece));
    // A hit of the mids flares them.
    let jumps = 1. + .15 * frame.hits.y;
    s.glow = light * inside + neon * line * steps * (lit_ * jumps + .1 * struck_) * shown * 2.4 * (.4 + up);
    // A drop: the roofs' edges light up all along the skyline.
    let under = (.5 - p.raw.y) * size.y;
    // Warmer than the neon, and more of it on the wall than over lit panes.
    s.glow += mix(neon, vec3f(1., .62, .34), .7) * glory() * crown(under, along) * (1. - .6 * inside);

    s.rough = mix(s.rough, .08, inside);
    if q.y < 3.6 && front { return shop(s, q, v, id, across); }
    return s;
}

// How far `p` is from the line from `a` to `b`.
fn stroke(p: vec2f, a: vec2f, b: vec2f) -> f32 {
    let ab = b - a;
    return length(p - a - ab * saturate(dot(p - a, ab) / dot(ab, ab)));
}

// Script of bent glass tubes: each letter a few strokes picked by its number. `p` in metres
// from the word's lower left, .44 high, a letter every .4.
fn neon_word(p: vec2f, seed: f32, letters: f32, wide: f32) -> f32 {
    let n = floor(p.x / .4);
    if n < 0. || n >= letters || p.y < -.1 || p.y > .54 { return 0.; }
    let o = vec2f(p.x - n * .4, p.y);
    let k = u32(hash1(seed + n * 7.) * 61.) + 3u;
    var d = stroke(o, vec2f(.05, 0.), vec2f(.05, .44));
    if (k & 1u) != 0u { d = min(d, stroke(o, vec2f(.05, .44), vec2f(.28, .44))); }
    if (k & 2u) != 0u { d = min(d, stroke(o, vec2f(.05, .22), vec2f(.28, .22))); }
    if (k & 4u) != 0u { d = min(d, stroke(o, vec2f(.05, 0.), vec2f(.28, 0.))); }
    if (k & 8u) != 0u { d = min(d, stroke(o, vec2f(.28, .22), vec2f(.28, .44))); }
    if (k & 16u) != 0u { d = min(d, stroke(o, vec2f(.28, 0.), vec2f(.28, .22))); }
    if (k & 32u) != 0u { d = min(d, stroke(o, vec2f(.05, .44), vec2f(.28, 0.))); }
    // Far off the tube is widened to the pixel and dimmed by as much.
    let thin = 1. / (1. + 300. * wide * wide);
    return exp(-d * d * 900. * thin) * sqrt(thin) + .18 * exp(-d * d * 90.);
}

// A shop at street level: a window with its display, a door, a name in neon over both.
// `q`: metres along the house and up from the street.
fn shop(wall: Stuff, q: vec2f, v: vec3f, id: f32, wide: f32) -> Stuff {
    var s = wall;
    let n = floor(q.x / 4.6);
    let seed = hash1(n * 7. + id);
    // Half of them have the door on the left.
    let along = fract(q.x / 4.6) * 4.6;
    let g = select(along, 4.6 - along, hash1(n + id * .7) > .5);
    let h = q.y;
    s.colour *= .5;
    s.glow = vec3f(0.);
    if seed < .2 { return s; }

    let hue = mix(vec3f(1., .12, .3), mix(vec3f(.05, .75, .85), vec3f(1., .5, .06), step(.6, hash1(seed * 31.))), step(.35, hash1(seed * 17.)));
    let lamp = mix(vec3f(1., .55, .22), vec3f(.7, .82, 1.), step(.75, hash1(seed * 5.)));
    if g > .3 && g < 2.95 && h > .6 && h < 2.55 {
        // Behind the glass: lit from above, goods on two shelves, a room with depth.
        let uv = vec2f((g - .3) / 2.65, (h - .6) / 1.95);
        var light = lamp * room(uv, v, seed * 40.) * (.05 + .3 * uv.y * uv.y);
        let shelf = fract(uv.y * 2.2);
        let item = hash1(floor(g * 3.3) + floor(uv.y * 2.2) * 9. + seed * 80.);
        let goods = step(shelf, .2 + .55 * item) * step(.3, item) * step(.12, fract(g * 3.3));
        light = mix(light, hue * .05 * (.5 + shelf), goods);
        light *= 1. - .8 * step(shelf, .07);
        let mullion = step(abs(g - 1.62), .045) + step(g, .38) + step(2.87, g) + step(2.47, h) + step(h, .68);
        s.glow = light * (1. - saturate(mullion)) * (.85 + .3 * frame.sound.y + .2 * frame.hits.y);
        s.colour = vec3f(.015);
        s.rough = .08;
    } else if g > 3.2 && g < 4.15 && h < 2.55 {
        let pane = step(abs(g - 3.675), .3) * step(1.1, h) * step(h, 2.3);
        s.glow = lamp * pane * (.03 + .06 * smoothstep(1.1, 2.3, h));
        s.colour = vec3f(.035, .018, .012);
        s.rough = .35;
    }
    // The awning's underside and the fascia with the name.
    if h > 2.6 && h < 2.78 { s.colour = hue * .12; s.glow = hue * .02; }
    if h > 2.8 && h < 3.55 {
        s.colour = vec3f(.012, .012, .016);
        let letters = 4. + floor(hash1(seed * 71.) * 5.);
        let word = neon_word(vec2f(along - 2.3 + letters * .2, h - 2.95), seed * 100., letters, wide);
        // Single signs glitter with the hi-hat.
        let struck = frame.hits.z * step(.6, hash1(seed * 43. + counted() * .618));
        // Between the lanterns' beats, like the columns above.
        s.glow = hue * word * (2.6 + .5 * frame.beat.x * (1. - takes_turn(seed * 977.)) + .9 * struck);
    }
    // The pavement before it.
    if h < .3 { s.glow = lamp * .025; }
    return s;
}

// The cars' lights in the wet road: drawn out from under them towards the eye. They stand
// where `driver` in `city.rs` puts them, by its rule and its numbers.
fn beams(at: vec3f) -> vec3f {
    let spacing = PERIOD / CARS;
    var sum = vec3f(0.);
    for (var lane = 0u; lane < 2u; lane++) {
        let way = select(-1., 1., lane == 0u);
        let z = select(FAR_LANE, NEAR_LANE, lane == 0u);
        let speed = way * (CAR_SPEED + f32(lane) * LANE_FASTER);
        let ahead = at.z - z;
        if ahead < -.5 || ahead > 4.5 { continue; }
        let along = at.x + frame.own[0].x - speed * frame.own[0].w;
        let first = floor(fract(along / PERIOD) * CARS);
        let ripple = .6 + .8 * ringed(vec3f(frame.own[0].w * 2., at.x * 2., at.z * 7.), vec3f(TURN * 2., 0., 0.));
        let fall = smoothstep(-.5, .9, ahead) * smoothstep(4.5, 1., ahead);
        for (var k = -1; k <= 1; k++) {
            let i = (first + f32(k) + CARS) % CARS;
            let car = (i + JITTER * fract((i + f32(lane) * LANE_SHIFT) * JITTER_STEP)) * spacing;
            let off = (fract((along - car) / PERIOD + .5) - .5) * PERIOD;
            let head = off - way * 2.9;
            let tail = off + way * 2.9;
            sum += (vec3f(.9, .7, .42) * exp(-head * head * 2.5) + vec3f(.5, .015, .008) * exp(-tail * tail * 5.)) * fall * ripple;
        }
    }
    return sum;
}

// Along WAY: wet and dry places (in tens, see `ringed_fbm`), and lit fronts, 11 m each.
const PUDDLES = 340.;
const FRONTS = 191.;

fn street(p: Point, plain: Stuff) -> Stuff {
    var s = plain;
    let x = p.at.x + frame.own[0].y;
    let q = vec3f(x, 0., p.at.z);
    let wet = smoothstep(.38, .6, ringed_fbm(q * vec3f(PUDDLES / WAY, 1., .3), vec3f(PUDDLES, 0., 0.)));
    let walk = step(-13.9, p.at.z) + step(p.at.z, -20.);
    let dash = step(abs(p.at.z + 16.95), .07) * step(.5, fract(x / 5.));
    let tile = max(smoothstep(.96, .99, fract(x / .8)), smoothstep(.96, .99, fract(p.at.z / .8))) * walk;
    s.colour = mix(vec3f(.022), vec3f(.06, .056, .052), walk) * (.7 + .6 * ringed(q * 9., RING * 9.)) * (1. - .5 * tile) + dash * .3;
    s.rough = mix(.62, .12, wet * (1. - .6 * walk));
    s.normal = uneven_ring(p.normal, q * vec3f(5., 1., 5.), mix(.25, .03, wet), RING * 5.);
    // What the wet street mirrors of the lit fronts, drawn out towards the eye.
    let v = normalize(p.at - frame.at);
    let reach = (-20.5 - p.at.z) / min(v.z, -.05);
    let seen = x + v.x * reach;
    let house_ = again(floor(seen / WAY * FRONTS), FRONTS);
    let hue = mix(vec3f(1., .5, .2), mix(vec3f(.05, .8, .7), vec3f(1., .15, .4), step(.5, hash1(house_ + .3))), step(.45, hash1(house_)));
    let streak = smoothstep(.2, .8, ringed(vec3f(seen * 1.1, p.at.z * .25, 1.), RING * 1.1));
    s.glow = hue * streak * streak * wet * (.08 + .1 * heard(hash1(house_ + .7), .15)) * step(p.at.z, -5.) * step(-20.5, p.at.z);
    // The hi-hat: rain glitters where the headlights fall.
    let grain = hash3(vec3f(again(floor(x * 6.), WAY * 6.), counted(), floor(p.at.z * 3.)));
    s.glow += beams(p.at) * (.35 + .65 * wet) * (1. + 1.6 * frame.hits.z * step(.85, grain));
    // Bass in the puddles: the lanterns' mirror under each (`LAMP_STEP`: `LAMPS` of `city.rs`).
    let under = (fract((p.at.x + frame.own[0].x) / LAMP_STEP) - .5) * LAMP_STEP;
    let puddle = wet * exp(-under * under * .05) * step(-20.5, p.at.z) * step(p.at.z, -5.);
    // The beat in every second of them.
    let lantern = floor((p.at.x + frame.own[0].x) / LAMP_STEP);
    s.glow += vec3f(1., .5, .16) * puddle * (.025 * frame.sound.x + .34 * frame.hits.x * takes_turn(lantern) + .16 * pulse(lantern));
    return s;
}

const MOON = vec3f(.502, .3, -.81);

fn city_sky(way: vec3f) -> vec3f {
    let y = max(way.y, 0.);
    let low = frame.sound.x;
    var c = mix(vec3f(.085, .04, .09), vec3f(.006, .009, .034), pow(y, .42));
    c += stars(way) * .3 * smoothstep(.12, .45, y);
    // The clouds drift by .012 a second, round a circle as long as TURN.
    let turned = swing(2. * PI / TURN);
    let drift = vec3f(sin(turned), 0., 1. - cos(turned)) * (.012 * TURN / (2. * PI));
    let cloud = smoothstep(.42, .78, fbm(vec3f(way.x * 3., way.y * 12., way.z * 3.) + drift));
    // The city lights its clouds from below.
    c = mix(c, vec3f(.10, .05, .075) * (.55 + .75 * low) * (1. - y), cloud * .8 * (1. - y));
    let m = dot(way, normalize(MOON));
    let face = smoothstep(.99925, .99945, m);
    c = mix(c, vec3f(1.5, 1.42, 1.2) * (.75 + .35 * noise(way * 90.)), face * (1. - cloud * .6));
    c += vec3f(.20, .20, .26) * pow(max(m, 0.), 300.) * (1. - face);
    // A build warms the horizon, a drop lights the sky behind the skyline.
    let low_ = exp(-y * 5.);
    c += (vec3f(.04, .015, .03) * frame.course.y + vec3f(.22, .1, .14) * glory()) * low_;
    return c;
}

fn city_glance(way: vec3f) -> vec3f {
    let y = way.y;
    let sky_ = mix(vec3f(.10, .05, .07), vec3f(.008, .012, .04), saturate(y * 1.6));
    let lights = vec3f(.30, .15, .07) * (.4 + .9 * frame.sound.x) * exp(-y * y * 25.);
    var c = sky_ + lights;
    // Where the card is fine: the neon signs stand in every mirror as coloured streaks,
    // on lacquer, wet road and dark panes.
    if frame.airsteps > 0u {
        let q = way.x / (abs(way.z) + .25);
        let signs = smoothstep(.55, 1., sin(q * 9.) * sin(q * 3.7 + 1.));
        let hue = mix(vec3f(.9, .1, .35), vec3f(.05, .6, .55), step(0., sin(q * 2.3)));
        c += hue * signs * exp(-(y - .08) * (y - .08) * 40.) * .3;
    }
    return c;
}

// Fine rain.
fn city_spark(g: Grain) -> vec3f {
    return vec3f(.30, .28, .34) * (.25 + .4 * frame.sound.x + 2.5 * g.struck);
}

// It falls.
fn city_drift(spark_: Spark, g: Grain) -> Spark {
    var s = spark_;
    s.at.y = fract(g.r.y - rounds(.9)) * 16. + STREET;
    return s;
}
