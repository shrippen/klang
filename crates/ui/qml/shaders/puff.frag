#version 440
// A soft cloud: a round puff with a frayed, slowly boiling edge. `glow` (0..1) lights
// its core, e.g. while its song is heard; `seed` makes each puff its own shape; `density`
// (0..1) how much of the sky behind it shows. Colours come opaque.

layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;

layout(std140, binding = 0) uniform buf {
    mat4 qt_Matrix;
    float qt_Opacity;
    float time;
    float glow;
    float seed;
    float density;
    vec4 colour;
    vec4 core;
};

float hash(vec2 p) {
    return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453);
}

float noise(vec2 p) {
    vec2 i = floor(p);
    vec2 f = fract(p);
    vec2 u = f * f * (3.0 - 2.0 * f);
    return mix(mix(hash(i), hash(i + vec2(1.0, 0.0)), u.x),
               mix(hash(i + vec2(0.0, 1.0)), hash(i + vec2(1.0, 1.0)), u.x), u.y);
}

void main() {
    vec2 p = qt_TexCoord0 * 2.0 - 1.0;
    float r = length(p);
    float angle = atan(p.y, p.x);

    // The edge boils: noise around the rim, moving with time.
    float rim = 0.8 + 0.15 * noise(vec2(angle * 2.5 + seed * 13.0, time * 0.4 + seed));
    float body = smoothstep(rim, rim * 0.3, r);
    float heart = smoothstep(0.6, 0.0, r) * glow;

    vec3 rgb = mix(colour.rgb, core.rgb, heart);
    float alpha = clamp(body * density + heart * 0.6, 0.0, 1.0);
    fragColor = vec4(rgb * alpha, alpha) * qt_Opacity;
}
