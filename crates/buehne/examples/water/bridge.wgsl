// A bridge over a river at night, its lanterns drawn long in the water.
fn bend(at: vec3f, c: Corner) -> vec3f { return at; }

fn sky(way: vec3f) -> vec3f {
    let moon = max(dot(way, frame.sun), 0.);
    let stars = step(.9975, hash3(floor(way * 260.))) * saturate(way.y * 5.) * .5;
    let haze = fbm(vec3f(way.x * 2.5 + clock() * .005, way.y * 9., way.z * 2.5));
    let cloud = smoothstep(.45, .85, haze) * smoothstep(.0, .2, way.y);
    return gradient(way) * (1. + cloud * .8) + vec3f(.55, .65, .9) * (smoothstep(.99965, .9998, moon) * 5. + pow(moon, 80.) * .1) + stars;
}
fn spark(i: u32) -> Spark { return Spark(vec3f(0.), 0., vec3f(0.)); }

fn liquid(w: u32) -> Liquid {
    var l = Liquid();
    l.waves[0] = roll(vec2f(1., .2), 3.4, .012 + .01 * frame.own[2].z);
    l.waves[1] = roll(vec2f(.7, -.9), 1.7, .006);
    l.ripple = vec2f(.05 + .05 * frame.own[2].y + .03 * frame.own[2].w, clock() * .35);
    l.rings = rings();
    l.absorb = vec3f(1.4, 1., .9);
    l.murk = vec3f(.0015, .004, .006);
    return l;
}

fn water_shows(w: u32, at: vec3f) -> f32 { return 1.; }
fn foam(w: u32, at: vec3f, deep: f32) -> f32 { return 0.; }
