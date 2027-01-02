// A garden at night: lanterns over a path and a pond.

fn sky(way: vec3f) -> vec3f {
    let up = max(way.y, 0.);
    var colour = mix(vec3f(.03, .045, .1), vec3f(.004, .008, .028), pow(up, .6));
    let cell = floor(way * 210.);
    let star = step(.9965, hash3(cell)) * smoothstep(.02, .2, up);
    colour += vec3f(.7, .8, 1.) * star * (.25 + 1.2 * hash3(cell + 7.) * (.6 + .4 * frame.own[0].w));
    let s = max(dot(way, normalize(vec3f(.35, .42, -.84))), 0.);
    return colour + vec3f(.8, .85, 1.) * (smoothstep(.9993, .9996, s) * 2.5 + pow(s, 60.) * .06);
}
fn glance(way: vec3f) -> vec3f { return mix(vec3f(.025, .035, .08), vec3f(.006, .012, .035), max(way.y, 0.)); }

// Fireflies.
fn spark(i: u32) -> Spark {
    let n = f32(i);
    if n >= 70. { return Spark(vec3f(0.), 0., vec3f(0.)); }
    let t = frame.own[0].x * .4 + hash1(n + .5) * 30.;
    let home = vec3f((hash1(n) - .5) * 11., .2 + 1.3 * hash1(n + .3), 0. - 13. * hash1(n + .7));
    let drift = vec3f(sin(t + n), sin(t * 1.3 + n * 2.) * .4, cos(t * .8 + n)) * .4;
    let blink = .5 + .5 * sin(frame.own[1].w * 3.14159 + n * 2.4);
    return Spark(home + drift, .016, vec3f(1.6, 1.7, .4) * blink * blink * (.4 + frame.own[0].w));
}

fn ground(s: Soil) -> Stuff {
    let p = s.at;
    let fine = fbm(p * 4.);
    var colour = vec3f(.035, .08, .022) * (.6 + .8 * fine);
    var rough_ = .95;
    var n = s.normal;
    // Flat stones for a path.
    let beside = abs(p.x + .9 - 1.3 * sin(p.z * .28));
    if beside < .75 {
        let at = p.xz * 2.1 + vec2f(noise(p * 1.7), noise(p * 1.7 + 4.));
        let cell = floor(at);
        let f = abs(fract(at) - .5);
        let stone = smoothstep(.47, .4, max(f.x, f.y)) * smoothstep(.75, .55, beside);
        let tone = .1 + .1 * hash3(vec3f(cell, 1.));
        colour = mix(colour * .6, vec3f(tone, tone * .95, tone * .88) * (.8 + .4 * fine), stone);
        rough_ = mix(.95, .5, stone);
    }
    if p.y < -.2 {
        colour = vec3f(.03, .028, .02) * (.7 + .6 * fine);
        rough_ = .6;
    }
    return Stuff(colour, rough_, 0., vec3f(0.), n);
}

fn wind() -> Gale { return gale(vec2f(1., .2), .35); }

fn plant_seen(k: u32, at: vec3f, seed: f32, light: vec3f) -> vec3f { return light; }
fn plant_glow(k: u32, at: vec3f, tip: f32, seed: f32) -> vec3f {
    if k != 1u { return vec3f(0.); }
    // Night blossoms breathe with the music.
    let hue = select(vec3f(.25, .1, .5), vec3f(.08, .28, .45), fract(seed * 5.) > .5);
    return hue * smoothstep(.75, .95, tip) * (.25 + .5 * frame.own[1].z + .25 * frame.own[1].x);
}
