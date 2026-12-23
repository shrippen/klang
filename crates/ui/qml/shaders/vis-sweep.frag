#version 440
// Shows its source clockwise from 12 up to the share `until` of the round, fading over `soft`.

layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;

layout(std140, binding = 0) uniform buf {
    mat4 qt_Matrix;
    float qt_Opacity;
    float until;
    float soft;
};

layout(binding = 1) uniform sampler2D source;

void main() {
    vec2 p = qt_TexCoord0 - 0.5;
    float share = fract(atan(p.x, -p.y) / 6.2831853 + 1.0);
    fragColor = texture(source, qt_TexCoord0) * clamp((until - share) / soft, 0.0, 1.0) * qt_Opacity;
}
