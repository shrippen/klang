// A pass in the morning: meadow, mist in the valley, rock and snow above.

fn sky(way: vec3f) -> vec3f {
    let up = max(way.y, 0.);
    let s = max(dot(way, frame.sun), 0.);
    var colour = mix(vec3f(.66, .66, .74), vec3f(.1, .24, .58), pow(up, .55));
    colour += vec3f(1., .55, .28) * (pow(s, 6.) * .45 + pow(s, 80.) * .8);
    let cloud = drifting(way, .52);
    colour = mix(colour, vec3f(1.05, .82, .74) + vec3f(.5, .25, .05) * pow(s, 4.), cloud * .8);
    return colour + vec3f(1., .8, .55) * smoothstep(.9996, .9999, s) * 20.;
}
fn glance(way: vec3f) -> vec3f { return mix(vec3f(.6, .63, .72), vec3f(.14, .28, .6), max(way.y, 0.)); }
fn spark(i: u32) -> Spark { return Spark(vec3f(0.), 0., vec3f(0.)); }

fn ground(s: Soil) -> Stuff {
    let p = s.at;
    let fine = fbm(p * .55);
    let broad = fbm(p * .012);
    let turf = mix(vec3f(.09, .15, .028), vec3f(.22, .24, .06), smoothstep(.35, .7, broad + fine * .4 - .2));
    // Little light comes down between the blades.
    var colour = turf * (.75 + .5 * fine) * mix(.5, 1., smoothstep(20., 60., s.far));
    // Strata run through the rock.
    let strata = noise(vec3f(p.y * .09 + fbm(p * .02) * 3., p.x * .004, p.z * .004));
    let rock = mix(vec3f(.09, .08, .075), vec3f(.27, .23, .2), strata) * (.7 + .6 * fine);
    let bare = smoothstep(.22, .38, s.slope + (fine - .5) * .2 + smoothstep(110., 260., p.y) * .4);
    colour = mix(colour, rock, bare);
    let snow = smoothstep(190., 300., p.y + (fbm(p * .03) - .5) * 190. + s.hollow * 40.)
        * smoothstep(.62, .35, s.slope + (fine - .5) * .25);
    colour = mix(colour, vec3f(.82, .85, .92), snow);
    // Woods too far off to be drawn tree by tree.
    let wood = s.cover * smoothstep(600., 900., s.far);
    colour = mix(colour, vec3f(.018, .05, .035) * (.6 + .8 * noise(p * .13)), wood);
    var n = s.normal;
    let near = 1. - smoothstep(150., 700., s.far);
    let rough_ = vec3f(fbm(p * .09 + 7.) - .5, 0., fbm(p * .09 + 19.) - .5);
    n = normalize(n + rough_ * (bare * 1.6 * near + .25));
    return Stuff(colour, mix(.95, .55, snow), 0., vec3f(0.), n);
}

fn wind() -> Gale { return gale(vec2f(1., .35), .75); }

fn plant_seen(k: u32, at: vec3f, seed: f32, light: vec3f) -> vec3f { return light; }
fn plant_glow(k: u32, at: vec3f, tip: f32, seed: f32) -> vec3f {
    if k != 1u { return vec3f(0.); }
    // Dew on the blossoms catches the beat.
    return vec3f(.3, .28, .35) * frame.own[1].x * step(.9, fract(seed * 13.7 + frame.own[1].w * .25)) * tip;
}
