#version 440
// Puls: the skin the heart beats under. Waves leave the heart on every beat (`age` seconds
// since the last one, `period` seconds between beats; `echo` 1 colours them as heard in the
// music, 0 as tapped), a warm flush follows `kick`, the edges fall into shadow. Colours come
// opaque.

layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;

layout(std140, binding = 0) uniform buf {
    mat4 qt_Matrix;
    float qt_Opacity;
    float time;
    float aspect;
    float age;
    float period;
    float kick;
    float level;
    float echo;
    float cx;
    float cy;
    float radius;
    vec4 skin;
    vec4 blood;
    vec4 deep;
    vec4 heard;
};

const int WAVES = 4;
// Distance a wave travels per second, in heights of the field.
const float WAVE_SPEED = 0.55;
const float WAVE_FADE = 1.7;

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
    vec2 p = (qt_TexCoord0 - vec2(cx, cy)) * vec2(aspect, 1.0);
    float d = length(p);

    // Skin: slow mottling, darker toward the corners.
    float skinNoise = noise(p * 3.0 + time * 0.05) * 0.6 + noise(p * 9.0 - time * 0.03) * 0.4;
    vec3 rgb = skin.rgb * (0.96 + 0.08 * skinNoise);
    float vignette = smoothstep(0.35, 1.3, length((qt_TexCoord0 - 0.5) * vec2(aspect, 1.0)));
    rgb = mix(rgb, deep.rgb, vignette * 0.22);

    // Warm flush around the heart, strongest on the beat.
    float flush = exp(-d * 2.4) * (0.1 + 0.28 * kick + 0.1 * level);
    rgb = mix(rgb, blood.rgb, flush);

    // Waves: the newest at the heart's edge, older ones further out and fainter.
    vec3 waveColour = mix(blood.rgb, heard.rgb, echo);
    float waves = 0.0;
    for (int k = 0; k < WAVES; k++) {
        float a = age + float(k) * period;
        float r = radius * 0.62 + a * WAVE_SPEED;
        float width = 0.004 + 0.006 * a;
        float ring = smoothstep(width, 0.0, abs(d - r));
        waves += ring * exp(-a * WAVE_FADE);
    }
    rgb = mix(rgb, waveColour, clamp(waves, 0.0, 1.0) * 0.55);

    fragColor = vec4(rgb, 1.0) * qt_Opacity;
}
