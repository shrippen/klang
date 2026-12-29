// A garden of crystals about a still pool: drops fall on the beat and draw their rings.
const DROP = 1.;

fn bend(at: vec3f, c: Corner) -> vec3f {
    if c.stuff.z != DROP { return at; }
    // Each drop hangs over where its ring will begin, and falls there: home.x its ring.
    let ring = frame.own[8u + min(u32(c.home.x), 3u)];
    return at + vec3f(ring.x, ring.z, ring.y);
}

fn sky(way: vec3f) -> vec3f {
    let stars = step(.998, hash3(floor(way * 240.))) * saturate(way.y * 4.) * .4;
    let veil = fbm(way * vec3f(2.2, 5., 2.2) + vec3f(0., 0., clock() * .006));
    let band = smoothstep(.35, .0, abs(way.y - .22 - (veil - .5) * .5));
    let aurora = mix(vec3f(.04, .5, .36), vec3f(.3, .08, .55), saturate(way.x + .5)) * band * veil * (.35 + .5 * frame.own[2].y);
    return gradient(way) + aurora + stars;
}
fn spark(i: u32) -> Spark {
    let n = f32(i) * 7.3;
    let t = clock() * .05 + hash1(n + 4.);
    let at = vec3f((hash1(n) - .5) * 9. + sin(t * 3. + n) * .3, .2 + 1.8 * fract(hash1(n + 1.) + t), -2.5 - hash1(n + 2.) * 6.);
    let glow = .5 + .5 * sin(clock() * 1.5 + n);
    return Spark(at, .012, mix(vec3f(.2, 1., .8), vec3f(.8, .4, 1.), hash1(n + 3.)) * glow * (.5 + frame.own[2].w));
}

fn liquid(w: u32) -> Liquid {
    var l = Liquid();
    l.rings = rings();
    l.absorb = vec3f(.9, .45, .35);
    l.murk = vec3f(.002, .006, .012);
    return l;
}

fn water_shows(w: u32, at: vec3f) -> f32 { return 1.; }
fn foam(w: u32, at: vec3f, deep: f32) -> f32 { return 0.; }
