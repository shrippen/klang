// Under the roof of a rain forest: wet leaves, shafts of light, drifting spores.

fn sky(way: vec3f) -> vec3f {
    let up = max(way.y, 0.);
    var colour = mix(vec3f(.09, .17, .13), vec3f(.55, .75, .7), pow(up, 1.4));
    // Far foliage against the light.
    let leaves = fbm(way * 9. + vec3f(0., 0., 3.)) + .4 * fbm(way * 31.);
    colour = mix(colour, vec3f(.02, .065, .035), smoothstep(.62, .78, leaves + .3 * (1. - up) - .12));
    return colour;
}
fn glance(way: vec3f) -> vec3f { return mix(vec3f(.05, .1, .07), vec3f(.3, .45, .4), max(way.y, 0.)); }

fn spark(i: u32) -> Spark {
    let n = f32(i);
    let t = frame.own[0].x * .25 + hash1(n + .5) * 30.;
    let home = vec3f((hash1(n) - .5) * 12., .2 + 3.6 * hash1(n + .3), 2. - 16. * hash1(n + .7));
    let drift = vec3f(sin(t + n), sin(t * .7 + n * 2.) * .5, cos(t * .9 + n)) * .35;
    let flash = .35 + .65 * frame.own[1].x * step(.75, hash1(n + .9));
    return Spark(home + drift, .012, vec3f(.7, 1.1, .35) * flash * (.3 + frame.own[0].w));
}

fn ground(s: Soil) -> Stuff {
    let p = s.at;
    let fine = fbm(p * 3.);
    let litter = smoothstep(.45, .62, fbm(p * 1.1 + 5.));
    var colour = mix(vec3f(.025, .018, .01), vec3f(.11, .065, .025), litter) * (.6 + .8 * fine);
    let moss = smoothstep(.5, .66, fbm(p * .8));
    colour = mix(colour, vec3f(.035, .1, .015) * (.7 + .6 * noise(p * 14.)), moss);
    let wet = saturate(.35 + s.hollow * 1.5 + (noise(p * .9) - .5)) * (1. - moss);
    let n = normalize(s.normal + (vec3f(noise(p * 6.), 0., noise(p * 6. + 9.)) - vec3f(.5, 0., .5)) * .6 * (1. - wet * .7));
    return Stuff(colour * (1. - .4 * wet), mix(.95, .25, wet), 0., vec3f(0.), n);
}

fn wind() -> Gale { return gale(vec2f(.4, 1.), .3); }

fn plant_seen(k: u32, at: vec3f, seed: f32, light: vec3f) -> vec3f { return light; }
fn plant_glow(k: u32, at: vec3f, tip: f32, seed: f32) -> vec3f {
    if k != 1u || fract(seed * 7.) > .3 { return vec3f(0.); }
    // The tips of some ferns answer the music.
    let wave = .5 + .5 * sin(frame.own[1].w * 3.14159 - at.z * 1.3);
    return vec3f(.02, .16, .09) * smoothstep(.45, .9, tip) * wave * (.3 + frame.own[1].z);
}
