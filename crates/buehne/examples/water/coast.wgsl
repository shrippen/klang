// A coast as the sun goes down: swells run up the sand and break in foam.
fn bend(at: vec3f, c: Corner) -> vec3f { return at; }

fn sky(way: vec3f) -> vec3f {
    let s = max(dot(way, frame.sun), 0.);
    var colour = gradient(way);
    // Long streaks of cloud, lit from below.
    let high = max(way.y, .02);
    let at = vec3f(way.x / high * .35, way.z / high * .9, 0.);
    let cloud = smoothstep(.52, .8, fbm(at + vec3f(clock() * .01, 0., 0.))) * smoothstep(0., .08, way.y) * smoothstep(.5, .12, way.y);
    colour = mix(colour, vec3f(1.1, .36, .22) * (.35 + pow(s, 4.)) + frame.own[0].rgb * .5, cloud * .85);
    colour += vec3f(1., .45, .12) * (pow(s, 40.) * .9 + pow(s, 6.) * .25);
    colour += vec3f(1., .72, .4) * smoothstep(.99955, .9998, s) * 14.;
    return colour;
}
fn spark(i: u32) -> Spark { return Spark(vec3f(0.), 0., vec3f(0.)); }

fn liquid(w: u32) -> Liquid {
    var l = Liquid();
    let bass = frame.own[2].z;
    l.waves[0] = roll(vec2f(-1., .25), 9., .095 + .035 * frame.own[2].y);
    l.waves[1] = roll(vec2f(-1., -.35), 4.7, .045 + .012 * bass);
    l.waves[2] = roll(vec2f(-.7, .8), 2.3, .018);
    l.waves[3] = roll(vec2f(-.2, -1.), 1.4, .009 + .006 * frame.own[2].w);
    l.ripple = vec2f(.14 + .05 * frame.own[2].w, clock() * .25);
    l.absorb = vec3f(.55, .16, .12);
    l.murk = vec3f(.012, .055, .065);
    l.web = vec2f(.8, clock() * .5);
    return l;
}

fn water_shows(w: u32, at: vec3f) -> f32 { return 1.; }
fn foam(w: u32, at: vec3f, deep: f32) -> f32 {
    if deep > .8 { return 0.; }
    let t = clock();
    // The surf breathes up and down the sand.
    let wash = .5 + .5 * sin(t * .9 + at.z * .35);
    let edge = smoothstep(.07 + .1 * wash, 0., deep);
    let line = smoothstep(.12, 0., abs(deep - .22 - .16 * wash)) * (.55 + .5 * frame.own[2].z);
    let torn = lace(at.xz + vec2f(t * .25 * wash, 0.), t);
    return saturate(edge * (.3 + .7 * torn) + line * torn * 1.1);
}
