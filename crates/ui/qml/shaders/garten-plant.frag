#version 440
// One plant of the garden, drawn from numbers: a stem that leans with dryness and sways
// in the wind, leaves that come with listening, a bud or a blossom on top that breathes
// with the music, and rain streaks while it is watered. The view is 120 x 150 units,
// bottom aligned in the item (`size` in pixels). Colours come opaque.

layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;

layout(std140, binding = 0) uniform buf {
    mat4 qt_Matrix;
    float qt_Opacity;
    float time;
    float vigor;
    float dry;
    float bloom;
    float bud;
    float sway;
    float pulse;
    float glow;
    float drip;
    float seed;
    vec2 size;
    vec4 green;
    vec4 petal;
    vec4 heart;
    vec4 soil;
    vec4 water;
};

const float VIEW_W = 120.0;
const float VIEW_H = 150.0;
const float GROUND = 146.0;
const float MIN_HEIGHT = 34.0;
const float FULL_HEIGHT = 96.0;
const float MAX_LEAN = 34.0;
const int MAX_LEAVES = 7;
const float TAU = 6.2831853;

float hash(float n) {
    return fract(sin(n * 127.1) * 43758.5453);
}

// Coverage of a signed distance in view units: 1 inside, 0 outside, one pixel soft.
float cover(float d, float px) {
    return clamp(0.5 - d / px, 0.0, 1.0);
}

// Distance (roughly, in units) to a unit-circle ellipse of radii r.
float ellipseDist(vec2 q, vec2 r) {
    float d = length(q / r);
    return (d - 1.0) * min(r.x, r.y);
}

vec2 turn(vec2 q, float a) {
    float c = cos(a);
    float s = sin(a);
    return vec2(c * q.x + s * q.y, -s * q.x + c * q.y);
}

vec4 over(vec4 below, vec3 rgb, float a) {
    return below * (1.0 - a) + vec4(rgb * a, a);
}

void main() {
    float scale = min(size.x / VIEW_W, size.y / VIEW_H);
    vec2 px = qt_TexCoord0 * size;
    vec2 p = vec2((px.x - (size.x - VIEW_W * scale) * 0.5) / scale,
                  (px.y - (size.y - VIEW_H * scale)) / scale);
    float aa = 1.0 / scale;

    float stemH = MIN_HEIGHT + vigor * FULL_HEIGHT;
    float lean = dry * MAX_LEAN;
    float wind = sway * sin(time * 1.3 + seed * 6.0) + sway * 0.4 * sin(time * 2.9 + seed * 3.0);

    // Stem centre at height fraction f: leans quadratically, swings more near the top.
    #define STEM_X(f) (VIEW_W * 0.5 + lean * (f) * (f) + wind * (f) * (f))
    #define STEM_Y(f) (GROUND - stemH * (f))

    vec4 acc = vec4(0.0);

    // Glow behind the blossom: light the plant gives while it is heard.
    vec2 top = vec2(STEM_X(1.0), STEM_Y(1.0));
    float halo = glow * exp(-dot(p - top, p - top) / 900.0);
    acc = over(acc, petal.rgb, halo * 0.45);

    // Ground: a thin line and a small mound the plant grows from.
    float line = cover(abs(p.y - GROUND) - 0.5, aa) * step(8.0, p.x) * step(p.x, VIEW_W - 8.0);
    acc = over(acc, soil.rgb, line * 0.8);
    acc = over(acc, soil.rgb, cover(ellipseDist(p - vec2(VIEW_W * 0.5, GROUND), vec2(16.0, 4.5)), aa) * 0.55);

    // Stem.
    float f = (GROUND - p.y) / stemH;
    if (f > 0.0 && f < 1.02) {
        float width = 1.7 - 0.5 * f;
        float d = abs(p.x - STEM_X(f)) - width;
        acc = over(acc, green.rgb * (0.8 + 0.25 * smoothstep(0.0, 1.0, (p.x - STEM_X(f)) / width * 0.5 + 0.5)),
                   cover(d, aa));
    }

    // Leaves, alternating sides, drooping with dryness and fluttering in the wind.
    int leaves = 2 + int(floor(vigor * 5.0 + 0.5));
    for (int i = 0; i < MAX_LEAVES; i++) {
        if (i >= leaves) {
            break;
        }
        float lf = float(i + 1) / (float(leaves) + 1.5);
        float side = (i % 2 == 1) ? 1.0 : -1.0;
        vec2 pivot = vec2(STEM_X(lf), STEM_Y(lf));
        float flutter = sway * 0.025 * sin(time * 2.2 + float(i) * 1.7 + seed * 5.0);
        float angle = side * (20.0 + dry * 40.0) * TAU / 360.0 + flutter;
        vec2 q = turn(p - pivot, angle) - vec2(side * 13.0, 0.0);
        float d = ellipseDist(q, vec2(13.0, 5.0));
        float shade = 0.82 + 0.3 * float(i) / float(MAX_LEAVES);
        float vein = (1.0 - smoothstep(0.0, 0.6, abs(q.y))) * 0.18 * step(abs(q.x), 11.0);
        acc = over(acc, green.rgb * shade + vein, cover(d, aa));
    }

    // Blossom: six petals that open and breathe, or a bud.
    vec2 q0 = p - top;
    if (bloom > 0.01) {
        float breathe = 1.0 + 0.1 * pulse + 0.03 * sin(time * 1.1 + seed * 9.0);
        float open = bloom * breathe;
        for (int i = 0; i < 6; i++) {
            vec2 q = turn(q0, float(i) * TAU / 6.0) - vec2(0.0, -10.0 * open);
            float d = ellipseDist(q, vec2(5.0, 10.0) * open);
            float tip = smoothstep(0.0, 1.0, -q.y / (10.0 * open) * 0.5 + 0.5);
            vec3 rgb = mix(petal.rgb * 0.8, petal.rgb * 1.12 + 0.05, tip);
            acc = over(acc, rgb, cover(d, aa) * smoothstep(0.0, 0.3, bloom));
        }
        float cd = length(q0) - 5.0 * open;
        float seeds = 0.12 * step(0.5, fract(sin(dot(floor(q0 * 1.6), vec2(12.9, 78.2))) * 4375.5));
        acc = over(acc, heart.rgb * (1.0 - seeds), cover(cd, aa) * smoothstep(0.0, 0.3, bloom));
    }
    if (bud > 0.01) {
        float d = ellipseDist(q0 - vec2(0.0, -5.0), vec2(4.0, 7.0) * bud);
        acc = over(acc, mix(green.rgb, petal.rgb, 0.6) * (1.0 + 0.1 * pulse), cover(d, aa));
    }

    // Rain while watered: streaks falling through the plant's whole view, fading as drip ends.
    if (drip > 0.0 && drip < 1.0) {
        float env = sin(drip * 3.14159);
        float column = floor(p.x / 6.0);
        float h = hash(column + seed * 31.0);
        float fall = fract(drip * (2.0 + 2.0 * h) + h);
        float y0 = fall * (VIEW_H + 30.0) - 20.0;
        float streak = (1.0 - smoothstep(0.0, 1.5, abs(p.x - column * 6.0 - 1.0 - h * 4.0)))
                     * step(y0 - 12.0, p.y) * step(p.y, y0);
        acc = over(acc, water.rgb, streak * env * 0.8 * step(0.3, h));
    }

    fragColor = acc * qt_Opacity;
}
