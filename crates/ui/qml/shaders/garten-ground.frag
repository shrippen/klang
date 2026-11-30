#version 440
// The garden's air: slanted shafts of light that drift, and motes of pollen rising through
// them. Everything is kept close to `base` so text on top stays readable.

layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;

layout(std140, binding = 0) uniform buf {
    mat4 qt_Matrix;
    float qt_Opacity;
    float time;
    float aspect;
    float energy;
    vec4 base;
    vec4 leaf;
    vec4 sun;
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
    vec2 uv = qt_TexCoord0;
    vec2 p = vec2(uv.x * aspect, uv.y);

    // Shafts: bands along a slant, broken up by slow noise.
    float slant = p.x + p.y * 0.55;
    float shafts = noise(vec2(slant * 3.2 + time * 0.05, time * 0.03));
    shafts = smoothstep(0.45, 0.95, shafts) * (1.0 - uv.y * 0.8);

    // Soil below, air above: a slow vertical gradient.
    float soil = smoothstep(0.35, 1.0, uv.y);
    vec3 rgb = mix(base.rgb, leaf.rgb, 0.1 + 0.08 * soil);
    rgb = mix(rgb, sun.rgb, shafts * (0.09 + 0.05 * energy));

    // Motes: small bright points drifting up, each on its own track.
    float motes = 0.0;
    for (int layer = 0; layer < 2; layer++) {
        float cells = 14.0 + 9.0 * float(layer);
        vec2 q = vec2(p.x * cells * 0.6, uv.y * cells + time * (0.18 + 0.1 * float(layer)));
        vec2 id = floor(q);
        vec2 f = fract(q) - 0.5;
        float h = hash(id + float(layer) * 17.0);
        vec2 at = vec2(sin(time * 0.6 + h * 40.0) * 0.28, (h - 0.5) * 0.5);
        float lit = step(0.72, h) * (0.5 + 0.5 * sin(time * 1.7 + h * 60.0));
        motes += lit * smoothstep(0.07, 0.0, length(f - at));
    }
    rgb = mix(rgb, sun.rgb, clamp(motes, 0.0, 1.0) * 0.3);

    fragColor = vec4(rgb, 1.0) * qt_Opacity;
}
