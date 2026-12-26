// Ink on wet paper: three brushes wander, the water carries their ink off.

fn surface(p: Point) -> Stuff {
    var colour = p.tint.rgb;
    // The grain of the paper.
    colour *= .94 + .08 * fbm(p.at * 14.) + .03 * noise(p.at * 90.);
    return Stuff(vec3f(0.), 1., 0., colour * 2.1, p.normal);
}

// Where brush `n` is at `time`.
fn brush(n: f32, time: f32) -> vec3f {
    let a = time * (.55 + .13 * n) + n * 2.1;
    return vec3f(sin(a) * (1.5 - .25 * n) + sin(a * 2.3 + n) * .35, cos(a * 1.4 + n * 4.) * .75, -3.99);
}

fn grain_born(s: u32, i: u32, birth: u32, t: Tick) -> Grain {
    // Softly all the time, a splash on a hit.
    let hit = max(frame.hits.x, frame.hits.y * .6);
    if rand(i, birth, t.number) >= .0022 + pow(hit, 6.) * .03 { return Grain(); }
    let n = i % 3u;
    let r = rand3(i, birth, 1u);
    let a = r.x * 2. * PI;
    let wide = .015 + .05 * r.y + pow(hit, 4.) * .25 * r.y * r.y;
    let off = vec3f(cos(a), sin(a), 0.) * wide;
    let at = brush(f32(n), t.time) + off;
    return Grain(at, 0., off * 4. * hit, 4. + 4. * r.z, vec3f(f32(n), rand(i, birth, 2u), 0.), 0u);
}

fn grain_moved(s: u32, i: u32, g: Grain, t: Tick) -> Grain {
    var o = g;
    let water = swirl(o.at * 1.9 + vec3f(0., 0., o.free.x * .15), t.time * .15) * .34;
    let fine = swirl(o.at * 6.5, t.time * .1) * .1;
    var vel = water + fine;
    vel.z = 0.;
    o.vel = mix(o.vel, vel * (1. + .7 * frame.sound.x), 1. - exp(-3. * t.dt));
    o.at += o.vel * t.dt;
    return o;
}

fn grain_look(s: u32, i: u32, g: Grain) -> Look {
    var ink_ = array<vec3f, 3>(vec3f(.004, .012, .11), vec3f(.6, .018, .004), vec3f(.003, .003, .005));
    let n = min(u32(g.free.x), 2u);
    let left = saturate(1. - g.age / g.life);
    // It spreads and pales as the water takes it.
    let size = .008 + .012 * g.free.y * sqrt(saturate(g.age / 3.));
    return Look(size, ink_[n], (.3 + .7 * g.free.y) * sqrt(left) * .6, .08);
}
