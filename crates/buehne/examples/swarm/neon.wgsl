// A neon room: comets circle two hearts and draw their light behind them.
const HEARTS = array<vec3f, 2>(vec3f(-1.1, .15, -5.), vec3f(1.1, .25, -5.2));
const LONG = 48u;

fn surface(p: Point) -> Stuff {
    var glow = p.tint.rgb * p.stuff.y;
    if p.stuff.z > .5 {
        // Lines of a grid, thin and even at any distance; a ring runs out on each beat.
        let n = abs(normalize(p.normal));
        var q = p.at.xz;
        if n.x > .5 { q = p.at.yz; }
        if n.z > .5 { q = p.at.xy; }
        let wide = max(fwidth(q), vec2f(1e-4));
        let line = 1. - saturate((abs(fract(q * 1.25 + .5) - .5) / 1.25 - .006) / wide);
        let far = length(p.at.xz - vec2f(0., -5.));
        let ring = exp(-10. * abs(far - (1. - frame.beat.x) * 5.)) * frame.beat.x;
        let hue = mix(vec3f(.05, .35, 1.), vec3f(.9, .05, .65), saturate(p.at.x * .2 + .5));
        glow += hue * max(line.x, line.y) * (.12 + 1.6 * ring);
    }
    return Stuff(p.tint.rgb, p.tint.w, p.stuff.x, glow, p.normal);
}

fn grain_born(s: u32, i: u32, birth: u32, t: Tick) -> Grain {
    // All of a train are born of the head's numbers, each a step after the one before.
    let train = follower(i, LONG);
    let r = rand3(train.x, birth, 0u);
    let heart = HEARTS[train.x % 2u];
    let a = r.x * 2. * PI;
    let out = vec3f(cos(a), r.y - .5, sin(a));
    let at = heart + out * (.35 + .75 * r.z);
    let side = normalize(cross(out, vec3f(rand(train.x, birth, 7u) - .5, 1., .2)) + vec3f(1e-4));
    var age = 0.;
    if birth == 0u { age = -f32(train.y) * t.dt - rand(train.x, birth, 8u) * 3.; }
    let vel = side * (1.1 + .9 * rand(train.x, birth, 9u));
    return Grain(at, age, vel, 3.5, vec3f(f32(train.y) / f32(LONG), r.z, f32(train.x % 2u)), 0u);
}

fn grain_moved(s: u32, i: u32, g: Grain, t: Tick) -> Grain {
    var o = g;
    let heart = HEARTS[u32(o.free.z) % 2u];
    o.vel += (pull(o.at, heart, 2.4, .25) + swirl(o.at * 1.6, 0.) * 1.3) * t.dt;
    o.vel = drag(o.vel, .12, t.dt);
    o.at += o.vel * t.dt;
    return floored(o, -.97, .7, .05);
}

fn grain_look(s: u32, i: u32, g: Grain) -> Look {
    var colours = array<vec3f, 3>(vec3f(.05, .8, 1.), vec3f(1., .08, .6), vec3f(.55, .15, 1.));
    let train = follower(i, LONG);
    let kind = scrambled(train.x * 3u + g.birth) % 3u;
    // Each train hears its own band.
    let band = scrambled(train.x) % 32u;
    let loud = frame.bands[band / 4u][band % 4u];
    let tail = 1. - g.free.x;
    let fade = saturate(g.age * 3.) * saturate((g.life - g.age) * 2.);
    let colour = colours[kind] * (.6 + 4. * loud) * tail * tail + vec3f(2.) * step(g.free.x, .02);
    return Look(.006 + .012 * tail * (.5 + loud), colour, fade, .018);
}
