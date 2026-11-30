#version 440
// A log lying in the fire, seen from the side: bark with grain, a cut end with growth rings,
// cracks that glow with the fire's heat, charring that spreads as the fuel goes down.
// `glow` (0..1) how hot it burns, `charred` (0..1) how much is burnt, `aspect` length per
// thickness. Premultiplied; colours opaque.

layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;

layout(std140, binding = 0) uniform buf {
    mat4 qt_Matrix;
    float qt_Opacity;
    float time;
    float aspect;
    float glow;
    float charred;
    float seed;
    vec4 bark;
    vec4 coal;
    vec4 ember;
};

float hash(vec2 p) {
    return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453);
}

float noise(vec2 p) {
    vec2 i = floor(p);
    vec2 f = fract(p);
    vec2 u = f * f * (3.0 - 2.0 * f);
    return mix(mix(hash(i), hash(i + vec2(1.0, 0.0)), u.x),
               mix(hash(i + vec2(0.0, 1.0)), hash(i + vec2(1.0, 1.0)), u.x), u.y);
}

void main() {
    vec2 uv = qt_TexCoord0;
    vec2 p = vec2(uv.x * aspect, uv.y); // x in thicknesses, y 0..1 across
    float r = 0.5;

    // Capsule: rounded ends one radius long.
    vec2 c = vec2(clamp(p.x, r, aspect - r), 0.5);
    float d = length(p - c) - r;
    float alpha = smoothstep(0.02, -0.02, d);
    if (alpha <= 0.0) {
        discard;
    }

    // Bark: long grain with ridges, lit from above.
    vec2 g = vec2(p.x * 1.6 + seed * 9.0, p.y * 14.0);
    float grain = noise(g) * 0.6 + noise(g * 2.3 + 4.0) * 0.4;
    float bulge = 1.0 - pow(abs(p.y - 0.5) * 2.0, 2.0);
    vec3 col = bark.rgb * (0.55 + 0.7 * grain) * (0.45 + 0.7 * bulge) * (1.0 - 0.3 * smoothstep(0.55, 1.0, p.y));

    // Glowing cracks: thin ridges of the noise field, pulsing a little.
    float crackField = abs(noise(vec2(p.x * 2.2 + seed * 5.0, p.y * 7.0)) - 0.5);
    float crack = smoothstep(0.045, 0.0, crackField);
    float pulse = 0.7 + 0.3 * sin(time * 2.3 + p.x * 3.0 + seed);
    float heatAt = glow * pulse * (0.4 + 0.6 * bulge);
    col += ember.rgb * crack * heatAt * 1.5;
    col = mix(col, coal.rgb * (0.5 + 0.5 * heatAt), clamp(0.12 * glow, 0.0, 1.0));

    // Charring: black blotches that take over from the ends as the fuel goes.
    float edge = max(0.0, 1.0 - abs(p.x - aspect * 0.5) / (aspect * 0.5));
    float burnt = smoothstep(0.5, 0.0, noise(vec2(p.x * 3.0, p.y * 5.0) + 7.0) + edge * 0.7 - charred * 1.4);
    col = mix(col, vec3(0.03, 0.02, 0.015) + ember.rgb * crack * heatAt * 0.5, burnt * charred);

    // The cut end on the right: pale wood with growth rings.
    float endX = (p.x - (aspect - r)) / r;
    if (endX > 0.0) {
        vec2 e = vec2(endX * 0.55, (p.y - 0.5) * 2.0);
        float ring = 0.5 + 0.5 * sin(length(e * vec2(1.0, 1.0)) * 28.0 + noise(e * 5.0) * 2.0);
        vec3 wood = mix(vec3(0.55, 0.38, 0.22), vec3(0.32, 0.2, 0.11), ring);
        wood = mix(wood, vec3(0.05, 0.03, 0.02), charred * 0.8);
        wood += ember.rgb * 0.5 * glow * smoothstep(0.7, 1.0, ring) * (1.0 - charred);
        col = mix(col, wood, smoothstep(0.0, 0.25, endX) * 0.9);
    }

    fragColor = vec4(col * alpha, alpha) * qt_Opacity;
}
