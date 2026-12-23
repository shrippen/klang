#version 440
// One house of the night city: wall, the evening sun on its cut roof, and windows that come
// on one by one as the sound grows. `pad` pixels of air lie above and beside the house.

layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;

layout(std140, binding = 0) uniform buf {
    mat4 qt_Matrix;
    float qt_Opacity;
    vec2 size;
    float pad;
    float cutLeft;
    float cutRight;
    float line;
    float across;
    float rowStep;
    float seed;
    float glow;
    vec4 roofWall;
    vec4 footWall;
    vec4 roof;
    vec4 warm;
    vec4 amber;
    vec4 cool;
};

float hash(float n) {
    float p = fract(n * 0.1031);
    p *= p + 33.33;
    p *= p + p;
    return fract(p);
}

float segment(vec2 p, vec2 a, vec2 b) {
    vec2 ab = b - a;
    float t = clamp(dot(p - a, ab) / max(dot(ab, ab), 0.001), 0.0, 1.0);
    return length(p - a - ab * t);
}

// How much of a pixel at `p` lies between `from` and `to`.
float span(float p, float from, float to) {
    return clamp(p - from + 0.5, 0.0, 1.0) * clamp(to - p + 0.5, 0.0, 1.0);
}

void main() {
    vec2 p = qt_TexCoord0 * size - vec2(pad);
    float width = size.x - 2.0 * pad;
    float tall = size.y - pad;

    float inside = clamp(p.x + 0.5, 0.0, 1.0) * clamp(width - p.x + 0.5, 0.0, 1.0)
        * clamp(p.y + 0.5, 0.0, 1.0);
    if (cutLeft > 0.0) {
        inside *= clamp((p.x + p.y - cutLeft) * 0.7071 + 0.5, 0.0, 1.0);
    }
    if (cutRight > 0.0) {
        inside *= clamp((width - p.x + p.y - cutRight) * 0.7071 + 0.5, 0.0, 1.0);
    }
    vec4 colour = mix(roofWall, footWall, clamp(p.y / max(tall, 1.0), 0.0, 1.0)) * inside;

    float edge = min(min(segment(p, vec2(0.0, cutLeft), vec2(cutLeft, 0.0)),
                         segment(p, vec2(cutLeft, 0.0), vec2(width - cutRight, 0.0))),
                     segment(p, vec2(width - cutRight, 0.0), vec2(width, cutRight)));
    float lit = clamp(line * 0.5 + 0.5 - edge, 0.0, 1.0);
    colour = roof * lit + colour * (1.0 - roof.a * lit);

    float cell = width / (across + 0.5);
    float first = max(cutLeft, cutRight) + rowStep * 0.3;
    float row = floor((p.y - first) / rowStep);
    float k = floor(p.x / cell - 0.35);
    float y = first + row * rowStep;
    if (row >= 0.0 && k >= 0.0 && k < across && y < tall - rowStep) {
        float n = seed * 997.0 + row * 13.0 + k;
        // Each window has its own threshold and comes on softly.
        float on = clamp((0.1 + 0.8 * glow - hash(n)) * 7.0, 0.0, 1.0);
        float x = cell * (k + 0.35);
        float cover = span(p.x, x, x + cell * 0.55) * span(p.y, y, y + rowStep * 0.52);
        float kind = hash(n + 5.0);
        vec4 light = kind < 0.68 ? warm : kind < 0.94 ? amber : cool;
        float a = on * cover * (0.65 + 0.35 * hash(n + 9.0));
        colour = light * a + colour * (1.0 - light.a * a);
    }
    fragColor = colour * qt_Opacity;
}
