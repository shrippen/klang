#version 440
// The prism: eight nested cut-corner frames of glass, each turned by its own angle, a ray of
// light from the left that leaves them split into warm colours, and a stone in the middle.
// Colours come premultiplied; `turns0`/`turns1` are the frames' angles in radians, inner first.

layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;

layout(std140, binding = 0) uniform buf {
    mat4 qt_Matrix;
    float qt_Opacity;
    float width;
    float level;
    float low;
    vec4 turns0;
    vec4 turns1;
    vec4 ground;
    vec4 glowColour;
    vec4 tag;
    vec4 negative;
    vec4 neutral;
    vec4 accent;
    vec4 info;
    vec4 strong;
};

const int FRAMES = 8;
const float INNER = 0.075;
const float OUTER = 0.36;
const float CUT = 0.42;

vec2 turned(vec2 p, float angle) {
    float s = sin(angle);
    float c = cos(angle);
    return vec2(c * p.x + s * p.y, c * p.y - s * p.x);
}

// Signed distance to a square of half side `a`, top right and bottom left corners cut.
float frame(vec2 p, float a) {
    float box = max(abs(p.x), abs(p.y)) - a;
    float cuts = (abs(p.x - p.y) - (2.0 - CUT) * a) * 0.7071;
    return max(box, cuts);
}

void over(inout vec4 under, vec4 paint, float cover) {
    under = paint * cover + under * (1.0 - paint.a * cover);
}

void stroke(inout vec4 under, vec4 paint, float d, float thick) {
    over(under, paint, clamp(thick * 0.5 + 0.5 - abs(d), 0.0, 1.0) * min(1.0, thick));
}

vec4 ray(vec2 uv) {
    vec4 light = vec4(0.0);
    float t = clamp(uv.x * 2.0, 0.0, 1.0);
    // White light in.
    float top = mix(0.62, 0.494, t);
    float bottom = mix(0.645, 0.506, t);
    float in1 = clamp((uv.y - top) * width + 0.5, 0.0, 1.0) * clamp((bottom - uv.y) * width + 0.5, 0.0, 1.0);
    light += strong * mix(0.12, 0.4 + 0.3 * level, t) * in1 * step(uv.x, 0.5);
    // Warm colours out.
    float out1 = (uv.x - 0.5) * 2.0;
    if (out1 <= 0.0) {
        return light;
    }
    for (int i = 0; i < 3; i++) {
        float from = mix(0.5, 0.66 - float(i) * 0.1, out1);
        float to = mix(0.5, 0.745 - float(i) * 0.1, out1);
        float cover = clamp((uv.y - from) * width + 0.5, 0.0, 1.0) * clamp((to - uv.y) * width + 0.5, 0.0, 1.0);
        vec4 colour = i == 0 ? negative : i == 1 ? neutral : accent;
        light += colour * mix(0.4 + 0.3 * level, 0.08, out1) * cover;
    }
    return light;
}

void main() {
    vec2 uv = qt_TexCoord0;
    vec2 p = (uv - 0.5) * width;
    float away = length(uv - 0.5) / 0.62;
    vec4 colour = ground;
    vec4 rim = tag * 0.12;
    vec4 back = away < 0.55 ? mix(glowColour, rim, away / 0.55)
        : mix(rim, vec4(0.0), clamp((away - 0.55) / 0.45, 0.0, 1.0));
    over(colour, back, 1.0);

    float loud = clamp(level * 2.0, 0.0, 1.0);
    for (int i = FRAMES - 1; i >= 0; i--) {
        float outward = float(i) / float(FRAMES - 1);
        float breath = 1.0 + low * (0.16 - 0.08 * outward);
        float a = width * (INNER + (OUTER - INNER) * pow(outward, 1.15)) * breath;
        if (length(p) > a * 1.6) {
            continue;
        }
        float angle = i < 4 ? turns0[i] : turns1[i - 4];
        float bright = (0.95 - outward * 0.45) * (0.75 + 0.25 * loud);
        vec2 q = turned(p, angle);

        // Glass: each frame lays a pane over the ones outside it, warm and dark by turns.
        float inside = clamp(0.5 - frame(q, a), 0.0, 1.0);
        over(colour, i - 2 * (i / 2) == 1 ? negative * 0.11 : ground * 0.3, inside);
        float along = clamp((q.x + q.y + 2.0 * a) / (4.0 * a), 0.0, 1.0);
        over(colour, accent * 0.16 * bright * clamp(1.0 - along * 2.0, 0.0, 1.0), inside);

        // The light's colours, a little apart.
        stroke(colour, negative * bright * 0.7, frame(turned(q, -0.028), a * 1.03), max(0.6, width * 0.004));
        stroke(colour, neutral * bright, frame(q, a), max(0.6, width * 0.01));
        stroke(colour, accent * bright * 0.7, frame(turned(q, 0.028), a * 0.97), max(0.6, width * 0.004));
        // Sparing cyan.
        if (i == 2 || i == 6) {
            stroke(colour, info * bright * 0.8, frame(turned(q, -0.08), a * 0.93), max(0.7, width * 0.003));
        }
    }
    colour.rgb += ray(uv).rgb;

    // The stone in the middle.
    float r = width * (0.035 + 0.015 * low);
    float reach = length(p) / (r * 4.0);
    vec4 heart = strong * (0.75 + 0.25 * level);
    vec4 core = reach < 0.25 ? mix(heart, accent * 0.5, reach / 0.25)
        : mix(accent * 0.5, vec4(0.0), clamp((reach - 0.25) / 0.75, 0.0, 1.0));
    over(colour, core, 1.0);
    over(colour, strong, clamp(0.5 - frame(turned(p, turns0[0] + 0.7854), r * 0.8), 0.0, 1.0));

    float noise = fract(52.98 * fract(dot(gl_FragCoord.xy, vec2(0.0671, 0.0058))));
    fragColor = (colour + vec4(vec3((noise - 0.5) / 255.0), 0.0)) * qt_Opacity;
}
