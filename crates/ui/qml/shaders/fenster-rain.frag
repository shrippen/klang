#version 440
// Weather in front of the street: fine rain slanting down in three depths, and low fog
// drifting along the road. `rain` (0..1) how much it rains, `fog` how thick the fog lies,
// `scroll` the walk in stage heights (the fog slides past). Premultiplied; colours opaque.

layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;

layout(std140, binding = 0) uniform buf {
    mat4 qt_Matrix;
    float qt_Opacity;
    float time;
    float aspect;
    float scroll;
    float ground;
    float rain;
    float fog;
    vec4 mist;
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

    // Rain: each layer is columns of falling streaks, slanted by the wind.
    float drops = 0.0;
    for (int l = 0; l < 3; l++) {
        float fl = float(l);
        float cols = 40.0 + fl * 35.0;
        float x = uv.x * aspect * cols + uv.y * cols * 0.12;
        float id = floor(x);
        float h = hash(vec2(id, fl));
        float phase = fract(uv.y * (0.9 + fl * 0.4) - time * (0.9 + fl * 0.5 + h * 0.4) + h * 9.0);
        float tail = pow(phase, 14.0);
        float thin = smoothstep(0.22, 0.0, abs(fract(x) - 0.5));
        drops += tail * thin * step(h, rain) * (0.25 + 0.12 * fl);
    }

    // Fog: banks of noise sliding past, densest just above the road.
    float low = exp(-abs(uv.y - (ground - 0.02)) * 7.0);
    float bank = noise(vec2(uv.x * aspect * 1.6 + scroll * 0.6 + time * 0.04, uv.y * 4.0 + time * 0.02))
               * 0.6 + noise(vec2(uv.x * aspect * 3.5 + scroll * 0.9 - time * 0.07, uv.y * 7.0)) * 0.4;
    float haze = fog * low * smoothstep(0.25, 0.8, bank);

    float a = clamp(drops * 0.4 + haze * 0.55, 0.0, 1.0);
    fragColor = vec4(mist.rgb * a, a) * qt_Opacity;
}
