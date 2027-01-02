// Noise that repeats, worked out once into a 3D map: for the clouds and the mist.
// r: billows, g: round lumps, b and a: soft noise, each on its own.

@group(2) @binding(5) var knead_: texture_storage_3d<rgba8unorm, write>;

fn mixed_up(n: u32) -> u32 {
    var x = n * 747796405u + 2891336453u;
    x = ((x >> ((x >> 28u) + 4u)) ^ x) * 277803737u;
    return (x >> 22u) ^ x;
}
// Three chances 0..1 of the cell `i`, the same every `period` cells.
fn chance(i: vec3i, period: i32, seed: u32) -> vec3f {
    let w = vec3u((i % period + period) % period);
    let h = mixed_up(mixed_up(mixed_up(w.x + seed * 1009u) + w.y) + w.z);
    return vec3f(vec3u(h, mixed_up(h), mixed_up(h + 1u)) >> vec3u(8u)) / 16777216.;
}
fn smoothed(p: vec3f, period: i32, seed: u32) -> f32 {
    let i = vec3i(floor(p));
    var f = fract(p);
    f = f * f * (3. - 2. * f);
    var sum = 0.;
    for (var k = 0u; k < 8u; k++) {
        let o = vec3u(k & 1u, (k >> 1u) & 1u, k >> 2u);
        let w = select(1. - f, f, o == vec3u(1u));
        sum += chance(i + vec3i(o), period, seed).x * w.x * w.y * w.z;
    }
    return sum;
}
fn octaves(uvw: vec3f, seed: u32) -> f32 {
    var sum = 0.;
    var share = .5333;
    var period = 4;
    for (var k = 0u; k < 4u; k++) {
        sum += share * smoothed(uvw * f32(period), period, seed + k);
        share *= .5;
        period *= 2;
    }
    // Spread out again: sums gather around the middle.
    return saturate((sum - .5) * 1.7 + .5);
}
// 1 at a cell's point, 0 a cell away: round lumps.
fn cells(uvw: vec3f, period: i32) -> f32 {
    let p = uvw * f32(period);
    let i = vec3i(floor(p));
    let f = fract(p);
    var near = 1.;
    for (var k = 0; k < 27; k++) {
        let o = vec3i(k % 3, (k / 3) % 3, k / 9) - 1;
        let d = vec3f(o) + chance(i + o, period, 77u) - f;
        near = min(near, dot(d, d));
    }
    return 1. - sqrt(near);
}

@compute @workgroup_size(4, 4, 4) fn knead(@builtin(global_invocation_id) id: vec3u) {
    let uvw = (vec3f(id) + .5) / vec3f(textureDimensions(knead_));
    let round_ = saturate(cells(uvw, 4) * .62 + cells(uvw, 8) * .26 + cells(uvw, 16) * .12);
    let soft = octaves(uvw, 1u);
    let lumps = saturate((soft - .5) * .8 + (round_ - .45) * 1.1 + .5);
    textureStore(knead_, id, vec4f(lumps, round_, octaves(uvw, 11u), octaves(uvw, 23u)));
}

