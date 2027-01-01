// Surfaces of what is aboard the train, shared by the ride and the alps.

// Fine unevenness: turns the normal by the slope of the noise at `p`.
fn uneven(n: vec3f, p: vec3f, much: f32) -> vec3f {
    let i = floor(p);
    return tilted(n, cell_slope(i, i + vec3f(1, 0, 0), p - i), much);
}
fn tilted(n: vec3f, g: vec3f, much: f32) -> vec3f {
    return normalize(n - (g - n * dot(g, n)) * much * .05);
}

// Rough timber: beams in the mine.
fn wood(p: Point, plain: Stuff) -> Stuff {
    var s = plain;
    let q = p.raw + p.stuff.w * 7.;
    let lines = noise(vec3f(q.x * 1.6, q.y * 34., q.z * 34.));
    let rings = noise(vec3f(q.x * .5, q.y * 7. + noise(q * 2.) * 1.5, q.z * 7.));
    s.colour *= .55 + .55 * lines + .5 * smoothstep(.35, .75, rings);
    s.rough = saturate(s.rough + .22 * (lines - .5));
    return s;
}

// The normal of what is seen from its front only. At the edge of a fold or a round it is
// guessed a little beyond it: there it stops, instead of catching light from behind.
fn shown(p: Point) -> vec3f {
    let v = normalize(frame.at - p.at);
    let n = normalize(p.normal);
    return normalize(n - v * min(dot(n, v), 0.));
}

// Smooth noise on a plane, another for each `layer`: half the work of `noise`.
fn grain(p: vec2f, layer: f32) -> f32 {
    let i = vec3f(floor(p), layer * 17.);
    let share = fract(p);
    let f = share * share * (3. - 2. * share);
    return mix(mix(hash3(i), hash3(i + vec3f(1, 0, 0)), f.x), mix(hash3(i + vec3f(0, 1, 0)), hash3(i + vec3f(1, 1, 0)), f.x), f.y);
}

// Planed wood. `uv` (see `Kit::wood`): which way the grain runs, along x, y or z, and a seed.
// `spot`: where `p` lies among the things aboard (`CUP`).
fn planed(p: Point, plain: Stuff, spot: vec3f) -> Stuff {
    var s = plain;
    let way = u32(p.uv.x + .5);
    var q = select(select(p.raw, p.raw.zxy, way == 2u), p.raw.yzx, way == 1u);
    q += p.uv.y * vec3f(17., 9., 5.);
    // Along the grain and across it: a board's faces turn about the first.
    let f = vec2f(q.x, q.y + q.z * .8);
    // Years as rings that wander, fibres along them, and pores as fine as the eye can follow.
    let wander = sin(f.x * 1.9 + p.uv.y * 40.) * sin(f.x * 4.3 + f.y * 5.) * .5 + .5;
    let rings = grain(vec2f(f.x * .5, f.y * 13. + wander * 1.6), 1.);
    let fibres = grain(f * vec2f(2.6, 70.), 2.);
    let seen = saturate(1.6 - pixel(p.at) * 700.);
    var pores = .5;
    if seen > 0. { pores = mix(.5, grain(f * vec2f(14., 420.), 3.), seen); }
    s.colour *= .62 + .5 * smoothstep(.3, .8, rings) + .36 * (fibres - .5) + .2 * wander;
    s.colour *= 1. - .3 * smoothstep(.62, .8, pores);
    s.rough = saturate(s.rough + .16 * (fibres - .5) + .1 * (pores - .5));
    // The cup's soft shadow on the table, away from the lamp: the same in every quality.
    if abs(spot.y - CUP.y) < .004 {
        let off = (spot.xz - CUP.xz - vec2f(-.11, 0.)) / vec2f(1.8, 1.);
        s.colour *= 1. - .6 * (1. - smoothstep(.03, .13, length(off)));
    }
    return s;
}
