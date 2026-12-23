// Snow at night, under a street lamp. It lies on the ground, the bench and the ball.
const BENCH = vec3f(-1.1, -.62, -5.2);
const SEAT = vec3f(.8, .06, .3);
const BALL = vec3f(1.25, -.68, -4.6);
const GROUND = -1.;

fn surface(p: Point) -> Stuff {
    // Old snow on the ground, uneven.
    let n = fbm(p.at * 3.);
    var colour = p.tint.rgb;
    if p.stuff.z > .5 { colour = mix(vec3f(.16, .19, .27), vec3f(.34, .38, .48), n); }
    return Stuff(colour, p.tint.w, p.stuff.x, p.tint.rgb * p.stuff.y, p.normal);
}

fn grain_born(s: u32, i: u32, birth: u32, t: Tick) -> Grain {
    let r = rand3(i, birth, 0u);
    var at = vec3f(r.x * 11. - 5.5, 2.6 + r.y * .8, -2.6 - r.z * 7.6);
    // The first ones are on their way already, at all ages: they never come in waves.
    let life = 11. + rand(i, birth, 6u) * 12.;
    var age = 0.;
    if birth == 0u {
        at.y = GROUND + rand(i, birth, 3u) * 4.;
        age = rand(i, birth, 4u) * life * .85;
    }
    let size = .006 + .012 * rand(i, birth, 5u) * rand(i, birth, 7u);
    return Grain(at, age, vec3f(0., -.5, 0.), life, vec3f(size, 0., 0.), 0u);
}

fn grain_moved(s: u32, i: u32, g: Grain, t: Tick) -> Grain {
    var o = g;
    if resting(o) { return o; }
    // The wind gusts with the lows.
    let gust = swirl(o.at * .7, t.time * .6);
    let wind = vec3f(.25 + .5 * frame.sound.x, 0., 0.) + gust * (.35 + .9 * frame.sound.x);
    let fall = -.35 - o.free.x * 14.;
    o.vel = mix(o.vel, wind + vec3f(0., fall, 0.), 1. - exp(-1.8 * t.dt));
    o.at += o.vel * t.dt;
    let lift = o.free.x * .6;
    o = hit_box(o, BENCH, SEAT + lift, 0., 1.);
    o = hit_ball(o, BALL, .32 + lift, 0., 1.);
    return floored(o, GROUND + lift, 0., 1.);
}

fn grain_look(s: u32, i: u32, g: Grain) -> Look {
    // Melts at the end of its life; some glint with the highs.
    let melt = saturate((g.life - g.age) / 2.);
    let glint_ = step(.985, rand(i, g.birth, 9u)) * frame.sound.z;
    let light = shining(g.at) * .85 + glint_ * vec3f(.8, .9, 1.);
    // Lying flakes spread a little: a cover grows.
    var size = g.free.x * melt;
    if resting(g) { size *= 1.6; }
    return Look(size, light, .95, 0.);
}
