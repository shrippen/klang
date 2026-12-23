// A lit carriage at night, a street gliding past its window. Everything is a box.

struct Lamp {
    at: vec4f,      // w: how far it reaches
    colour: vec4f,
}

struct Frame {
    view: mat4x4f,
    moon: mat4x4f,  // the world as the moon's shadow map sees it
    eye: vec4f,
    moon_way: vec4f,
    ride: vec4f,    // x: metres ridden, y: the street's length before it repeats, z: level
    lamps: array<Lamp, 8>,
}

struct Block {
    @location(0) at: vec4f,     // w: 1 passes by outside, 0 rides along
    @location(1) size: vec4f,   // w: 1 has lit windows
    @location(2) colour: vec4f, // w: how much it glows with the level
}

@group(0) @binding(0) var<uniform> frame: Frame;
@group(1) @binding(0) var shade: texture_depth_2d;
@group(1) @binding(1) var shade_test: sampler_comparison;

struct Point {
    @builtin(position) at: vec4f,
    @location(0) world: vec3f,
    @location(1) @interpolate(flat) normal: vec3f,
    @location(2) @interpolate(flat) colour: vec4f,
    @location(3) @interpolate(flat) seed: vec2f,
}

// The corner `i` (0..36) of a cube from -0.5 to 0.5; xyz, and the side's axis with its sign.
fn cube(i: u32) -> array<vec3f, 2> {
    let side = i / 6u;
    // Two triangles: corners 0 1 2 and 0 2 3 of a square.
    let k = i % 6u;
    let q = vec2f(select(-1.0, 1.0, k == 1u || k == 2u || k == 4u), select(-1.0, 1.0, k == 2u || k == 4u || k == 5u));
    let s = select(-1.0, 1.0, side % 2u == 0u);
    switch side / 2u {
        case 0u: { return array(vec3f(s, q.x * s, q.y) * 0.5, vec3f(s, 0.0, 0.0)); }
        case 1u: { return array(vec3f(q.y, s, q.x * s) * 0.5, vec3f(0.0, s, 0.0)); }
        default: { return array(vec3f(q.x * s, q.y, s) * 0.5, vec3f(0.0, 0.0, s)); }
    }
}

fn place(b: Block) -> vec3f {
    let long = frame.ride.y;
    let x = b.at.x - frame.ride.x + long * 0.5;
    let passing = x - floor(x / long) * long - long * 0.5;
    return vec3f(mix(b.at.x, passing, b.at.w), b.at.yz);
}

@vertex
fn corner(@builtin(vertex_index) i: u32, b: Block) -> Point {
    let c = cube(i);
    let world = place(b) + c[0] * b.size.xyz;
    return Point(frame.view * vec4f(world, 1.0), world, c[1], b.colour, vec2f(b.at.x, b.size.w));
}

@vertex
fn shadow_corner(@builtin(vertex_index) i: u32, b: Block) -> @builtin(position) vec4f {
    return frame.moon * vec4f(place(b) + cube(i)[0] * b.size.xyz, 1.0);
}

// 0 in the moon's shadow, 1 in its light; nine taps soften the edge.
fn moonlit(world: vec3f, normal: vec3f) -> f32 {
    let p = frame.moon * vec4f(world + normal * 0.03, 1.0);
    let uv = p.xy * vec2f(0.5, -0.5) + 0.5;
    var sum = 0.0;
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            let tap = uv + vec2f(f32(x), f32(y)) / vec2f(textureDimensions(shade));
            sum += textureSampleCompareLevel(shade, shade_test, tap, p.z - 0.001);
        }
    }
    let inside = all(abs(p.xy) < vec2f(1.0));
    return select(1.0, sum / 9.0, inside);
}

fn hash(p: vec2f) -> f32 {
    return fract(sin(dot(p, vec2f(127.1, 311.7))) * 43758.5453);
}

const FOG = vec3f(0.012, 0.018, 0.045);

@fragment
fn colour(p: Point) -> @location(0) vec4f {
    let to_eye = normalize(frame.eye.xyz - p.world);
    let facing = max(dot(p.normal, frame.moon_way.xyz), 0.0);
    var light = vec3f(0.02, 0.025, 0.05) + vec3f(0.35, 0.45, 0.8) * facing * moonlit(p.world, p.normal);
    var shine = vec3f(0.0);

    for (var i = 0; i < 8; i++) {
        let lamp = frame.lamps[i];
        let way = lamp.at.xyz - p.world;
        let far = length(way);
        let fade = pow(clamp(1.0 - far / lamp.at.w, 0.0, 1.0), 2.0) / (0.3 + far * far * 0.15);
        let dir = way / far;
        let got = lamp.colour.rgb * fade;
        light += got * max(dot(p.normal, dir), 0.0);
        shine += got * pow(max(dot(p.normal, normalize(dir + to_eye)), 0.0), 48.0) * 0.4;
    }

    var c = p.colour.rgb * light + shine + p.colour.rgb * p.colour.a;

    // Lit windows in a house's front, some of them on, moving with the level.
    if (p.seed.y > 0.5 && abs(p.normal.y) < 0.5) {
        let along = select(p.world.z, p.world.x + frame.ride.x, abs(p.normal.z) > 0.5);
        let cell = vec2f(along, p.world.y) / vec2f(1.4, 1.8);
        let f = fract(cell);
        let pane = step(0.25, f.x) * step(f.x, 0.75) * step(0.3, f.y) * step(f.y, 0.8);
        let on = step(0.6, hash(floor(cell) + p.seed.x));
        c += vec3f(1.0, 0.62, 0.25) * pane * on * (0.5 + 0.9 * frame.ride.z);
    }

    let mist = 1.0 - exp(-max(p.world.z, 0.0) * 0.016);
    return vec4f(mix(c, FOG, mist), 1.0);
}

// The last pass: from light to the screen's colours.
@group(0) @binding(0) var lit: texture_2d<f32>;

@vertex
fn screen_corner(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
    return vec4f(f32(i32(i & 1u) * 4 - 1), f32(i32(i >> 1u) * 4 - 1), 0.0, 1.0);
}

@fragment
fn develop(@builtin(position) at: vec4f) -> @location(0) vec4f {
    let c = textureLoad(lit, vec2i(at.xy), 0).rgb * 1.6;
    let mapped = clamp((c * (2.51 * c + 0.03)) / (c * (2.43 * c + 0.59) + 0.14), vec3f(0.0), vec3f(1.0));
    let srgb = select(1.055 * pow(mapped, vec3f(1.0 / 2.4)) - 0.055, mapped * 12.92, mapped < vec3f(0.0031308));
    return vec4f(srgb, 1.0);
}
