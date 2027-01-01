// The maps of a roaming land (`Land::roaming`, `pass/land/card.rs`): a layer for each
// level, that wraps around as the eye moves. Sample `i` of level `l` lies at `i * land_unit(l)`
// metres and in texel `i mod 512`.

@group(2) @binding(12) var height_: texture_2d_array<f32>;
// rg: the normal's x and z, b: hollow, a: cover.
@group(2) @binding(13) var lie_: texture_2d_array<f32>;
// For each level the metres from (x, y) to (z, w) that its layer holds, whole.
@group(2) @binding(15) var<uniform> land_held: array<vec4f, 12>;
@group(2) @binding(16) var land_wrap: sampler;

// Samples to a side of a layer, as `wander.rs`.
const LAND_WIDE = 512;

fn land_unit(l: u32) -> f32 { return land.cell * exp2(f32(l)); }

fn land_stored(l: u32, i: vec2i) -> f32 {
    let world = i + (land.off >> vec2u(l));
    return textureLoad(height_, world & vec2i(LAND_WIDE - 1), l, 0).r;
}

// The height of the mesh of level `l` at `xz`: as `Land::height`, on its own samples.
fn meshed(l: u32, xz: vec2f) -> f32 {
    let p = xz / land_unit(l);
    let c = floor(p);
    let f = p - c;
    let i = vec2i(c);
    let a = land_stored(l, i);
    let d = land_stored(l, i + vec2i(1));
    if f.x >= f.y {
        let b = land_stored(l, i + vec2i(1, 0));
        return a + (b - a) * f.x + (d - b) * f.y;
    }
    let b = land_stored(l, i + vec2i(0, 1));
    return a + (d - b) * f.x + (b - a) * f.y;
}

fn land_within(l: u32, xz: vec2f) -> bool {
    let r = land_held[l];
    return all(xz >= r.xy) && all(xz <= r.zw);
}

// The level that has `xz`, `l` or coarser.
fn land_level(xz: vec2f, l: u32) -> u32 {
    var k = l;
    for (var i = 0u; i < 12u; i++) {
        if f32(k) >= land.levels || land_within(k, xz) { break; }
        k += 1u;
    }
    return k;
}

// The level the ground is drawn at over `at`, and how far towards the next: where the
// march towards the sun starts. It changes evenly with the distance.
fn land_detail(at: vec2f) -> f32 {
    let d = distance(at, land.head.xz);
    var l = u32(land.base);
    for (var i = 0u; i < 12u; i++) {
        if d < land.r0 * exp2(f32(l)) || f32(l) >= land.levels { break; }
        l += 1u;
    }
    return f32(l) + morphed(l, d);
}

fn land_sample(lod: f32) -> f32 { return land.cell * exp2(lod); }

fn land_shaded(xz: vec2f, lod: f32) -> f32 {
    // Beyond the coarsest layer lies what wrapped around: no ground there.
    if !land_within(u32(land.levels), xz) { return -1e9; }
    let l = u32(lod);
    let fine = meshed(land_level(xz, l), xz);
    let share = fract(lod);
    if share <= 0. { return fine; }
    return mix(fine, meshed(land_level(xz, l + 1u), xz), share);
}

fn land_lie_at(l: u32, xz: vec2f) -> vec4f {
    let k = land_level(xz, l);
    let off = vec2f((land.off >> vec2u(k)) & vec2i(LAND_WIDE - 1));
    let uv = (xz / land_unit(k) + .5 + off) / f32(LAND_WIDE);
    return textureSampleLevel(lie_, land_wrap, uv, k, 0.);
}

// How the land lies at `xz`, for a fragment: no finer than its pixel, nor than the ground
// drawn there.
fn land_lying(xz: vec2f) -> vec4f {
    let pixel_ = fwidth(xz);
    let wide = max(pixel_.x, pixel_.y);
    let lod = clamp(max(land_detail(xz), log2(wide / land.cell)), 0., land.levels);
    let l = u32(lod);
    let fine = land_lie_at(l, xz);
    let share = fract(lod);
    if share <= 0. { return fine; }
    return mix(fine, land_lie_at(l + 1u, xz), share);
}
