#version 440
// One band of the core sample: rock in the colour of its album. Bedding lines that wander,
// grains, pebbles and light specks of fossils; dark at the rim so the band reads as a
// piece of a cylinder. `glow` (0..1) lights a band that is heard: a slow sheen travels
// down it and its specks wake up. `hover` brightens it. Colours come opaque.

layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;

layout(std140, binding = 0) uniform buf {
    mat4 qt_Matrix;
    float qt_Opacity;
    float time;
    float tilt;
    float seed;
    float grit;
    float glow;
    float hover;
    vec2 size;
    vec4 rock;
    vec4 dark;
    vec4 light;
};

const float BED_SPACING = 7.0;
const float GRAIN_CELL = 2.0;
const float PEBBLE_CELL = 26.0;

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
    vec2 px = qt_TexCoord0 * size;
    vec2 q = px + vec2(seed * 97.0, seed * 53.0);

    // Bedding: near-horizontal lines, tilted per album and warped by slow noise.
    float c = cos(tilt);
    float s = sin(tilt);
    float across = -s * q.x + c * q.y;
    float along = c * q.x + s * q.y;
    float warp = 5.0 * noise(vec2(along * 0.025, across * 0.05)) + 2.0 * noise(vec2(along * 0.09, across * 0.2));
    float bed = (across + warp) / BED_SPACING;
    float bedId = floor(bed);
    float edge = abs(fract(bed) - 0.5) * 2.0;
    float thick = 0.45 + 0.5 * hash(vec2(bedId, seed));
    float lines = smoothstep(thick, 1.0, edge) * (0.5 + 0.5 * hash(vec2(bedId + 7.0, seed)));

    // Each bed has its own tone, so the stack reads even without the lines.
    float tone = 0.9 + 0.2 * hash(vec2(bedId + 31.0, seed));
    vec3 rgb = rock.rgb * tone;
    rgb = mix(rgb, dark.rgb, lines * 0.38 * grit);

    // Grains: fine noise at pixel scale.
    float grain = hash(floor(px / GRAIN_CELL) + seed * 13.0) - 0.5;
    rgb += grain * 0.09 * grit;

    // Pebbles and fossil specks on a loose grid.
    vec2 cell = floor(px / PEBBLE_CELL);
    vec2 local = fract(px / PEBBLE_CELL) - 0.5;
    float h = hash(cell + seed * 7.0);
    vec2 at = vec2(hash(cell + 3.0), hash(cell + 9.0)) * 0.4 - 0.2;
    float radius = 0.06 + 0.12 * hash(cell + 5.0);
    float blob = smoothstep(radius, radius * 0.6, length((local - at) * vec2(1.0, 1.7)));
    float pebble = step(0.78, h) * blob * grit;
    float fossil = step(0.93, h) * blob * grit;
    rgb = mix(rgb, dark.rgb, pebble * 0.35);
    rgb = mix(rgb, light.rgb, fossil * (0.45 + 0.5 * glow * (0.5 + 0.5 * sin(time * 3.0 + h * 30.0))));

    // Rim: darker toward the edges of the band, so the core looks rounded.
    vec2 e = min(px, size - px);
    float rim = smoothstep(0.0, 10.0, min(e.x, e.y * 0.6));
    rgb *= 0.78 + 0.22 * rim;

    // Heard: a sheen sweeps down the band, and the whole band warms.
    float sweep = fract(time * 0.35);
    float sheen = smoothstep(0.16, 0.0, abs(px.y / max(size.y, 1.0) - sweep));
    rgb += light.rgb * glow * (0.16 + 0.35 * sheen);
    rgb += light.rgb * hover * 0.14;

    fragColor = vec4(clamp(rgb, 0.0, 1.0), 1.0) * qt_Opacity;
}
