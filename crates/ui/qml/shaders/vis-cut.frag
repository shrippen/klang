#version 440
// The cover's cut shape: top right and bottom left corners off, the edges smooth.

layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;

layout(std140, binding = 0) uniform buf {
    mat4 qt_Matrix;
    float qt_Opacity;
    vec2 size;
    float cut;
};

layout(binding = 1) uniform sampler2D source;

void main() {
    vec2 p = qt_TexCoord0 * size;
    float topRight = (p.x - p.y - (size.x - cut)) * 0.7071;
    float bottomLeft = (p.y - p.x - (size.y - cut)) * 0.7071;
    float inside = clamp(0.5 - max(topRight, bottomLeft), 0.0, 1.0);
    fragColor = texture(source, qt_TexCoord0) * inside * qt_Opacity;
}
