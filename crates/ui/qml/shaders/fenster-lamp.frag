#version 440
// A street lamp's light over the person: a halo at the top, a cone down to the road,
// dust and moths drifting in it. Added to what is behind (alpha 0).

layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;

layout(std140, binding = 0) uniform buf {
    mat4 qt_Matrix;
    float qt_Opacity;
    float time;
    float aspect;
    float level;
    vec4 glow;
};

float hash(vec2 p) {
    return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453);
}

void main() {
    vec2 uv = qt_TexCoord0;
    vec2 p = vec2((uv.x - 0.5) * aspect, uv.y);

    float halo = exp(-length(p - vec2(0.0, 0.04)) * 14.0);
    float spread = 0.04 + uv.y * 0.55;
    float cone = smoothstep(spread, spread * 0.2, abs(p.x)) * (1.0 - uv.y * 0.55) * 0.35;
    float pool = exp(-pow(p.x * 2.5, 2.0)) * smoothstep(0.85, 1.0, uv.y) * 0.5;

    // Motes: small dots wandering in the cone.
    float motes = 0.0;
    for (int i = 0; i < 8; i++) {
        float fi = float(i);
        vec2 m = vec2(sin(time * (0.4 + hash(vec2(fi, 1.0))) + fi * 2.0) * 0.5 * spread,
                      0.12 + 0.7 * fract(hash(vec2(fi, 2.0)) + time * 0.02 * (1.0 + fi * 0.2)));
        motes += smoothstep(0.012, 0.0, length(p - m));
    }

    vec3 c = glow.rgb * (halo * 0.9 + cone + pool + motes * 0.7) * (0.9 + 0.3 * level);
    fragColor = vec4(c, 0.0) * qt_Opacity;
}
