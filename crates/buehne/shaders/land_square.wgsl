// The maps of a land over a square (`Land::new`): one of heights, one of how it lies with
// mips. What `land.wgsl` and `plant.wgsl` read them through.

@group(2) @binding(12) var height_: texture_2d<f32>;
// rg: the normal's x and z, b: hollow, a: cover.
@group(2) @binding(13) var lie_: texture_2d<f32>;

fn elevation(p: vec2i) -> f32 {
    let last = vec2i(i32(land.side) - 1);
    return textureLoad(height_, clamp(p, vec2i(0), last), 0).r;
}

// The height of the mesh of level `l` at `xz`: as `Land::height`, every 2^l samples.
fn meshed(l: u32, xz: vec2f) -> f32 {
    let step = 1i << min(l, 12u);
    let last = (land.side - 1.) / f32(step);
    let p = clamp((xz + land.half) / (land.cell * f32(step)), vec2f(0.), vec2f(last));
    let c = min(floor(p), vec2f(last - 1.));
    let f = p - c;
    let i = vec2i(c) * step;
    let a = elevation(i);
    let d = elevation(i + vec2i(step));
    if f.x >= f.y {
        let b = elevation(i + vec2i(step, 0));
        return a + (b - a) * f.x + (d - b) * f.y;
    }
    let b = elevation(i + vec2i(0, step));
    return a + (d - b) * f.x + (b - a) * f.y;
}

// The level that has `xz`, `l` or coarser: a square has all of them.
fn land_level(xz: vec2f, l: u32) -> u32 { return l; }

// What the march towards the sun from `at` reads: its detail, the metres between two of
// its samples, and the height at `xz`.
fn land_detail(at: vec2f) -> f32 { return 0.; }
fn land_sample(lod: f32) -> f32 { return land.cell; }
fn land_shaded(xz: vec2f, lod: f32) -> f32 {
    return elevation(vec2i((xz + land.half) / land.cell + .5));
}

// How the land lies at `xz`, for a fragment.
fn land_lying(xz: vec2f) -> vec4f {
    let edge = .5 / land.side;
    let uv = ((xz + land.half) / land.cell + .5) / land.side;
    return textureSample(lie_, smooth_, clamp(uv, vec2f(edge), vec2f(1. - edge)));
}
