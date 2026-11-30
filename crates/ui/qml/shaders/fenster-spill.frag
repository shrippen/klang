#version 440
// Light of a lit window on the wet street: a warm pool in front of the house and a
// rippling reflection of the window under it. Added to what is behind (alpha 0). `spot` is
// where the window stands across the item (0..1), `shine` the brightness. The item starts
// at the road's top edge.

layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;

layout(std140, binding = 0) uniform buf {
    mat4 qt_Matrix;
    float qt_Opacity;
    float time;
    float spot;
    float shine;
    float kick;
    float aspect; // item width in item heights
    vec4 glow;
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
    float dx = (uv.x - spot) * aspect;

    float pool = exp(-dx * dx * 0.9) * exp(-uv.y * 3.5);

    // The reflection wobbles sideways more the further down it runs.
    float rip = sin(uv.y * 90.0 - time * 3.0) * 0.03 * uv.y + (noise(vec2(uv.y * 20.0, time)) - 0.5) * 0.04 * uv.y;
    float rx = dx + rip * aspect;
    float streak = exp(-rx * rx * 14.0) * exp(-uv.y * 2.8) * (0.55 + 0.45 * noise(vec2(uv.y * 40.0 - time * 1.5, 3.0)));

    float k = shine * (0.7 + 0.5 * kick);
    vec3 c = glow.rgb * (pool * 0.28 + streak * 0.7) * k;
    fragColor = vec4(c, 0.0) * qt_Opacity;
}
