#version 440
// The night behind the street: a sky with stars and a moon, two layers of far-off skyline
// with a few lit windows (they slide slower than the houses: parallax), and the wet road
// with a dull sheen. `scroll` is how far the person has walked, in stage heights; `ground`
// the road's top edge in 0..1 from the top. Colours come opaque.

layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;

layout(std140, binding = 0) uniform buf {
    mat4 qt_Matrix;
    float qt_Opacity;
    float time;
    float aspect;
    float scroll;
    float ground;
    float level;
    vec4 skyTop;
    vec4 skyLow;
    vec4 road;
    vec4 lamp;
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

// One skyline layer: boxes of random height; returns 1 inside, and adds lit windows to `lit`.
float skyline(vec2 p, float cell, float top, float spread, float seed, inout float lit) {
    float id = floor(p.x / cell);
    float h = top + spread * hash(vec2(id, seed));
    float up = ground - p.y;
    if (up < 0.0 || up > h) {
        return 0.0;
    }
    vec2 g = vec2(p.x / cell * 5.0, up / cell * 6.0);
    vec2 wc = floor(g);
    vec2 wf = fract(g);
    float on = step(0.82, hash(wc + seed * 3.0 + id));
    float blink = 0.7 + 0.3 * sin(time * 0.6 + hash(wc) * 40.0);
    float inside = step(0.25, wf.x) * step(wf.x, 0.75) * step(0.3, wf.y) * step(wf.y, 0.75);
    lit += on * inside * blink;
    return 1.0;
}

void main() {
    vec2 uv = qt_TexCoord0;
    vec3 col;

    if (uv.y < ground) {
        // Sky: dark on top, a faint haze of city light at the horizon.
        float t = uv.y / ground;
        col = mix(skyTop.rgb, skyLow.rgb, pow(t, 1.6));

        // Stars twinkle, thinning out toward the haze.
        vec2 sp = vec2(uv.x * aspect + scroll * 0.02, uv.y) * 60.0;
        vec2 sc = floor(sp);
        float star = step(0.975, hash(sc)) * smoothstep(0.3, 0.0, length(fract(sp) - 0.5));
        col += vec3(0.9, 0.92, 1.0) * star * (0.5 + 0.5 * sin(time * 2.0 + hash(sc + 5.0) * 30.0)) * (1.0 - t) * 1.2;

        // The moon, with a wide halo.
        vec2 m = vec2((uv.x - 0.78) * aspect, uv.y - 0.14 * ground);
        float md = length(m);
        col += lamp.rgb * (smoothstep(0.045, 0.04, md) * 0.55 + exp(-md * 9.0) * 0.12);

        // Far skyline, two layers; the farther one is lighter and slower.
        vec3 far = mix(skyLow.rgb, skyTop.rgb, 0.35);
        float lit = 0.0;
        vec2 pf = vec2(uv.x * aspect + scroll * 0.12, uv.y);
        if (skyline(pf, 0.16, 0.10, 0.16, 1.0, lit) > 0.0) {
            col = far;
        }
        vec3 near = mix(skyTop.rgb, vec3(0.0), 0.35);
        float lit2 = 0.0;
        vec2 pn = vec2(uv.x * aspect + scroll * 0.3, uv.y);
        if (skyline(pn, 0.11, 0.05, 0.11, 7.0, lit2) > 0.0) {
            col = near;
        }
        col += lamp.rgb * (lit * 0.25 + lit2 * 0.55) * (0.8 + 0.4 * level);
    } else {
        // The road: wet, so it holds streaks of the sky's light, and darker toward the viewer.
        float d = (uv.y - ground) / (1.0 - ground);
        col = mix(road.rgb * 1.35, road.rgb * 0.7, d);
        vec2 sp = vec2(uv.x * aspect + scroll, d);
        float streak = noise(vec2(sp.x * 3.0, d * 26.0 + time * 0.1)) * noise(vec2(sp.x * 9.0, d * 60.0));
        col += skyLow.rgb * streak * 0.9 * (1.0 - d * 0.6);

        // Kerb.
        col = mix(col, lamp.rgb * 0.35, smoothstep(0.012, 0.0, d) * 0.5);
    }

    fragColor = vec4(col, 1.0) * qt_Opacity;
}
