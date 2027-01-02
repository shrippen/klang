// The air of a scene with `Scene::air`: what every surface asks of it (`pass/airlight.rs`,
// filled by `airlight.wgsl`). Without one all is clear.

// A layer of mist (`Mist` in `air.rs`).
struct Mist { low: f32, high: f32, density: f32, ragged: f32, colour: vec3f, billow: f32, reach: f32 }

struct Aether {
    // Into the picture the volume spans.
    see: mat4x4f,
    back: mat4x4f,
    at: vec3f,
    // Metres to its far end; 0: no air.
    far: f32,
    // Middle of each square of gates, x and z, and the metres between two of them.
    gates: array<vec4f, 3>,
    // `grounded`: which mists lie over the ground, a bit each. `bare`: 1, no land, so no
    // gates and no ground.
    count: u32,
    grounded: u32,
    bare: u32,
    indoors: vec4f,
    // Where the noise is read for the dust and for each mist, as `pass/airlight.rs` says.
    dust: array<vec4f, 2>,
    shifts: array<array<vec4f, 4>, MISTS>,
    mists: array<Mist, MISTS>,
}
// For every ray and distance: the light the air lends, and in w what it leaves.
@group(1) @binding(2) var air_: texture_3d<f32>;
// Over every place: x the height above which the sun comes over the land, y how soft that edge
// is, z what the clouds leave of the sun, w the height of the ground.
@group(1) @binding(3) var gates_: texture_2d_array<f32>;
@group(1) @binding(4) var<uniform> aether: Aether;

// Metres to the end of the volume's first slice; each ends the same factor farther.
const AIR_NEAR = 3.;
const GATES = 3u;

// What the gate at `xz` says, of the finest square that has it.
fn gate(xz: vec2f) -> vec4f {
    // Free sun over no ground.
    if aether.bare != 0u { return vec4f(-1e4, 1., 1., -1e4); }
    let side = f32(textureDimensions(gates_).x);
    for (var l = 0u; l < GATES; l++) {
        let g = aether.gates[l];
        let p = (xz - g.xy) / g.z;
        // The last cells are for sliding over into the next square.
        let out = max(abs(p.x), abs(p.y)) - side * .5 + 12.;
        if out >= 10. && l + 1u < GATES { continue; }
        let here = textureSampleLevel(gates_, smooth_, p / side + .5, l, 0.);
        if out <= 0. || l + 1u >= GATES { return here; }
        let q = (xz - aether.gates[l + 1u].xy) / aether.gates[l + 1u].z;
        return mix(here, textureSampleLevel(gates_, smooth_, q / side + .5, l + 1u, 0.), out / 10.);
    }
    return vec4f(-1e4, 1., 1., -1e4);
}

// How much of the sun comes past land and clouds to a place `high`, by its gate.
fn sunpast(g: vec4f, high: f32) -> f32 {
    return smoothstep(-g.y, g.y, high - g.x) * g.z;
}

// Light lent (rgb) and left (w) on the way to `at`.
fn airlight(at: vec3f) -> vec4f {
    if aether.far <= 0. { return vec4f(0., 0., 0., 1.); }
    let q = aether.see * vec4f(at, 1.);
    var uv = q.xy / max(q.w, 1e-3) * vec2f(.5, -.5) + .5;
    // `smooth_` goes round in v: past half a cell from the edge the other one mixes in.
    let half_cell = .5 / f32(textureDimensions(air_).y);
    uv.y = clamp(uv.y, half_cell, 1. - half_cell);
    let d = distance(at, aether.at);
    let slices = f32(textureDimensions(air_).z);
    let k = log(max(d, AIR_NEAR) / AIR_NEAR) / log(aether.far / AIR_NEAR) * (slices - 1.);
    let here = textureSampleLevel(air_, smooth_, vec3f(uv, (k + .5) / slices), 0.);
    return mix(vec4f(0., 0., 0., 1.), here, min(d / AIR_NEAR, 1.));
}

// `colour` through the air's volume up to `at`. A mirrored picture has none: the volume spans
// what the eyes see.
fn filled_in(colour: vec3f, at: vec3f) -> vec3f {
    if frame.mood.w > .5 { return colour; }
    let air = airlight(at);
    return colour * air.w + air.rgb;
}

// `colour` of what is at `at`, seen through all the air: the far haze, then the volume.
fn hazed(colour: vec3f, at: vec3f) -> vec3f {
    return filled_in(far_haze(colour, at), at);
}

// The same for what lets the scene through: `colour` is its own light, `cover` of what lies
// behind it hides; 0 for light that is only added.
fn in_air(colour: vec3f, at: vec3f, cover: f32) -> vec3f {
    return hazed(colour, at) - hazed(vec3f(0.), at) * (1. - cover);
}
