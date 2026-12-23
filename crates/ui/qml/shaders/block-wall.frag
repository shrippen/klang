#version 440
// The house's brick: black-brown courses with mortar, each brick its own shade, soot towards
// the corners. `course` is where this storey begins, so that the courses run through the house;
// `night` 0..1 cools and darkens it.

layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;

layout(std140, binding = 0) uniform buf {
    mat4 qt_Matrix;
    float qt_Opacity;
    vec2 pixels;
    float course;
    float night;
    float unit;
};

float hash(vec2 p) {
    return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453);
}

void main() {
    vec2 px = qt_TexCoord0 * pixels;
    vec2 size = vec2(22.0, 10.0) * unit;
    float row = floor((px.y + course) / size.y);
    float along = px.x / size.x + 0.5 * mod(row, 2.0);
    vec2 in_ = vec2(fract(along) * size.x, mod(px.y + course, size.y));

    float shade = hash(vec2(floor(along), row));
    vec3 brick = mix(vec3(0.27, 0.14, 0.10), vec3(0.42, 0.23, 0.15), shade);
    brick = mix(brick, vec3(0.17, 0.11, 0.10), step(0.86, hash(vec2(row, floor(along)))));
    brick *= 0.94 + 0.12 * hash(floor(px / (2.0 * unit)));
    float mortar = max(step(in_.x, 1.2 * unit), step(in_.y, 1.2 * unit));
    vec3 col = mix(brick, vec3(0.16, 0.11, 0.09), mortar);

    // Corners in shadow: the front stands out from the sky.
    float corner = min(px.x, pixels.x - px.x);
    col *= 0.62 + 0.38 * smoothstep(0.0, 34.0 * unit, corner);
    // Under each ledge a shadow.
    col *= 0.72 + 0.28 * smoothstep(0.0, 14.0 * unit, px.y);
    col = mix(col, col * vec3(0.46, 0.45, 0.70), night);

    fragColor = vec4(col, 1.0) * qt_Opacity;
}
