#version 440
// The sky behind the house at the hour of the day: sun or moon, stars, and two far skylines
// on the horizon with their windows lit after dusk. Still: it is drawn anew only when the
// hour or the size changes.

layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;

layout(std140, binding = 0) uniform buf {
    mat4 qt_Matrix;
    float qt_Opacity;
    vec2 pixels;
    float hour;
    float unit;
};

float hash(float n) {
    return fract(sin(n * 127.1) * 43758.5453);
}

float hash2(vec2 p) {
    return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453);
}

// A far skyline: 1 inside a house; `lit` marks its bright windows.
float city(vec2 up, float cell, float base, float spread, float seed, out float lit) {
    float id = floor(up.x / cell);
    float local = up.x - id * cell;
    float height = base + spread * hash(id + seed);
    lit = 0.0;
    if (up.y > height || local > cell - 2.0 * unit) {
        return 0.0;
    }
    vec2 grid = up / (vec2(7.0, 9.0) * unit);
    vec2 f = fract(grid);
    lit = step(0.78, hash2(floor(grid) + seed)) * step(0.3, f.x) * step(f.x, 0.75) * step(0.3, f.y)
        * step(f.y, 0.7) * step(up.y, height - 6.0 * unit);
    return 1.0;
}

void main() {
    vec2 px = qt_TexCoord0 * pixels;
    float day = smoothstep(6.0, 9.0, hour) * (1.0 - smoothstep(16.5, 19.5, hour));
    float dawn = max(0.0, 1.0 - abs(hour - 7.0) / 2.0);
    float dusk = max(0.0, 1.0 - abs(hour - 18.5) / 2.5);
    float twilight = max(dawn, dusk);
    float night = clamp(1.0 - day - twilight, 0.0, 1.0);
    float sum = max(1.0, day + twilight + night);

    vec3 top = vec3(0.30, 0.50, 0.74) * day + vec3(0.17, 0.11, 0.30) * twilight + vec3(0.03, 0.04, 0.11) * night;
    vec3 low = vec3(0.86, 0.84, 0.78) * day
        + (hour > 12.0 ? vec3(0.98, 0.47, 0.25) : vec3(0.95, 0.63, 0.55)) * twilight
        + vec3(0.19, 0.12, 0.27) * night;
    vec3 col = mix(top, low, smoothstep(0.0, 0.92, qt_TexCoord0.y)) / sum;

    // Stars.
    vec2 cell = floor(px / (13.0 * unit));
    vec2 spot = fract(px / (13.0 * unit)) - 0.5;
    col += vec3(0.9, 0.92, 1.0) * step(0.97, hash2(cell)) * smoothstep(0.16, 0.0, length(spot))
        * night * (1.0 - smoothstep(0.3, 0.7, qt_TexCoord0.y));

    // Sun by day, moon by night, high up on the left.
    vec2 orb = px - vec2(max(34.0 * unit, pixels.x * 0.03), pixels.y * (0.09 + 0.3 * twilight));
    float d = length(orb) / unit;
    float moon = step(0.5, night);
    vec3 tone = moon > 0.5 ? vec3(0.93, 0.92, 0.82) : vec3(1.0, 0.86, 0.50);
    float bite = moon > 0.5 ? smoothstep(14.0, 16.0, length(orb / unit - vec2(8.0, -5.0))) : 1.0;
    col = mix(col, tone, smoothstep(16.0, 14.5, d) * bite) + tone * exp(-d / 30.0) * 0.16;

    // Two skylines, the far one paler.
    float dark = night + 0.5 * twilight;
    vec2 up = vec2(px.x, pixels.y - px.y);
    float lit;
    vec3 horizon = low / sum;
    if (city(up, 46.0 * unit, pixels.y * 0.14, pixels.y * 0.24, 3.0, lit) > 0.0) {
        col = mix(horizon, vec3(0.07, 0.06, 0.14), 0.45);
        col += vec3(1.0, 0.72, 0.36) * lit * dark * 0.45;
    }
    if (city(up + vec2(23.0 * unit, 0.0), 71.0 * unit, pixels.y * 0.07, pixels.y * 0.17, 11.0, lit) > 0.0) {
        col = mix(vec3(0.24, 0.22, 0.28), vec3(0.04, 0.03, 0.07), dark);
        vec3 window = hash(floor(up.x / (71.0 * unit))) > 0.75 ? vec3(0.35, 0.85, 0.95) : vec3(1.0, 0.66, 0.28);
        col += window * lit * dark * 0.8;
    }

    fragColor = vec4(col, 1.0) * qt_Opacity;
}
