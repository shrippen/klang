// What a scene's clouds are built of, and what it says about them. Comes before `cloud.wgsl`.
// A scene with clouds (`Scene::clouds`) has, for the point `at` in box `c`:
//
//   fn cloud(c: u32, at: vec3f) -> Puff
//
// asked many times a pixel: keep it cheap, take noise from `tufts`, not from `fbm`. It sees
// `frame`; only what it is given and `frame` may shape it (the same input, the same picture).

// `dense`: share of the light taken per metre; `colour`: share of the light met that is
// scattered on (black soot 0, a white cloud 1); `glow`: light given off per metre.
struct Puff { dense: f32, colour: vec3f, glow: vec3f }

// As `pass/cloud.rs`.
struct Body {
    at: vec3f,
    // Where its grid of light begins in the atlas, in layers.
    off: u32,
    half: vec3f, pad: u32,
    grid: vec3u, pad2: u32,
}
struct Bodies { count: u32, steps: u32, pad: vec2u, body: array<Body, 8> }
@group(2) @binding(0) var<uniform> clouds: Bodies;
@group(2) @binding(1) var tuft_: texture_3d<f32>;
@group(2) @binding(2) var wrap_: sampler;

// Where `at` lies in box `c`: -1..1 on each axis, +y up.
fn inside(c: u32, at: vec3f) -> vec3f {
    let b = clouds.body[min(c, 7u)];
    return (at - b.at) / b.half;
}
// 1 inside box `c`, fading to 0 at its faces over the outer share `soft` of each half.
fn soft_box(c: u32, at: vec3f, soft: f32) -> f32 {
    let q = smoothstep(vec3f(1.), vec3f(1. - clamp(soft, .01, 1.)), abs(inside(c, at)));
    return q.x * q.y * q.z;
}
// Noise ready-made, the same every 1 along each axis. x: lumps as in a cumulus, y: round
// cells, z and w: two unlike soft noises (for bending). All 0..1, mean about .5.
fn tufts(p: vec3f) -> vec4f { return textureSampleLevel(tuft_, wrap_, p, 0.); }

// Light of a flame as hot as `t`: 0 none, .3 red, .6 orange, 1 near white.
fn heat(t: f32) -> vec3f {
    let h = saturate(t);
    return vec3f(1.5, .16, .012) * smoothstep(0., .45, h)
        + vec3f(1.2, .75, .05) * smoothstep(.3, .8, h)
        + vec3f(.9, 1.0, .9) * smoothstep(.75, 1., h);
}

// Smoke rising in box `c` from the middle of its floor, widening and tearing on the way.
// `wide`: its width at the foot as a share of the box; `time`: seconds, scale it for speed.
// Density 0..1.
fn plume(c: u32, at: vec3f, wide: f32, time: f32) -> f32 {
    let q = inside(c, at);
    let h = saturate(q.y * .5 + .5);
    let up = vec3f(0., time, 0.);
    // The higher, the farther it has been blown about.
    let bend = tufts((at - up * .45) * .23).zw - .5;
    let p = q.xz + bend * (.25 + 1.5 * h) * h;
    let r = length(p) / (wide + (.9 - wide) * h);
    if r >= 1.4 { return 0.; }
    let lumps = tufts((at - up * .7) * .55).x * .65 + tufts((at - up * 1.1) * 1.45).y * .35;
    let body = saturate(1. - r * r + (lumps - .55) * 2.6);
    return body * soft_box(c, at, .12) * (1. - .7 * h);
}

// A flame standing on the floor of box `c`: x how hot (0..1, for `heat`), y how much of it
// is there (0..1). `vigour` 0..1: how high it reaches. Tongues tear off upwards.
fn flame(c: u32, at: vec3f, time: f32, vigour: f32) -> vec2f {
    let q = inside(c, at);
    let h = q.y * .5 + .5;
    let up = vec3f(0., time, 0.);
    let bend = tufts((at - up * 1.3) * .8).zw - .5;
    let tongue = tufts((at * vec3f(1.9, .9, 1.9) - up * 2.4) * .7).x
        + tufts((at * vec3f(1.6, 1., 1.6) - up * 3.9) * 1.6).y * .5;
    let p = q.xz + bend * h * .9;
    let r = length(p) / max(.75 * (1. - h * .8), .05);
    let reach = .45 + .5 * saturate(vigour);
    let body = 1. - r * r * .8 - h / reach + (tongue - .8) * (.5 + h * 1.8);
    if body <= 0. { return vec2f(0.); }
    let foot = smoothstep(0., .1, h) * soft_box(c, at, .1);
    return vec2f(saturate(body * 1.15), smoothstep(0., .25, body) * foot);
}

// Threads of ink in water around `at`: 0..1, thin and branching, drifting by `time`.
// `p`: from where the drop fell, in metres; `grown`: metres it has spread by now.
fn threads(p: vec3f, grown: f32, time: f32) -> f32 {
    let far = length(p) / max(grown, 1e-3);
    if far >= 1.6 { return 0.; }
    // Bent twice over: folds within folds.
    let slow = vec3f(0., time * .02, time * .013);
    let a = tufts(p * .42 + slow).zwx - .5;
    let b = tufts(p * 1.05 + a * .55 - slow).zwy - .5;
    let q = p + (a * .75 + b * .3) * min(grown, 1.);
    let r = length(q) / max(grown, 1e-3);
    let n = tufts(q * .85 + b * .2).w;
    let ridge = saturate(1. - abs(n - .5) * 9.);
    let shell = saturate(1. - r * r);
    let heart = saturate(1. - r * 3.2);
    return saturate(ridge * ridge * shell * 1.6 + heart);
}
