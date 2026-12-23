#version 440
// One ridge of the mountains: rock below its 56 points, hiding what is behind, and a line on
// it that fades out at both feet. `offset`: where the item's top lies in the picture.

layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;

layout(std140, binding = 0) uniform buf {
    mat4 qt_Matrix;
    float qt_Opacity;
    vec2 size;
    float offset;
    float pictureHeight;
    float leftEdge;
    float wide;
    float foot;
    float tall;
    float line;
    mat4 m0;
    mat4 m1;
    mat4 m2;
    mat4 m3;
    vec4 rock;
    vec4 haze;
    vec4 ink;
};

const float LAST = 55.0;

float pick(mat4 m, int i) {
    return m[i - 4 * (i / 4)][i / 4];
}

// Point `i`: its height 0..1, as QML filled the four matrices.
float point(int i) {
    return i < 16 ? pick(m0, i) : i < 32 ? pick(m1, i - 16) : i < 48 ? pick(m2, i - 32) : pick(m3, i - 48);
}

vec2 at(int i) {
    return vec2(leftEdge + wide * float(i) / LAST, foot - tall * point(i));
}

float segment(vec2 p, vec2 a, vec2 b) {
    vec2 ab = b - a;
    float t = clamp(dot(p - a, ab) / dot(ab, ab), 0.0, 1.0);
    return length(p - a - ab * t);
}

void main() {
    vec2 p = qt_TexCoord0 * size + vec2(0.0, offset);
    float span = wide / LAST;
    int i = int(clamp(floor((p.x - leftEdge) / span), 0.0, LAST - 1.0));
    vec2 a = at(i);
    vec2 b = at(i + 1);
    // Beyond the feet the rock runs down to the picture's edges.
    if (p.x < leftEdge) {
        a = vec2(-2.0, foot);
        b = at(0);
    } else if (p.x > leftEdge + wide) {
        a = at(int(LAST));
        b = vec2(size.x + 2.0, foot);
    }
    float slope = (b.y - a.y) / max(b.x - a.x, 0.001);
    float below = (p.y - (a.y + slope * (p.x - a.x))) / sqrt(1.0 + slope * slope);
    float fill = clamp(below + 0.5, 0.0, 1.0);
    float deep = clamp((p.y - (foot - tall * 0.7)) / (tall * 0.7 + pictureHeight * 0.08), 0.0, 1.0);
    vec4 colour = mix(rock, haze, deep) * fill;

    float near = 1e5;
    for (int k = -1; k <= 1; k++) {
        int j = i + k;
        if (j >= 0 && j < int(LAST)) {
            near = min(near, segment(p, at(j), at(j + 1)));
        }
    }
    float t = clamp((p.x - leftEdge) / wide, 0.0, 1.0);
    float fade = clamp(min(t, 1.0 - t) / 0.16, 0.0, 1.0);
    float cover = clamp(line * 0.5 + 0.5 - near, 0.0, 1.0) * fade;
    colour = ink * cover + colour * (1.0 - ink.a * cover);
    fragColor = colour * qt_Opacity;
}
