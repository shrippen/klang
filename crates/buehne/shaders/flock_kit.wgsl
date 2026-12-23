// What a swarm's code is built of. Pure functions: no frame, no bindings (`pass/flock.rs`
// tests the flow on its own).

// One particle. Unborn while `age >= life`; waiting and unseen while `age < 0`.
struct Grain { at: vec3f, age: f32, vel: vec3f, life: f32, free: vec3f, birth: u32 }
// One step of fixed length: its length, its own time and number. Use these, not `frame.time`.
struct Tick { dt: f32, time: f32, number: u32 }
// How it is drawn: radius in metres, linear colour, how much it covers (0..1), and over how
// many seconds of its way it is streaked.
struct Look { size: f32, colour: vec3f, cover: f32, streak: f32 }

// ---- chance: of the particle's number, its birth and `k` only ----------------------------

fn scrambled(n: u32) -> u32 {
    var x = n * 747796405u + 2891336453u;
    x = ((x >> ((x >> 28u) + 4u)) ^ x) * 277803737u;
    return (x >> 22u) ^ x;
}
// 0..1.
fn rand(i: u32, birth: u32, k: u32) -> f32 {
    return f32(scrambled(scrambled(scrambled(i) ^ birth) ^ k) >> 8u) / 16777216.;
}
fn rand3(i: u32, birth: u32, k: u32) -> vec3f {
    return vec3f(rand(i, birth, k), rand(i, birth, k + 101u), rand(i, birth, k + 211u));
}
// Followers of one head: particle `i` of a train of `long` is (head, place). Born from the
// head's numbers and `place` steps later, it flies where the head flew: a trail of light.
fn follower(i: u32, long: u32) -> vec2u {
    let n = max(long, 1u);
    return vec2u(i / n, i % n);
}

// ---- flow and forces ---------------------------------------------------------------------

// A plane wave that pushes across its own way: it neither gathers nor spreads anything.
fn wave(p: vec3f, way: vec3f, aside: vec3f, shift: f32) -> vec3f {
    return normalize(cross(way, aside)) * (cos(dot(way, p) + shift) / sqrt(length(way)));
}
// A whirling flow without sources, about 1 strong and 1..5 across; `time` stirs it. Scale
// `p` for finer or wider whirls.
fn swirl(p: vec3f, time: f32) -> vec3f {
    let sum = wave(p, vec3f(.9, .4, -.3), vec3f(0., 1., 0.), time * .31)
        + wave(p, vec3f(-.5, 1.1, .6), vec3f(1., 0., 0.), 1.7 - time * .23)
        + wave(p, vec3f(.3, -.7, 1.3), vec3f(1., 0., 0.), 4.1 + time * .19)
        + wave(p, vec3f(1.7, .9, 1.1), vec3f(0., 0., 1.), 2.3 + time * .43)
        + wave(p, vec3f(-1.3, -1.9, .8), vec3f(0., 0., 1.), 5.2 - time * .37)
        + wave(p, vec3f(2.1, -1.2, -2.0), vec3f(0., 1., 0.), .6 + time * .29);
    return sum * .55;
}
// The pull towards `to`, weaker far off; `soft` (square metres) keeps it gentle up close.
fn pull(at: vec3f, to: vec3f, strength: f32, soft: f32) -> vec3f {
    let d = to - at;
    let far = dot(d, d) + max(soft, 1e-4);
    return d * (strength / (far * sqrt(far)));
}
fn drag(vel: vec3f, k: f32, dt: f32) -> vec3f { return vel * exp(-k * dt); }

// ---- bodies ------------------------------------------------------------------------------
// `bounce`: the share of the speed into the surface that comes back. `grip`: the share of
// the speed along it that is lost at each touch; 1: it stays where it hits.

// Slower than this (m/s), nothing bounces: it lies.
const REST = .35;

fn struck(g: Grain, n: vec3f, deep: f32, bounce: f32, grip: f32) -> Grain {
    var o = g;
    o.at += n * deep;
    let into = dot(o.vel, n);
    if into >= 0. { return o; }
    let along = o.vel - n * into;
    var back = -into * bounce;
    if back < REST { back = 0.; }
    o.vel = along * (1. - saturate(grip)) + n * back;
    if back == 0. && dot(o.vel, o.vel) < REST * REST { o.vel = vec3f(0.); }
    return o;
}
// The plane through the points p with dot(p, n) = off; `n` of length 1.
fn hit_plane(g: Grain, n: vec3f, off: f32, bounce: f32, grip: f32) -> Grain {
    let deep = off - dot(g.at, n);
    if deep <= 0. { return g; }
    return struck(g, n, deep, bounce, grip);
}
fn floored(g: Grain, height: f32, bounce: f32, grip: f32) -> Grain {
    return hit_plane(g, vec3f(0., 1., 0.), height, bounce, grip);
}
fn hit_ball(g: Grain, centre: vec3f, r: f32, bounce: f32, grip: f32) -> Grain {
    let d = g.at - centre;
    let far = length(d);
    if far >= r { return g; }
    var n = vec3f(0., 1., 0.);
    if far > 1e-5 { n = d / far; }
    return struck(g, n, r - far, bounce, grip);
}
// A box along the axes; out by the nearest side.
fn hit_box(g: Grain, centre: vec3f, half: vec3f, bounce: f32, grip: f32) -> Grain {
    let d = g.at - centre;
    let inside = half - abs(d);
    if any(inside <= vec3f(0.)) { return g; }
    let way = select(vec3f(-1.), vec3f(1.), d >= vec3f(0.));
    if inside.y <= min(inside.x, inside.z) {
        return struck(g, vec3f(0., way.y, 0.), inside.y, bounce, grip);
    }
    if inside.x <= inside.z { return struck(g, vec3f(way.x, 0., 0.), inside.x, bounce, grip); }
    return struck(g, vec3f(0., 0., way.z), inside.z, bounce, grip);
}
// Lies still: nothing more need move it.
fn resting(g: Grain) -> bool { return dot(g.vel, g.vel) == 0.; }
