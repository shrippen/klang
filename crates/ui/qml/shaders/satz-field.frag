#version 440
// Ein Satz: the yellow field the sentence is written on. Its tint follows the sentence (`mood`
// = energy and valence of the point it names: duller and darker when sad, hotter when
// wild), warm light breathes with the music (`level`, `low`), dust rises slowly, and the
// music's low end swells like ink at the foot of the page. Colours come opaque.

layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;

layout(std140, binding = 0) uniform buf {
    mat4 qt_Matrix;
    float qt_Opacity;
    float time;
    float aspect;
    float level;
    float low;
    float energy;
    float valence;
    vec4 field;
    vec4 bright;
    vec4 dusk;
    vec4 heat;
    vec4 ink;
};

const int DUST_LAYERS = 2;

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

// Soft dots in a grid, each at its own place in its cell, drifting up and twinkling.
float dust(vec2 uv, float scale, float speed) {
    vec2 g = vec2(uv.x * aspect, uv.y) * scale + vec2(0.0, time * speed);
    vec2 cell = floor(g);
    vec2 f = fract(g);
    float seed = hash(cell);
    vec2 at = vec2(0.2 + 0.6 * hash(cell + 3.1), 0.2 + 0.6 * hash(cell + 7.7));
    float r = 0.04 + 0.05 * hash(cell + 1.3);
    float twinkle = 0.5 + 0.5 * sin(time * (0.4 + seed) + seed * 40.0);
    return smoothstep(r, 0.0, length(f - at)) * twinkle * step(0.55, seed);
}

void main() {
    vec2 uv = qt_TexCoord0;
    vec2 p = vec2(uv.x * aspect, uv.y);

    // The sentence's mood: dull to bright along valence, hotter with energy.
    vec3 rgb = mix(dusk.rgb, mix(field.rgb, bright.rgb, valence), 0.35 + 0.65 * valence);
    rgb = mix(rgb, heat.rgb, energy * 0.38);

    // Big slow patches of light, like a sheet in a window.
    float sheet = noise(p * 0.8 + vec2(time * 0.02, 0.0)) * 0.6 + noise(p * 2.0 - time * 0.015) * 0.4;
    rgb *= 0.9 + 0.2 * sheet;

    // Warm glow behind the sentence, breathing with the music.
    float glow = exp(-length((uv - vec2(0.5, 0.28)) * vec2(aspect * 0.6, 1.0)) * 2.4);
    rgb = mix(rgb, bright.rgb, glow * (0.12 + level * 0.5));

    // Dust.
    float motes = 0.0;
    for (int i = 0; i < DUST_LAYERS; i++) {
        motes += dust(uv, 7.0 + 6.0 * float(i), 0.05 + 0.04 * float(i));
    }
    rgb = mix(rgb, bright.rgb, clamp(motes, 0.0, 1.0) * 0.7);

    // Ink swelling at the foot, with the low end.
    float hill = 0.02 + low * 0.2 + 0.012 * sin(p.x * 5.0 + time * 0.7) + 0.008 * sin(p.x * 11.0 - time * 1.1);
    float foot = smoothstep(1.0 - hill - 0.05, 1.0 - hill + 0.002, uv.y);
    rgb = mix(rgb, ink.rgb, foot * 0.16);

    // Fine grain, so the field is paper and not a gradient.
    rgb *= 0.985 + 0.03 * hash(uv * vec2(1700.0, 1100.0));

    fragColor = vec4(rgb, 1.0) * qt_Opacity;
}
