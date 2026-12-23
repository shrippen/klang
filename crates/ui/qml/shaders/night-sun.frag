#version 440
// The low sun over the night city: a halo that grows with the sound, and a disc with slits,
// wider towards the bottom.

layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;

layout(std140, binding = 0) uniform buf {
    mat4 qt_Matrix;
    float qt_Opacity;
    vec2 size;
    vec2 centre;
    float radius;
    vec4 halo;
    vec4 upper;
    vec4 middle;
    vec4 lower;
};

const float STRIPS = 18.0;

void main() {
    vec2 p = qt_TexCoord0 * size;
    float d = length(p - centre);
    vec4 colour = halo * clamp(1.0 - (d - radius * 0.6) / (radius * 1.8), 0.0, 1.0);

    float disc = clamp(radius - d + 0.5, 0.0, 1.0);
    float strip = 2.0 * radius / STRIPS;
    float at = (p.y - (centre.y - radius)) / strip;
    float i = floor(at);
    // Slits from the middle down, wider each.
    float gap = i > STRIPS * 0.4 ? 0.1 + (i - STRIPS * 0.4) / STRIPS : 0.0;
    disc *= gap > 0.0 ? clamp((fract(at) - gap) * strip + 0.5, 0.0, 1.0) : 1.0;

    float t = clamp((p.y - (centre.y - radius)) / (2.0 * radius), 0.0, 1.0);
    vec4 sun = t < 0.55 ? mix(upper, middle, t / 0.55) : mix(middle, lower, (t - 0.55) / 0.45);
    colour = sun * disc + colour * (1.0 - sun.a * disc);
    fragColor = colour * qt_Opacity;
}
