#version 440
// A round glow in three colours: `inner` up to radius `from`, `middle` halfway, `outer` from
// radius `to` on. Colours come premultiplied; dithered, so the soft steps do not band.

layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;

layout(std140, binding = 0) uniform buf {
    mat4 qt_Matrix;
    float qt_Opacity;
    vec2 size;
    vec2 centre;
    float from;
    float to;
    vec4 inner;
    vec4 middle;
    vec4 outer;
};

void main() {
    float t = clamp((length(qt_TexCoord0 * size - centre) - from) / (to - from), 0.0, 1.0);
    vec4 colour = t < 0.5 ? mix(inner, middle, t * 2.0) : mix(middle, outer, t * 2.0 - 1.0);
    float noise = fract(52.98 * fract(dot(gl_FragCoord.xy, vec2(0.0671, 0.0058))));
    fragColor = (colour + colour.a * vec4(vec3((noise - 0.5) / 255.0), 0.0)) * qt_Opacity;
}
