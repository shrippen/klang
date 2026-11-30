#version 440
// Puls: the heart. A heart shape lit from the upper left, swelling with `kick` (0 rest,
// 1 full beat), with slow flow in its flesh and a halo that flares on the beat. Colours come
// opaque; the area around the heart is transparent.

layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;

layout(std140, binding = 0) uniform buf {
    mat4 qt_Matrix;
    float qt_Opacity;
    float time;
    float kick;
    vec4 blood;
    vec4 lit;
    vec4 deep;
};

// How much the heart swells on a full beat, and its size at rest (as a share of the item).
const float SWELL = 0.16;
const float REST_SIZE = 0.95;
// Distance from the heart's middle to its tip, in the shape's own units.
const float MIDDLE = 0.55;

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

float dot2(vec2 v) {
    return dot(v, v);
}

// Signed distance to a heart with its tip at the origin and about 1.2 wide.
float heart(vec2 p) {
    p.x = abs(p.x);
    if (p.y + p.x > 1.0) {
        return sqrt(dot2(p - vec2(0.25, 0.75))) - sqrt(2.0) / 4.0;
    }
    return sqrt(min(dot2(p - vec2(0.0, 1.0)), dot2(p - 0.5 * max(p.x + p.y, 0.0))))
        * sign(p.x - p.y);
}

void main() {
    vec2 p = qt_TexCoord0 * 2.0 - 1.0;
    p.y = -p.y;

    float size = REST_SIZE * (1.0 + SWELL * kick);
    vec2 q = p / size * 1.25 + vec2(0.0, MIDDLE);
    float d = heart(q);

    // Halo outside the shape.
    float halo = exp(-max(d, 0.0) * 7.0) * (0.18 + 0.5 * kick);
    float inside = smoothstep(0.012, -0.012, d);

    // Light from the upper left, from the shape's own edge as a fake surface.
    float h = clamp(-d * 5.0, 0.0, 1.0);
    // Near the axis the shape folds; fade the sideways slope there so no seam shows.
    vec2 grad = vec2(dFdx(d), dFdy(d));
    grad.x *= smoothstep(0.0, 0.14, abs(q.x));
    grad = normalize(grad + 1e-5);
    vec3 n = normalize(vec3(grad * (1.0 - h), h * 1.4 + 0.15));
    vec3 l = normalize(vec3(-0.5, -0.6, 0.7));
    float diffuse = clamp(0.25 + dot(n, l) * 1.1, 0.0, 1.0);
    float gloss = pow(clamp(dot(reflect(-l, n), vec3(0.0, 0.0, 1.0)), 0.0, 1.0), 14.0);

    // Slow flow in the flesh: darker and lighter bands drifting upward.
    float flow = noise(q * 4.0 + vec2(0.0, -time * 0.5)) * 0.6 + noise(q * 9.0 - time * 0.3) * 0.4;

    vec3 body = mix(deep.rgb, blood.rgb, diffuse);
    body = mix(body, lit.rgb, gloss * 0.55 + kick * 0.18 * diffuse);
    body *= 0.9 + 0.2 * flow;

    float alpha = clamp(inside + halo * (1.0 - inside), 0.0, 1.0);
    vec3 rgb = mix(blood.rgb, body, inside);
    fragColor = vec4(rgb * alpha, alpha) * qt_Opacity;
}
