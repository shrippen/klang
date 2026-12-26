// What goes round: patterns along the track and things that move with the time.

// As in `ride/mod.rs`: where place and time start anew. What depends on them must be the
// same there: cells of a pattern, rounds and swings go in a whole number of times.
const WAY = 2100.0;
const TURN = 3360.0;
// The step along the track after which a pattern of one cell a metre is the same again.
const RING = vec3f(WAY, 0., 0.);

// Noise that is the same again a step `ring` further on (whole cells, along x at least).
//   ringed(q * .25, RING * .25)      q: metres, x along the track
fn ringed(p: vec3f, ring: vec3f) -> f32 {
    let r = round(ring);
    let i = floor(p) - r * floor(p.x / r.x);
    let j = i + vec3f(1, 0, 0);
    return cell_noise(i, j - r * step(r.x, j.x), fract(p));
}
// How it climbs there (`cell_slope`).
fn ringed_slope(p: vec3f, ring: vec3f) -> vec3f {
    let r = round(ring);
    let i = floor(p) - r * floor(p.x / r.x);
    let j = i + vec3f(1, 0, 0);
    return cell_slope(i, j - r * step(r.x, j.x), fract(p));
}
// The same of `fbm`: `ring` in tens of cells, for its octaves are in tenths.
fn ringed_fbm(p: vec3f, ring: vec3f) -> f32 {
    return .5 * ringed(p, ring) + .27 * ringed(p * 2.1, ring * 2.1) + .14 * ringed(p * 4.3, ring * 4.3) + .07 * ringed(p * 8.7, ring * 8.7);
}
// The number of a thing of which there are `count`, then the first again.
fn again(n: f32, count: f32) -> f32 { return n - floor(n / count) * count; }
// How far (0..1) into its round a thing is that goes about `pace` rounds a second.
fn rounds(pace: f32) -> f32 { return fract(frame.own[0].w * round(pace * TURN) / TURN); }
// The angle of what turns or swings by about `pace` a second.
fn swing(pace: f32) -> f32 { return 2. * PI * rounds(pace / (2. * PI)); }
