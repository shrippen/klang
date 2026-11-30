#version 440
// Bruecke: the water the map lies on. Left to right it goes from deep and dark to shallow and
// bright (valence), bottom to top from glassy to choppy (energy). Light lines wander over the
// floor, the music (`level`, `high`) stirs it, and the walker leaves a wake (`wake` 0..1 at
// `wx`,`wy`). Colours come opaque.

layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;

layout(std140, binding = 0) uniform buf {
    mat4 qt_Matrix;
    float qt_Opacity;
    float time;
    float aspect;
    float level;
    float high;
    float wx;
    float wy;
    float wake;
    vec4 deep;
    vec4 shallow;
    vec4 foam;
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

    // Choppier toward the top (loud), calmer at the bottom (quiet); the music stirs it.
    float chop = 0.35 + (1.0 - uv.y) * 0.9 + level * 0.8;
    vec2 flowing = p * 3.5 + vec2(time * 0.12, time * 0.07) * chop;

    // Light on the floor: bright lines where two moving noises cross.
    float a = noise(flowing + noise(flowing * 1.7 + time * 0.1) * chop);
    float b = noise(flowing * 1.3 - vec2(time * 0.09, -time * 0.05));
    float lines = pow(1.0 - abs(a - b) * 2.2, 7.0);
    lines = clamp(lines, 0.0, 1.0);

    vec3 rgb = mix(deep.rgb, shallow.rgb, smoothstep(0.0, 1.0, uv.x * 0.85 + 0.12 + (a - 0.5) * 0.15));
    rgb = mix(rgb, foam.rgb, lines * (0.16 + 0.1 * uv.x + 0.1 * level));

    // The walker's wake: rings spreading from where the walker is.
    float d = length((uv - vec2(wx, wy)) * vec2(aspect, 1.0));
    float ring = sin(d * 70.0 - time * 5.0) * exp(-d * 7.0);
    rgb += foam.rgb * ring * 0.1 * wake;

    // Glints from the highs.
    float glint = step(0.985, noise(p * 40.0 + time * 0.6));
    rgb = mix(rgb, foam.rgb, glint * (0.15 + high * 0.6));

    fragColor = vec4(rgb, 1.0) * qt_Opacity;
}
