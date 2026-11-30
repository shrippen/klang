#version 440
// Bruecke: a stepping stone seen from above: a worn disc with its shadow on the water. While
// it sounds (`glow` 1) rings spread from it, in step with the music (`level`). Colours come
// opaque; the water around is transparent.

layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;

layout(std140, binding = 0) uniform buf {
    mat4 qt_Matrix;
    float qt_Opacity;
    float time;
    float glow;
    float level;
    float seed;
    vec4 stone;
    vec4 lit;
    vec4 ring;
};

// The stone's radius as a share of the item; rings use the room outside it.
const float BODY = 0.3;
const int RINGS = 3;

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
    float d = length(p);
    float angle = atan(p.y, p.x);

    // An uneven edge, so no two stones are alike.
    float edge = BODY * (1.0 + 0.1 * (noise(vec2(angle * 1.5 + seed * 9.0, seed)) - 0.5));
    float body = smoothstep(edge + 0.012, edge - 0.012, d);

    // Shadow on the water, to the lower right.
    float shade = smoothstep(edge * 1.5, edge * 0.6, length(p - vec2(0.05, 0.07))) * 0.35;

    // Top lit from the upper left; speckles in the rock.
    float lighting = clamp(0.5 - dot(p, vec2(-0.7, -0.7)) / (edge * 2.0), 0.0, 1.0);
    float speck = noise(p * 14.0 + seed * 5.0);
    vec3 top = mix(stone.rgb * 0.82, lit.rgb, lighting * 0.6 + speck * 0.12);
    top = mix(top, ring.rgb, glow * 0.3);

    // Rings while it sounds.
    float rings = 0.0;
    for (int k = 0; k < RINGS; k++) {
        float t = fract(time * 0.45 + float(k) / float(RINGS));
        float r = edge + t * (1.0 - edge) * (0.8 + 0.2 * level);
        rings += smoothstep(0.03, 0.0, abs(d - r)) * (1.0 - t) * (1.0 - t);
    }
    float ringAlpha = rings * glow * (0.55 + level * 0.4);

    float alpha = clamp(body + shade * (1.0 - body) + ringAlpha * (1.0 - body), 0.0, 1.0);
    vec3 under = mix(vec3(0.0), ring.rgb, ringAlpha / max(shade + ringAlpha, 0.001));
    vec3 rgb = mix(under, top, body);
    fragColor = vec4(rgb * alpha, alpha) * qt_Opacity;
}
