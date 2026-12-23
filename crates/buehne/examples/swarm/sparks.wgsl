// A forge: each beat strikes the anvil and sparks fly, bounce and cool.
const ANVIL = vec3f(0., -.42, -4.);
const TOP = vec3f(.55, .1, .24);
const FOOT = vec3f(.22, .24, .16);
const GROUND = -1.;

fn surface(p: Point) -> Stuff {
    var colour = p.tint.rgb;
    var rough = p.tint.w;
    if p.stuff.z > .5 {
        // Worn stone slabs.
        let q = p.at.xz * 1.4;
        let gap = step(.04, fract(q.x + floor(q.y) * .5)) * step(.04, fract(q.y));
        colour = colour * (.5 + noise(p.at * 4.)) * (.35 + .65 * gap);
        rough = .55 + .4 * noise(p.at * 9.);
    }
    return Stuff(colour, rough, p.stuff.x, p.tint.rgb * p.stuff.y, p.normal);
}

fn grain_born(s: u32, i: u32, birth: u32, t: Tick) -> Grain {
    // A hit throws many at once, between hits a few.
    let hit = frame.hits.x * frame.hits.x * frame.hits.x * frame.hits.x;
    if rand(i, birth, t.number) >= hit * .03 + .00012 { return Grain(); }
    let r = rand3(i, birth, 1u);
    // Out flat over the face, in two fans, faster than high.
    let a = (r.x - .5) * 2.4 + select(0., PI, rand(i, birth, 2u) < .5);
    let up = r.y * r.y * 1.1 + .1;
    let speed = 1.2 + 3.8 * r.z * r.z + 1.5 * hit * r.z;
    let vel = vec3f(cos(a), up, sin(a) * .7) * speed;
    let at = ANVIL + vec3f((r.x - .5) * .2, TOP.y + .02, 0.);
    return Grain(at, 0., vel, .5 + 1.9 * rand(i, birth, 3u), vec3f(rand(i, birth, 4u), 0., 0.), 0u);
}

fn grain_moved(s: u32, i: u32, g: Grain, t: Tick) -> Grain {
    var o = g;
    o.vel = drag(o.vel + swirl(o.at * 2.5, t.time) * 1.2 * t.dt, .45, t.dt);
    o.vel.y -= 6.5 * t.dt;
    o.at += o.vel * t.dt;
    o = hit_box(o, ANVIL, TOP, .45, .25);
    o = hit_box(o, ANVIL - vec3f(0., .34, 0.), FOOT, .45, .25);
    return floored(o, GROUND + .006, .42, .3);
}

fn grain_look(s: u32, i: u32, g: Grain) -> Look {
    // White, yellow, orange, red: as it cools.
    let left = saturate(1. - g.age / g.life);
    let heat = left * (.55 + .45 * g.free.x);
    let colour = vec3f(1.5, .4, .06) * smoothstep(0., .25, heat) + vec3f(1.5, 1.1, .25) * heat * heat
        + vec3f(1., 1., 1.4) * pow(heat, 5.) * 2.;
    return Look(.0042 + .004 * g.free.x, colour * (1. + 6. * heat * heat), saturate(left * 4.), .03);
}
