// A meadow in summer: grass that runs with the gusts, flowers, woods far off.

fn sky(way: vec3f) -> vec3f {
    let up = max(way.y, 0.);
    let s = max(dot(way, frame.sun), 0.);
    var colour = mix(vec3f(.62, .74, .9), vec3f(.09, .24, .65), pow(up, .5));
    colour += vec3f(1., .75, .45) * pow(s, 10.) * .3;
    let cloud = drifting(way, .5);
    colour = mix(colour, vec3f(.95, .95, .98) * (1. + .2 * pow(s, 3.)), cloud * .92);
    return colour + vec3f(1., .9, .7) * smoothstep(.9995, .9998, s) * 20.;
}
fn glance(way: vec3f) -> vec3f { return mix(vec3f(.55, .66, .82), vec3f(.15, .3, .7), max(way.y, 0.)); }
fn spark(i: u32) -> Spark { return Spark(vec3f(0.), 0., vec3f(0.)); }

fn ground(s: Soil) -> Stuff {
    let p = s.at;
    let fine = fbm(p * 2.);
    let broad = fbm(p * .035);
    var colour = mix(vec3f(.07, .11, .02), vec3f(.2, .22, .05), smoothstep(.35, .68, broad + (fine - .5) * .3));
    // Little light comes down between the blades; far off the ground stands for them.
    colour *= (.75 + .5 * fine) * mix(.4, 1., smoothstep(25., 65., s.far));
    // Gusts seen from afar: the grass shows its pale side.
    let g = wind();
    let run = noise(vec3f((p.xz - g.way * g.travel) * .09, 0.));
    colour *= 1. + .35 * smoothstep(.45, .75, run) * g.gust * smoothstep(25., 60., s.far);
    // Fallen blades and soil between the tufts.
    colour *= 1. + (noise(p * 17.) - .5) * 1.4 * (1. - smoothstep(6., 20., s.far));
    let wood = s.cover * smoothstep(350., 500., s.far);
    colour = mix(colour, vec3f(.03, .08, .02) * (.6 + .8 * noise(p * .3)), wood);
    return Stuff(colour, .95, 0., vec3f(0.), s.normal);
}

fn wind() -> Gale { return gale(vec2f(1., .5), 1.); }

fn plant_seen(k: u32, at: vec3f, seed: f32, light: vec3f) -> vec3f { return light; }
fn plant_glow(k: u32, at: vec3f, tip: f32, seed: f32) -> vec3f {
    if k == 0u || k > 3u { return vec3f(0.); }
    // Blossoms light up where the beat runs through them.
    let ring = fract(length(at.xz) * .06 - frame.own[1].w * .5);
    let hit = smoothstep(.0, .15, ring) * smoothstep(.45, .15, ring);
    let own = select(select(vec3f(.9, .55, .02), vec3f(.8, .03, .01), k == 2u), vec3f(.8, .8, .75), k == 1u);
    return own * hit * tip * .5 * frame.own[1].y;
}
