#version 440
// The carriage wall with its panes, and behind them the landscape the train passes: sky by
// the hour of the day, hills, two skylines with lit windows by night, a field, and the
// catenary with its masts close by. One landscape runs behind all panes.
//
//   wall | poster | [ pane ] | [ pane ] | [ pane ] |     each pane: top right and bottom
//                                                         left corner cut
// `distance` grows while the train runs; `hour` 0..24; `sway` 1 on a beat, falling to 0.

layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;

layout(std140, binding = 0) uniform buf {
    mat4 qt_Matrix;
    float qt_Opacity;
    vec2 pixels;
    float distance;
    float hour;
    float sway;
    float wall;
    float panes;
    float margin;
};

float hash(float n) {
    return fract(sin(n * 127.1) * 43758.5453);
}

float hash2(vec2 p) {
    return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453);
}

float noise(float x) {
    float i = floor(x);
    float f = fract(x);
    return mix(hash(i), hash(i + 1.0), f * f * (3.0 - 2.0 * f));
}

// How much day (x), dusk or dawn (y) and night (z) the hour has; y also says which of both.
vec3 daytime(float h) {
    float day = smoothstep(6.0, 9.0, h) * (1.0 - smoothstep(16.5, 19.5, h));
    float dawn = max(0.0, 1.0 - abs(h - 7.0) / 2.0);
    float dusk = max(0.0, 1.0 - abs(h - 18.5) / 2.5);
    float twilight = max(dawn, dusk);
    float night = clamp(1.0 - day - twilight, 0.0, 1.0);
    return vec3(day, twilight, night);
}

vec3 sky(vec2 p, vec3 t, float h) {
    bool evening = h > 12.0;
    vec3 top = vec3(0.30, 0.55, 0.80) * t.x + vec3(0.16, 0.12, 0.34) * t.y + vec3(0.025, 0.035, 0.10) * t.z;
    vec3 low = vec3(0.80, 0.86, 0.88) * t.x
        + (evening ? vec3(0.98, 0.45, 0.24) : vec3(0.96, 0.62, 0.55)) * t.y
        + vec3(0.14, 0.12, 0.27) * t.z;
    return mix(top, low, smoothstep(0.0, 0.72, p.y)) / max(1.0, t.x + t.y + t.z);
}

// A skyline of boxes: returns coverage and puts the lit windows' share in `lit`.
float city(vec2 p, float cell, float base, float spread, float seed, out float lit) {
    float id = floor(p.x / cell);
    float local = fract(p.x / cell);
    float height = base + spread * hash(id + seed) * step(0.25, hash(id * 3.0 + seed));
    float up = 1.0 - p.y;
    lit = 0.0;
    if (up > height || local > 0.92) {
        return 0.0;
    }
    vec2 grid = vec2(local * cell * 42.0, up * 34.0);
    vec2 in_ = fract(grid);
    float on = step(0.72, hash2(floor(grid) + vec2(id, seed)));
    lit = on * step(0.3, in_.x) * step(in_.x, 0.75) * step(0.3, in_.y) * step(in_.y, 0.7)
        * step(up, height - 0.03);
    return 1.0;
}

// The view out of the window: `p.x` in pane heights along the track, `p.y` 0 top to 1 bottom.
vec3 land(vec2 view, float along) {
    vec3 t = daytime(hour);
    vec3 col = sky(view, t, hour);
    float dark = t.z + 0.5 * t.y;

    // Stars, sun and moon: they are far, and stay where they are.
    vec2 cell = floor(view * 46.0);
    vec2 spot = fract(view * 46.0) - 0.5;
    col += vec3(0.9, 0.92, 1.0) * step(0.975, hash2(cell)) * smoothstep(0.22, 0.0, length(spot))
        * t.z * (1.0 - smoothstep(0.2, 0.55, view.y));
    float aspect = (pixels.x - wall) / max(1.0, pixels.y - 2.0 * margin);
    vec2 orb = vec2(view.x - aspect * 0.78, view.y - (0.18 + 0.38 * t.y));
    float d = length(orb);
    vec3 orbColor = t.z > 0.5 ? vec3(0.93, 0.92, 0.82) : vec3(1.0, 0.78, 0.45);
    float bite = t.z > 0.5 ? smoothstep(0.052, 0.058, length(orb - vec2(0.035, -0.02))) : 1.0;
    col += orbColor * (smoothstep(0.07, 0.064, d) * bite + exp(-d * 8.0) * 0.18);

    // Far hills.
    float x = view.x + along * 0.04;
    float ridge = 0.66 - 0.30 * noise(x * 1.3) - 0.09 * noise(x * 4.3) - 0.02 * noise(x * 17.0);
    vec3 hill = mix(sky(vec2(0.0, 0.7), t, hour), vec3(0.08, 0.10, 0.20), 0.45);
    col = mix(col, hill, step(ridge, view.y));

    // Two skylines, the nearer one darker and faster.
    float lit;
    vec2 far = vec2(view.x + along * 0.14, view.y);
    if (city(far, 0.13, 0.20, 0.24, 3.0, lit) > 0.0) {
        col = mix(hill, vec3(0.05, 0.05, 0.11), 0.45);
        col += mix(vec3(0.16, 0.18, 0.20), vec3(1.0, 0.72, 0.36), min(1.0, dark * 2.0)) * lit * max(dark, 0.6) * 0.75;
    }
    vec2 near = vec2(view.x + along * 0.34, view.y);
    if (city(near, 0.21, 0.13, 0.20, 11.0, lit) > 0.0 && noise(near.x * 0.8) > 0.34) {
        col = mix(vec3(0.20, 0.19, 0.24), vec3(0.035, 0.03, 0.06), dark);
        vec3 window = hash(floor(near.x / 0.21)) > 0.82 ? vec3(0.35, 0.85, 0.95) : vec3(1.0, 0.66, 0.28);
        col += mix(vec3(0.30, 0.34, 0.40), window, min(1.0, dark * 2.0)) * lit * max(dark, 0.5);
    }

    // Trees and the ground beside the track.
    float tx = view.x + along * 0.75;
    float crown = 0.91 - 0.13 * pow(noise(tx * 5.0), 3.0) - 0.03 * noise(tx * 31.0);
    vec3 green = mix(vec3(0.17, 0.27, 0.17), vec3(0.025, 0.035, 0.055), dark);
    col = mix(col, green, step(crown, view.y));
    float field = step(0.89, view.y);
    float streak = noise((view.x + along * 1.6) * 7.0 + floor(view.y * 90.0) * 17.0);
    col = mix(col, green * (0.6 + 0.5 * streak), field);

    // Street lamps along the road beside the track, lit from dusk on.
    float road = view.x + along * 1.1;
    vec2 lamp = vec2((fract(road / 0.55) - 0.5) * 0.55, view.y - 0.80);
    col = mix(col, vec3(0.03), step(abs(lamp.x), 0.004) * step(0.80, view.y) * step(view.y, 0.91));
    float glow = exp(-length(lamp * vec2(1.0, 1.3)) * 38.0);
    col += vec3(1.0, 0.70, 0.30) * dark * (glow + smoothstep(0.011, 0.006, length(lamp)));
    // The fence and the rail of the other track, closest of all.
    float fence = view.x + along * 2.0;
    col = mix(col, vec3(0.03, 0.025, 0.04), step(fract(fence / 0.09), 0.14) * step(0.925, view.y) * step(view.y, 0.975));
    col = mix(col, vec3(0.03, 0.025, 0.04), step(abs(view.y - 0.935), 0.004));
    col = mix(col, mix(vec3(0.66, 0.66, 0.70), vec3(0.34, 0.27, 0.30), dark), step(abs(view.y - 0.986), 0.004));

    // The catenary and its masts, close and quick.
    float wire = 0.11 + 0.035 * sin(fract((view.x + along * 2.2) / 1.35) * 3.14159);
    col = mix(col, vec3(0.03), 0.6 * smoothstep(0.004, 0.0015, abs(view.y - wire)));
    col = mix(col, vec3(0.03), 0.6 * smoothstep(0.004, 0.0015, abs(view.y - 0.07)));
    float mast = fract((view.x + along * 2.2) / 1.35) * 1.35;
    float post = step(mast, 0.022) * step(0.04, view.y);
    float arm = step(mast, 0.12) * step(abs(view.y - 0.075), 0.006);
    col = mix(col, vec3(0.025, 0.02, 0.035), max(post, arm));

    return col;
}

void main() {
    vec2 px = qt_TexCoord0 * pixels;
    float gap = margin * 1.4;
    float count = panes;
    float width = (pixels.x - wall - margin - gap * (count - 1.0)) / count;
    float height = pixels.y - 2.0 * margin;
    float cut = min(height, width) * 0.13;

    // The wall: dark and warm, a lamp's glow along its top, the seams of its panels.
    vec3 col = mix(vec3(0.17, 0.11, 0.085), vec3(0.085, 0.055, 0.05), qt_TexCoord0.y);
    col += vec3(0.30, 0.18, 0.07) * exp(-px.y / (margin * 0.8));
    col *= 0.96 + 0.08 * step(0.5, fract(px.x / (margin * 0.45)));

    float local = mod(px.x - wall, width + gap);
    float index = floor((px.x - wall) / (width + gap));
    vec2 q = vec2(local, px.y - margin);
    bool column = px.x >= wall && index < count;
    // Distance into the pane, negative outside: the box, and the two cut corners.
    float box = min(min(q.x, width - q.x), min(q.y, height - q.y));
    float corners = min((width - q.x) + q.y, q.x + (height - q.y)) - cut;
    float inside = column ? min(box, corners * 0.7071) : -1000.0;

    if (inside > 0.0) {
        float shake = 0.004 * sin(distance * 9.0) + 0.012 * sway;
        vec2 view = vec2((px.x - wall) / height, clamp(q.y / height + shake, 0.0, 1.0));
        col = land(view, distance * 0.6);
        // The glass: a slant of light and the warmth of the carriage mirrored low.
        float slant = fract((q.x + q.y * 0.6) / (width * 1.4));
        col += vec3(0.06) * smoothstep(0.10, 0.0, abs(slant - 0.3));
        col += vec3(0.07, 0.035, 0.0) * smoothstep(0.65, 1.0, q.y / height);
        col *= 0.82 + 0.18 * smoothstep(0.0, 14.0, inside);
    }
    // The frame around each pane.
    float frame = 1.0 - smoothstep(3.0, 4.0, abs(inside + 1.5));
    vec3 metal = mix(vec3(0.55, 0.40, 0.24), vec3(0.20, 0.13, 0.09), qt_TexCoord0.y);
    col = mix(col, metal, frame * (column ? 1.0 : 0.0));

    fragColor = vec4(col, 1.0) * qt_Opacity;
}
