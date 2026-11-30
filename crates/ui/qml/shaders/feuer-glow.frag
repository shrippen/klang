#version 440
// The light of a fire on wall and floor, at full resolution so it stays smooth: a wide glow
// that breathes with the music, a darker floor, a vignette. A little noise (about one 8-bit
// step) dithers the dark gradient so it shows no rings. `base` is the floor line from the top.
// Colours come opaque.

layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;

layout(std140, binding = 0) uniform buf {
    mat4 qt_Matrix;
    float qt_Opacity;
    float time;
    float aspect;
    float base;
    float heat;
    float ember;
    float level;
    float low;
    float beat;
    vec4 night;
    vec4 red;
    vec4 orange;
};

const float DITHER = 1.5 / 255.0;

float hash(vec2 p) {
    return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453);
}

void main() {
    vec2 uv = qt_TexCoord0;
    vec2 p = vec2((uv.x - 0.5) * aspect, base - uv.y);

    float breathe = 0.85 + 0.35 * level + 0.25 * low + 0.2 * beat;
    float flicker = 0.92 + 0.05 * sin(time * 7.0) + 0.03 * sin(time * 13.1 + 1.0);
    float shimmer = 0.9 + 0.1 * sin(p.x * 9.0 + p.y * 14.0 - time * 2.0);

    float reach = 0.35 + 0.75 * heat * breathe + 0.2 * ember;
    vec2 gp = vec2(p.x * 0.8, p.y * 1.1 - 0.06);
    float glow = exp(-dot(gp, gp) / (reach * reach * 0.25)) * (0.15 + 0.85 * (heat + 0.3 * ember));
    glow *= flicker * shimmer;
    vec3 col = night.rgb + red.rgb * glow * 0.55 + orange.rgb * glow * glow * 0.45;

    if (p.y < 0.0) {
        col *= 1.0 - 0.35 * clamp(-p.y * 4.0, 0.0, 1.0);
    }

    vec2 v = uv - 0.5;
    col *= 1.0 - 0.55 * dot(v, v);

    col += (hash(gl_FragCoord.xy + fract(time)) - 0.5) * 2.0 * DITHER;
    fragColor = vec4(col, 1.0) * qt_Opacity;
}
