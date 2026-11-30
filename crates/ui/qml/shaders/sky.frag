#version 440
// The weather's sky: layers of cloud drifting with the wind, and streaks of rain blown
// across it. `wind` (0 calm .. 1 storm) sets speed, tearing and how much it rains,
// `cover` (0 clear .. 1 overcast) how much sky the clouds hide, `light` (0 dull ..
// 1 bright) the colour between `dull` and `bright`.

layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;

layout(std140, binding = 0) uniform buf {
    mat4 qt_Matrix;
    float qt_Opacity;
    float time;
    float wind;
    float cover;
    float light;
    float aspect;
    vec4 dull;
    vec4 bright;
    vec4 cloud;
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

// Five octaves of noise: soft shapes with frayed edges.
float fbm(vec2 p) {
    float sum = 0.0;
    float amp = 0.5;
    for (int i = 0; i < 5; i++) {
        sum += amp * noise(p);
        p = p * 2.03 + vec2(1.7, 9.2);
        amp *= 0.5;
    }
    return sum;
}

// Thin streaks leaning with the wind; more and faster the stronger it blows.
float streaks(vec2 uv) {
    vec2 lean = normalize(vec2(1.0, 0.15 + wind * 0.7));
    vec2 p = vec2(dot(uv, lean), dot(uv, vec2(-lean.y, lean.x)));
    p *= vec2(5.0, 55.0);
    p.x -= time * (0.3 + wind * 3.5);

    vec2 cell = floor(p);
    vec2 f = fract(p);
    float h = hash(cell);
    float density = 0.04 + wind * 0.3;
    if (h > density) {
        return 0.0;
    }
    float len = 0.25 + 0.5 * hash(cell + 7.0);
    float across = smoothstep(0.12, 0.0, abs(f.y - 0.5));
    float along = smoothstep(0.0, 0.08, f.x) * smoothstep(len, len - 0.15, f.x);
    return across * along;
}

void main() {
    vec2 uv = vec2(qt_TexCoord0.x * aspect, qt_TexCoord0.y);
    float speed = 0.02 + wind * 0.25;

    // Two layers at different heights move at different speeds: depth.
    vec2 drift = vec2(time * speed, time * speed * 0.15);
    float high = fbm(uv * 2.0 + drift * 0.6);
    float low = fbm(uv * 3.5 + drift * 1.4 + vec2(fbm(uv * 1.5 + drift), 0.0) * wind);

    float edge = mix(0.62, 0.38, cover);
    float clouds = smoothstep(edge, edge + 0.25 - wind * 0.12, mix(high, low, 0.55));

    // Brighter towards the top: the sky has a direction.
    vec3 sky = mix(dull.rgb, bright.rgb, light) * (0.85 + 0.15 * (1.0 - qt_TexCoord0.y));
    vec3 colour = mix(sky, cloud.rgb, clouds * (0.55 + 0.35 * cover));
    colour = mix(colour, cloud.rgb * 1.2, streaks(uv) * (0.15 + 0.35 * wind));

    fragColor = vec4(colour, 1.0) * qt_Opacity;
}
