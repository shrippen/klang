#version 440
// The light under the record: a warm pool in the cover's colour that swells with the
// music, and a ring that leaves it on every beat (`beat` falls from 1 to 0).
// `centre` is where the pool sits (0..1 of the item). Premultiplied, transparent at the edge.

layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;

layout(std140, binding = 0) uniform buf {
    mat4 qt_Matrix;
    float qt_Opacity;
    float level;
    float beat;
    float strength;
    float aspect;
    vec2 centre;
    vec4 tone;
};

void main() {
    vec2 d = (qt_TexCoord0 - centre) * vec2(aspect, 1.0);
    float r = length(d);
    float pool = exp(-r * r * 14.0) * (1.0 - smoothstep(0.25, 0.48, r)) * (0.22 + 0.3 * level) * strength;
    float ringR = 0.2 + (1.0 - beat) * 0.22;
    float ring = (1.0 - smoothstep(0.0, 0.025, abs(r - ringR))) * beat * 0.22 * strength * (1.0 - smoothstep(0.3, 0.48, r));
    float a = clamp(pool + ring, 0.0, 1.0);
    fragColor = vec4(tone.rgb * a, a) * qt_Opacity;
}
