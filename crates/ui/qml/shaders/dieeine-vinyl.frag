#version 440
// A record seen from above: fine grooves with dark gaps between the tracks, a fixed
// window light that glides over them (so the groove glints while the record turns), a
// label that carries the album's colour, a notch and dust that turn with `spin`. The part
// of the record already played (`played`, 0..1 of the groove zone) is a little duller.
// Colours come opaque.

layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;

layout(std140, binding = 0) uniform buf {
    mat4 qt_Matrix;
    float qt_Opacity;
    float spin;
    float tracks;
    float played;
    float glow;
    float light;
    vec4 label;
    vec4 ink;
};

const float GROOVE_OUT = 0.95;
const float GROOVE_IN = 0.40;
const float LABEL_R = 0.34;
const float HOLE_R = 0.03;
const float GROOVE_FREQ = 520.0;
const float PI = 3.14159265;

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
    float px = fwidth(r);
    float body = 1.0 - smoothstep(1.0 - 2.0 * px, 1.0, r);
    if (body <= 0.0) {
        fragColor = vec4(0.0);
        return;
    }

    float a = atan(p.y, p.x);
    float turned = a - spin;

    // Grooves, faded to an average where they would alias.
    float wobble = 0.6 * noise(vec2(turned * 3.0, r * 40.0));
    float groove = 0.5 + 0.5 * sin(r * GROOVE_FREQ + wobble);
    groove = mix(0.5, groove, clamp(1.0 - px * GROOVE_FREQ * 0.35, 0.0, 1.0));
    float zone = smoothstep(GROOVE_IN - 0.01, GROOVE_IN + 0.01, r) * (1.0 - smoothstep(GROOVE_OUT, GROOVE_OUT + 0.012, r));

    // The gaps between tracks: smooth, dark rings.
    float gaps = 0.0;
    float span = (GROOVE_OUT - GROOVE_IN) / max(tracks, 1.0);
    for (int k = 1; k < 24; k++) {
        if (float(k) >= tracks) {
            break;
        }
        float rk = GROOVE_OUT - float(k) * span;
        gaps = max(gaps, 1.0 - smoothstep(0.003, 0.009, abs(r - rk)));
    }

    vec3 vinyl = vec3(0.045, 0.045, 0.05);
    float nowR = GROOVE_OUT - played * (GROOVE_OUT - GROOVE_IN);
    float worn = smoothstep(nowR - 0.004, nowR + 0.004, r) * zone;
    vec3 rgb = vinyl + vec3(0.03) * groove * zone;
    rgb = mix(rgb, vec3(0.02), gaps * zone * 0.9);
    rgb += vec3(0.012) * worn;

    // Window light: two lobes across the record, strongest on the grooves, not turning.
    float lobe = pow(max(0.0, cos(2.0 * (a - 0.9))), 10.0);
    float sheen = lobe * (0.35 + 0.65 * groove) * (0.4 + 0.6 * zone) * (1.0 - 0.6 * gaps);
    rgb += vec3(0.55, 0.52, 0.5) * sheen * (0.35 + 0.35 * light) * smoothstep(LABEL_R, LABEL_R + 0.05, r);

    // Scratches and dust that turn with the record.
    float scratch = smoothstep(0.82, 0.98, noise(vec2(turned * 40.0, r * 3.0))) * zone;
    rgb += vec3(0.1) * scratch * 0.6;

    // Rim: a soft bevel.
    rgb += vec3(0.1) * smoothstep(0.955, 0.985, r) * (1.0 - smoothstep(0.985, 1.0, r));

    // Label: the cover's colour, an inner ring, a notch and a dot that turn, the hole.
    if (r < LABEL_R) {
        float rl = r / LABEL_R;
        vec3 lab = label.rgb * (0.9 + 0.1 * noise(vec2(turned * 6.0, rl * 8.0)));
        lab = mix(lab, ink.rgb, (1.0 - smoothstep(0.0, 0.015, abs(rl - 0.82))) * 0.7);
        lab = mix(lab, ink.rgb, (1.0 - smoothstep(0.0, 0.03, abs(rl - 0.5))) * 0.35);
        float dotA = 1.0 - smoothstep(0.05, 0.09, length(vec2(cos(spin), sin(spin)) * 0.62 - p / LABEL_R));
        lab = mix(lab, ink.rgb, dotA);
        lab += glow * 0.18;
        rgb = lab;
    }
    rgb = mix(rgb, vec3(0.0), 1.0 - smoothstep(HOLE_R, HOLE_R + 0.01, r));

    fragColor = vec4(clamp(rgb, 0.0, 1.0) * body, body) * qt_Opacity;
}
