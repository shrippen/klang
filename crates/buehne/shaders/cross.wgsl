// A change of scenes: what was seen and what the new scene shows, mixed in linear light
// before development. Comes after `after.wgsl`: the eye's textures are the new scene's.

// The old picture, composed; black while there is none.
@group(2) @binding(4) var left_: texture_2d<f32>;

// x: the old picture's share, y: the new one's; the rest goes to `through`.
struct Shares { share: vec4f, through: vec4f }
@group(2) @binding(5) var<uniform> shares: Shares;

fn mixed(uv: vec2f) -> vec3f {
    let old = textureSampleLevel(left_, smooth_, uv, 0.).rgb;
    let rest = max(1. - shares.share.x - shares.share.y, 0.);
    return old * shares.share.x + composed(uv) * shares.share.y + shares.through.rgb * rest;
}

// What is seen now, kept as the old picture of what follows.
@fragment fn keep(s: Seen) -> @location(0) vec4f { return vec4f(mixed(s.uv), 1.); }

@fragment fn cross_(s: Seen) -> @location(0) vec4f { return developed(mixed(s.uv), s); }
