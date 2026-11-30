#version 440
// A glossy print over the cover: paper grain, a soft vignette and a diagonal sheen that
// glides across while the record plays (`time` stands still otherwise). Transparent
// except for those; premultiplied.

layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;

layout(std140, binding = 0) uniform buf {
    mat4 qt_Matrix;
    float qt_Opacity;
    float time;
    float shine;
    vec2 size;
};

float hash(vec2 p) {
    return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453);
}

void main() {
    vec2 uv = qt_TexCoord0;
    vec2 px = uv * size;

    float grain = hash(floor(px)) - 0.5;
    vec2 c = uv - 0.5;
    float vignette = smoothstep(0.35, 0.8, length(c));

    float along = uv.x * 0.8 + uv.y * 0.6;
    float sweep = fract(time * 0.12) * 2.2 - 0.6;
    float band = smoothstep(0.14, 0.0, abs(along - sweep));
    float sheen = band * shine;

    float dark = vignette * 0.22 + max(0.0, -grain) * 0.07;
    float lightA = sheen * 0.22 + max(0.0, grain) * 0.06;
    vec4 shade = vec4(0.0, 0.0, 0.0, dark);
    vec4 gloss = vec4(vec3(lightA), lightA);
    fragColor = (gloss + shade * (1.0 - lightA)) * qt_Opacity;
}
