// Ink in clear water (`ride/ink.rs`): all of it is drawn behind everything, three depths of
// drops that unfold, seen through one another. Ink takes light away from a light ground and
// gives it on a dark one.

const ink_wet = 0.;
// `Kind::Ink`, `INK_DROPS`, `INK_AT`, `INK_LIFE`, `INK_DEPTHS` of `ink.rs`.
const INK = 5u;
const INK_DROPS = 15u;
const INK_AT = 17u;
const INK_LIFE = 20.;
const INK_DEPTHS = vec3f(7., 11., 18.);

// 1 a light ground, 0 a dark one: by the song's mood.
fn ink_light() -> f32 { return smoothstep(.35, .45, frame.mood.y); }

fn ink_colour(i: u32) -> vec3f {
    var all_ = array<vec3f, 5>(
        vec3f(.015, .035, .30), vec3f(.55, .012, .035), vec3f(.004, .20, .22),
        vec3f(.19, .016, .33), vec3f(.62, .17, .008));
    return all_[min(i, 4u)];
}

fn screen_bend(at: vec3f, x: f32, border: u32) -> vec3f {
    let b = frame.own[1][border];
    let left = of_world(weights(b - HALFSPAN), INK);
    let right = of_world(weights(b + HALFSPAN), INK);
    var p = at;
    p.z -= .02 * f32(border);
    // `x` is where the panel's middle falls with the way; it belongs to the border instead.
    p.x += b - x;
    let two = frame.own[PLATFORMS];
    if abs(left - right) < .5 || min(abs(p.x - two.x), abs(p.x - two.y)) < 30. { p.y -= 300.; }
    return p;
}

fn ink_bend(at: vec3f, c: Corner, x: f32, w: f32) -> vec3f {
    // `hub.x` is where the panel stands from the border.
    return screen_bend(at - vec3f(x - c.hub.x, 0., 0.), 0., u32(c.home.z) - 3u);
}

// A painting on the paper: ranges of mountains in thinner and thinner ink, mist between.
fn scroll(p: Point, plain: Stuff) -> Stuff {
    var s = plain;
    let paper = p.paint.x > .5;
    s.colour = plain.colour;
    s.rough = .9;
    if !paper {
        s.glow = vec3f(0.);
        return s;
    }
    // Metres on the panel; each shows another stretch of the country.
    let u = vec2f(p.raw.x + p.home.w * 60., p.raw.y);
    let grain = noise(vec3f(u * 9., 1.)) * .5 + noise(vec3f(u * 40., 2.)) * .5;
    var c = vec3f(.66, .58, .44) * (.9 + .16 * grain);
    for (var i = 0u; i < 4u; i++) {
        let k = f32(i);
        let x = u.x * (.34 + .13 * k) + k * 17.;
        let fold = noise(vec3f(x, k * 3., 0.)) * 2. - 1.;
        let peaks = 1. - sqrt(fold * fold + .03);
        let ridge = 1.15 - .95 * k + (1.5 - .2 * k) * (peaks * peaks - .45) + 1.3 * (noise(vec3f(x * .45, k, 2.)) - .5)
            + .7 * (noise(vec3f(x * 2.3, k, 4.)) - .5) + .28 * (noise(vec3f(x * 7., k, 6.)) - .5)
            + .07 * (noise(vec3f(x * 29., k, 8.)) - .5)
            + .12 * (noise(vec3f(x * 11., k, 8.)) - .5);
        let below = ridge - u.y;
        if below > 0. {
            // Heavy along the ridge, fading into mist downwards, torn by the dry brush.
            let brush = noise(vec3f(u * vec2f(2.5, 11.) + vec2f(below * 3., 0.), k));
            let body = exp(-below * (1.5 - .2 * k)) * (.4 + .85 * brush);
            let ink = saturate(body * (.5 + .17 * k) + smoothstep(.13, 0., below) * (.2 + .15 * k));
            c = mix(c, vec3f(.022, .028, .05) + .045 * (3. - k), ink);
        }
    }
    // A red sun on some.
    if p.home.w > .72 {
        let d = length(u - vec2f(p.home.w * 60. + 1.5 - 3. * fract(p.home.w * 13.), 1.85));
        c = mix(c, vec3f(.55, .035, .012), smoothstep(.52, .49, d + .05 * grain) * .9);
    }
    s.colour = c * .55;
    // Lit from behind, as paper screens are.
    s.glow = c * (.20 + .09 * ink_light()) * (1. + .2 * frame.sound.w);
    return s;
}

fn ink_sheet(p: Point, face: vec3f) -> vec4f { return vec4f(0.); }

// ---- the ink --------------------------------------------------------------------------------

fn twirl(q: vec2f, about: vec2f, much: f32) -> vec2f {
    let v = q - about;
    let a = much * exp(-dot(v, v) * 4.5);
    return about + vec2f(cos(a) * v.x - sin(a) * v.y, sin(a) * v.x + cos(a) * v.y);
}

fn wobble(at: vec3f) -> vec2f { return vec2f(noise(at), noise(at + vec3f(17.3, 5.1, 9.7))) - .5; }

// Thin lines where the noise crosses its middle.
fn vein(at: vec3f, sharp: f32) -> f32 {
    let line = saturate(1. - abs(noise(at) - .5) * sharp);
    return line * line;
}

// How much ink of one drop lies at `q` (measured in its width from its middle), and how much
// of that along its folds. A cap like a mushroom's that curls in at both sides, veins in it,
// threads trailing behind.
fn plume(q0: vec2f, seed: f32, age: f32, fine: f32) -> vec2f {
    let grow = smoothstep(0., 6., age);
    let s = seed * 37.;
    var q = q0;
    let big = wobble(vec3f(q * 1.3 + s, age * .09));
    q += big * (.25 + .55 * grow);
    // The two curls under the cap.
    let turn = 3.2 * grow;
    q = twirl(q, vec2f(-.55, -.1), turn);
    q = twirl(q, vec2f(.55, -.1), -turn);
    let small_ = wobble(vec3f(q * 3.4 - s, age * .15));
    q += small_ * .34 * grow;

    let d = length(q * vec2f(.85, 1.25) - vec2f(0., .12));
    let under = smoothstep(-.5, .15, q.y + .3 * d);
    let body = smoothstep(1.0, .3, d) * under;
    let off = (d - .86) / .075;
    let rim = exp(-off * off) * smoothstep(-.55, .05, q.y);
    let folds = vein(vec3f(q * 3.8 + small_ * 2., s + age * .05), 4.) * fine;
    let lace = vein(vec3f(q * 9. + big * 4., s * 2. - age * .03), 3.4) * fine;
    // Behind it: strands that hang where it came from.
    let sway_ = q.x + .22 * sin(q.y * 3.1 + s);
    let hang = smoothstep(-2.3, -.9, q.y) * smoothstep(.15, -.45, q.y);
    var strands = 0.;
    if hang > 0. {
        let along = vec3f(sway_ * 8. + big.x * 3., q.y * 1.2 + age * .2, s);
        strands = vein(along, 4.5) * exp(-sway_ * sway_ * 5.5) * hang;
    }
    let soft = body * (.22 + .5 * smoothstep(.9, .1, d)) * (.55 + .9 * noise(vec3f(q * 2.2, s)));
    let folded = body * (folds * .9 + lace * .5) + rim * (.45 + .4 * folds) + strands * .9;
    return vec2f(soft + folded * .8, folded);
}

// Where the look meets the plane `deep` metres before the eye.
fn at_depth(way: vec3f, deep: f32) -> vec2f {
    return (frame.at + way * ((-deep - frame.at.z) / way.z)).xy;
}

struct Inks { taken: vec3f, given: vec3f }

fn drops(way: vec3f) -> Inks {
    var sum = Inks(vec3f(0.), vec3f(0.));
    if way.z > -.05 { return sum; }
    let low = frame.sound.x;
    for (var i = 0u; i < INK_DROPS; i++) {
        let d = frame.own[INK_AT + i];
        let age = d.z;
        if age <= 0. || age >= INK_LIFE { continue; }
        let code = u32(d.w);
        let seed = fract(d.w) / .9;
        let layer = min(code % 4u, 2u);
        let deep = INK_DEPTHS[layer];
        let grown = 1. - exp(-age / 3.2);
        // The bass drives them apart and swells them.
        let r = deep * (.095 + .12 * seed) * (.3 + .8 * grown + .025 * age) * (.82 + .3 * frame.beat.w + .1 * low + .06 * frame.hits.x);
        var centre = d.xy;
        centre *= 1. + .07 * low;
        // Most sink, some rise.
        let down = select(1., -1., seed > .62);
        centre.y -= down * age * .012 * deep;
        var q = (at_depth(way, deep) - centre) / r;
        if abs(q.x) > 1.9 || q.y * down < -1.7 || q.y * down > 2.6 { continue; }
        q.y *= -down;
        // Tilted a little, each by its own.
        let lean = (fract(seed * 7.7) - .5) * 1.1;
        q = vec2f(cos(lean) * q.x - sin(lean) * q.y, sin(lean) * q.x + cos(lean) * q.y);
        let fine = 1. - .35 * f32(layer);
        let p = plume(q, seed + f32(layer) * .11, age, fine);
        // It comes softly, thins as it spreads, and is gone.
        let there = smoothstep(0., .8, age) * smoothstep(INK_LIFE, INK_LIFE - 8., age) / (1. + .055 * age);
        let edge = smoothstep(1.9, 1.45, abs(q.x));
        let much = p * there * edge * (1.25 - .3 * f32(layer));
        let colour = ink_colour((code / 4u) % 5u);
        sum.taken += -log(max(colour, vec3f(.01))) * (much.x * .95 + much.y * .5);
        sum.given += (colour * 1.5 + .025) * (much.x * .34 + much.y * .75) + vec3f(.25, .3, .4) * much.y * much.y * .1;
    }
    return sum;
}

// Gold threads that pass now and then, thin as hair.
fn gold(way: vec3f) -> f32 {
    if way.z > -.05 { return 0.; }
    let p = at_depth(way, 8.5) + vec2f(frame.own[0].y * .1, 0.);
    var sum = 0.;
    for (var i = 0u; i < 3u; i++) {
        let k = f32(i);
        // Pieces of 9 m along the way, each with its own thread or none.
        let cell = floor(p.x / 9. + k * .37);
        let chance = hash3(vec3f(cell, k, 2.));
        if chance < .5 { continue; }
        let t = swing(.23 + .05 * k);
        let y = (hash3(vec3f(cell, k, 5.)) - .5) * 4.2 + .7 * sin(p.x * .8 + t + k * 2. + chance * 9.) + .28 * sin(p.x * 2.1 - t * 1.3 + k);
        let slope = .56 * cos(p.x * .8 + t + k * 2. + chance * 9.) + .59 * cos(p.x * 2.1 - t * 1.3 + k);
        let off = abs(p.y - y) / sqrt(1. + slope * slope);
        let along = fract(p.x / 9. + k * .37);
        let ends = smoothstep(0., .3, along) * smoothstep(1., .55, along);
        let wide = .014 * ends + .003;
        let glint = .55 + .45 * sin(p.x * 6. - swing(1.7) + k * 3.);
        sum += (smoothstep(wide, wide * .3, off) + .12 * exp(-off * off * 400.)) * ends * (.5 + .8 * glint * glint);
    }
    return sum;
}

fn ground_of(way: vec3f) -> vec3f {
    let up = way.y;
    // Far off: the faintest clouds in the water, and light that slants in.
    let drift = frame.own[0].y * .004;
    let cloudy = fbm(vec3f(way.x * 1.8 + drift, up * 2.4, swing(.03) * .6));
    let slant = way.x + up * .45;
    let shaft = noise(vec3f(slant * 7. + drift * 3., swing(.09) * 1.4, 0.)) * noise(vec3f(slant * 17., swing(.13) * 1.4, 3.)) * smoothstep(-.2, .45, up);
    let light = mix(vec3f(.36, .40, .43), vec3f(.66, .57, .41), smoothstep(-.55, .4, up));
    // Old washes: what ink of long ago left behind, barely there.
    let wash = fbm(vec3f(way.x * 2.6 + drift * 2. + cloudy, up * 4. + cloudy * 1.5, swing(.02)));
    var bright = light * (.82 + .36 * cloudy) + vec3f(.3, .24, .14) * shaft;
    bright = mix(bright, bright * vec3f(.62, .68, .8), smoothstep(.52, .78, wash) * .55);
    // Darker towards the sides, as the bowl of water would be.
    bright *= 1. - .3 * smoothstep(.45, 1.25, length(way.xy * vec2f(.8, 1.3)));
    let night = mix(vec3f(.0035, .0045, .011), vec3f(.008, .018, .04), smoothstep(-.4, .5, up));
    let dark = night * (.6 + .9 * cloudy) + vec3f(.012, .028, .05) * shaft;
    return mix(dark, bright, ink_light());
}

fn ink_sky(way: vec3f) -> vec3f {
    let ground = ground_of(way) * (.95 + .1 * smoothstep(.1, .9, frame.sound.w));
    let ink = drops(way);
    let on_light = ground * exp(-ink.taken * 1.15);
    let on_dark = ground + (1. - exp(-ink.given * 1.4)) * .75;
    var c = mix(on_dark, on_light, ink_light());
    let thread = gold(way);
    if thread > 0. {
        let shine = vec3f(1.25, .78, .2) * (.8 + 1.6 * frame.sound.z + 1.2 * frame.hits.z);
        // On a light ground gold must cover, or it pales.
        let on = mix(c + shine * thread, mix(c, shine * vec3f(.6, .45, .25), saturate(thread)), ink_light());
        c = on;
    }
    return c;
}

fn ink_glance(way: vec3f) -> vec3f { return ground_of(way) * .7; }

// ---- motes ------------------------------------------------------------------------------------

fn ink_spark(g: Grain) -> vec3f {
    return vec3f(.55, .34, .08) * (.1 + 1.5 * g.high * g.hot + 1.5 * g.struck) * step(g.r.x, .35);
}

fn ink_drift(spark_: Spark, g: Grain) -> Spark {
    var s = spark_;
    s.at.z = -5. - g.r.z * 9.;
    s.at.y = (g.r.y - .5) * 8. + sin(swing(.3) + g.n) * .4;
    s.size = (.007 + .012 * g.r.x * g.r.x) * (1. + g.high * g.hot) * step(.5, of_world(weights(s.at.x), INK)) * (1. - g.hall);
    return s;
}
