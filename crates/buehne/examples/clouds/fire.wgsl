// A camp fire at night: flames that reach higher with the bass, smoke above, sparks.
const HEARTH = vec3f(0., -1., -4.2);

fn sky(way: vec3f) -> vec3f {
    let stars = step(.997, hash3(floor(way * 220.))) * saturate(way.y * 5.) * .35;
    return gradient(way) + stars;
}

fn cloud(c: u32, at: vec3f) -> Puff {
    let time = frame.own[2].x;
    if c == 0u {
        let f = flame(c, at, time * 1.1, frame.own[2].y);
        let glow = heat(f.x * .78) * f.y * 6.5;
        return Puff(f.y * 1.5, vec3f(0.), glow);
    }
    let smoke = plume(c, at, .15, time * .8);
    // Born from the flames: nothing right above the logs.
    let h = inside(c, at).y * .5 + .5;
    return Puff(smoke * 2.6 * smoothstep(0., .25, h), vec3f(.6, .57, .55), vec3f(0.));
}

fn grain_born(s: u32, i: u32, birth: u32, t: Tick) -> Grain {
    let hit = frame.hits.x * frame.hits.x * frame.hits.x;
    if rand(i, birth, t.number) >= .002 + hit * .04 { return Grain(); }
    let r = rand3(i, birth, 1u);
    let a = r.x * 2. * PI;
    let at = HEARTH + vec3f(cos(a) * .18 * r.y, .2 + .3 * r.z, sin(a) * .18 * r.y);
    let vel = vec3f(cos(a) * .2, .6 + 1.3 * r.z + hit, sin(a) * .2);
    return Grain(at, 0., vel, .7 + 1.6 * rand(i, birth, 3u), vec3f(0.), 0u);
}

fn grain_moved(s: u32, i: u32, g: Grain, t: Tick) -> Grain {
    var o = g;
    o.vel = drag(o.vel + swirl(o.at * 3., t.time) * 2.5 * t.dt, .6, t.dt);
    o.vel.y += .35 * t.dt;
    o.at += o.vel * t.dt;
    return o;
}

fn grain_look(s: u32, i: u32, g: Grain) -> Look {
    let left = saturate(1. - g.age / g.life);
    return Look(.005, heat(.25 + .6 * left) * 3.5, left, .03);
}
