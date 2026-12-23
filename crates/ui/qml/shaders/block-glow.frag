#version 440
// Lamp light falling on the wall around a window: brightest at the middle, gone at the rim.

layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;

layout(std140, binding = 0) uniform buf {
    mat4 qt_Matrix;
    float qt_Opacity;
    float strength;
    vec4 tone;
};

void main() {
    vec2 p = abs(qt_TexCoord0 - 0.5) * 2.0;
    // A rounded square, as the window that throws it.
    float d = pow(pow(p.x, 3.0) + pow(p.y, 3.0), 1.0 / 3.0);
    float fall = 1.0 - smoothstep(0.35, 1.0, d);
    float alpha = fall * fall * strength;
    fragColor = vec4(tone.rgb * alpha, alpha) * qt_Opacity;
}
