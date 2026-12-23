#version 440
// The evening behind the mountains: sky, the sun's halo and the sun on the horizon.

layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;

layout(std140, binding = 0) uniform buf {
    mat4 qt_Matrix;
    float qt_Opacity;
    vec2 size;
    float horizon;
    float level;
    vec4 ground;
    vec4 high;
    vec4 glowing;
    vec4 accent;
    vec4 strong;
    vec4 warm;
};

void main() {
    vec2 p = qt_TexCoord0 * size;
    float t = qt_TexCoord0.y;
    vec4 colour = t < horizon * 0.55 ? mix(ground, high, t / (horizon * 0.55))
        : t < horizon ? mix(high, glowing, (t - horizon * 0.55) / (horizon * 0.45))
        : mix(glowing, ground, (t - horizon) / (1.0 - horizon));

    float r = size.x * 0.15;
    vec2 at = vec2(size.x * 0.5, size.y * horizon);
    float halo = (0.45 + 0.25 * level) * clamp(1.0 - (length(p - at) - r * 0.5) / (r * 2.7), 0.0, 1.0);
    colour = accent * halo + colour * (1.0 - halo);

    float s = clamp((p.y - (at.y - r)) / (2.0 * r), 0.0, 1.0);
    vec4 sun = s < 0.4 ? mix(strong, accent, s / 0.4) : mix(accent, warm, (s - 0.4) / 0.6);
    float disc = clamp(r - length(p - at + vec2(0.0, r * 0.35)) + 0.5, 0.0, 1.0);
    colour = sun * disc + colour * (1.0 - disc);
    // Dithered: the dark sky must not band.
    float noise = fract(52.98 * fract(dot(gl_FragCoord.xy, vec2(0.0671, 0.0058))));
    fragColor = (colour + vec4(vec3((noise - 0.5) / 255.0), 0.0)) * qt_Opacity;
}
