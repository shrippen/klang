#version 440
// The front of a house at night: plaster wall, a cornice, windows in rows. One window is lit
// by the album living there: curtains stir, a figure sways to the beat, the light bleeds onto
// the wall. A few other windows glow dimly, the rest are dark glass. `gain` (0..1) is how
// loudly the person hears this house, `kick` (1 -> 0) the last beat, `level` the loudness.
// Sizes are in floor heights (`wUnits` x `hUnits`). Colours come opaque.

layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;

layout(std140, binding = 0) uniform buf {
    mat4 qt_Matrix;
    float qt_Opacity;
    float time;
    float wUnits;
    float hUnits;
    float cols;
    float floors;
    float lit;
    float seed;
    float shine;
    float kick;
    float level;
    vec4 wall;
    vec4 glass;
    vec4 glow;
    vec4 warm;
};

const vec2 WIN_ORIGIN = vec2(0.35);
const vec2 WIN_SIZE = vec2(0.55, 0.65);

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

// Inside of the lit window, `w` in 0..1: warm light, curtains, a figure.
vec3 litWindow(vec2 w) {
    vec3 c = mix(warm.rgb, glow.rgb, 0.3 + 0.2 * w.y) * (0.75 + 0.3 * kick * shine);

    // Curtains: two panels whose inner edge sways.
    float sway = 0.04 * sin(w.y * 7.0 + time * 1.3 + seed) * (0.6 + level * 3.0);
    float edge = 0.2 + sway + 0.03 * sin(w.y * 19.0 + time * 0.7);
    float side = min(w.x, 1.0 - w.x);
    float fold = 0.8 + 0.2 * sin(w.x * 60.0);
    c = mix(c, glow.rgb * 0.45 * fold, smoothstep(edge + 0.02, edge - 0.02, side));

    // A figure in every other window, bobbing with the beat.
    if (mod(seed, 2.0) < 1.0) {
        float bob = 0.04 * kick + 0.015 * sin(time * 2.1 + seed);
        vec2 head = vec2(w.x - 0.5 - 0.03 * sin(time * 1.1 + seed), w.y - 0.42 + bob);
        vec2 body = vec2((w.x - 0.5) * 1.5, w.y - 0.78 + bob);
        float fig = max(smoothstep(0.12, 0.1, length(head * vec2(1.0, 0.8))),
                        smoothstep(0.3, 0.28, length(body * vec2(1.0, 1.3))));
        c = mix(c, vec3(0.05, 0.03, 0.04), fig * 0.92);
    }

    // Mullions.
    float bar = max(smoothstep(0.03, 0.0, abs(w.x - 0.5)), smoothstep(0.03, 0.0, abs(w.y - 0.5)));
    return mix(c, wall.rgb * 0.3, bar * 0.8);
}

void main() {
    vec2 uv = qt_TexCoord0;
    vec2 p = uv * vec2(wUnits, hUnits);

    // Plaster, lighter low down where the street lights it, with a cornice on top.
    vec3 col = wall.rgb * (0.8 + 0.3 * noise(p * vec2(8.0, 16.0) + seed * 5.0));
    col *= 0.85 + 0.25 * uv.y;
    col = mix(col, wall.rgb * 0.55, smoothstep(0.22, 0.16, p.y));
    col += wall.rgb * 0.5 * smoothstep(0.02, 0.0, abs(p.y - 0.22));

    vec2 w = p - WIN_ORIGIN;
    vec2 cell = floor(w);
    float index = cell.y * cols + cell.x;
    bool grid = cell.x >= 0.0 && cell.x < cols && cell.y >= 0.0 && cell.y < floors;
    vec2 f = fract(w);

    // Light of the lit window bleeding onto the wall around it.
    float li = mod(lit, cols);
    float lj = floor(lit / cols);
    vec2 centre = WIN_ORIGIN + vec2(li, lj) + WIN_SIZE * 0.5;
    float bleed = exp(-length((p - centre) * vec2(1.0, 0.8)) * 1.8) * (0.25 + 0.6 * shine);
    col += glow.rgb * bleed * 0.45;

    if (grid) {
        vec2 inside = f / WIN_SIZE;
        float frame = 0.07;
        float pane = step(0.0, inside.x) * step(inside.x, 1.0) * step(0.0, inside.y) * step(inside.y, 1.0);
        float sill = step(0.0, inside.x + 0.1) * step(inside.x, 1.1) * step(0.99, inside.y) * step(inside.y, 1.12);
        col = mix(col, wall.rgb * 1.5, sill * 0.7);

        if (pane > 0.0) {
            vec3 win;
            float home = hash(vec2(index, seed));
            if (abs(index - lit) < 0.5) {
                win = litWindow(inside);
            } else if (home < 0.18) {
                // Someone else's evening: a dim lamp, now and then a blue screen.
                float tv = step(0.5, hash(vec2(index + 3.0, seed)));
                vec3 lamp = mix(warm.rgb * 0.5, vec3(0.25, 0.4, 0.8), tv);
                win = lamp * (0.45 + 0.2 * noise(vec2(time * (0.3 + tv * 2.0), index)));
            } else {
                // Dark glass with a slant of reflected sky.
                win = glass.rgb * (1.0 + 0.8 * smoothstep(0.35, 0.0, abs(inside.x + inside.y * 0.6 - 0.7)));
            }
            float rim = step(inside.x, frame) + step(1.0 - frame, inside.x) + step(inside.y, frame) + step(1.0 - frame, inside.y);
            col = mix(win, wall.rgb * 0.5, clamp(rim, 0.0, 1.0));
        }
    }

    // A strip of shade at the foot of the wall.
    col *= 1.0 - 0.35 * smoothstep(0.9, 1.0, uv.y);

    fragColor = vec4(col, 1.0) * qt_Opacity;
}
