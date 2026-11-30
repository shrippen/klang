#version 440
// The moving part of a fire seen from the front: flames licking up from a bed of coals, sparks
// rising, a faint mirror on the floor. Premultiplied, transparent around it; the wide glow is
// feuer-glow.frag at full resolution, so this pass can run small. `heat` (0..1) is the size of the fire
// (0 = no flames), `ember` (0..1) a glowing bed of coals that stays when the flames are gone,
// `level`/`low` the music's loudness and bass, `beat` (1 -> 0) a kick of the last beat.
// `base` is the floor line in 0..1 from the top. Colours come opaque.

layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;

layout(std140, binding = 0) uniform buf {
    mat4 qt_Matrix;
    float qt_Opacity;
    float time;
    float aspect;
    float base;
    float heat;
    float ember;
    float level;
    float low;
    float beat;
    vec4 red;
    vec4 orange;
    vec4 yellow;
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

float fbm(vec2 p) {
    float sum = 0.0;
    float amp = 0.5;
    for (int i = 0; i < 4; i++) {
        sum += amp * noise(p);
        p = p * 2.03 + vec2(1.7, 9.2);
        amp *= 0.5;
    }
    return sum;
}

// Flame colour by intensity: red edge, orange body, yellow-white heart.
vec3 flameColour(float i) {
    vec3 c = mix(red.rgb, orange.rgb, smoothstep(0.1, 0.5, i));
    c = mix(c, yellow.rgb, smoothstep(0.45, 0.85, i));
    return mix(c, vec3(1.0, 0.95, 0.8), smoothstep(0.85, 1.0, i));
}

// Sparks: three layers of dots rising and drifting, thinning out with height.
float sparks(vec2 p, float reach, float amount) {
    float sum = 0.0;
    for (int l = 0; l < 3; l++) {
        float fl = float(l);
        float scale = 7.0 + fl * 5.0;
        vec2 g = vec2(p.x * scale + sin(p.y * 6.0 + time + fl) * 0.5,
                      p.y * scale - time * (1.2 + fl * 0.5 + level * 1.5));
        vec2 cell = floor(g);
        vec2 f = fract(g) - 0.5;
        float h = hash(cell + fl * 17.0);
        vec2 jitter = vec2(hash(cell + 3.0), hash(cell + 7.0)) - 0.5;
        float spot = smoothstep(0.06, 0.0, length(f - jitter * 0.6));
        float alive = step(h, amount) * smoothstep(reach, 0.0, p.y) * step(0.0, p.y);
        float flicker = 0.6 + 0.4 * sin(time * 9.0 + h * 40.0);
        sum += spot * alive * flicker;
    }
    return sum;
}

void main() {
    vec2 uv = qt_TexCoord0;
    vec2 p = vec2((uv.x - 0.5) * aspect, base - uv.y);

    float breathe = 0.85 + 0.35 * level + 0.25 * low + 0.2 * beat;
    float size = 0.06 + 0.5 * heat * breathe;
    float width = 0.06 + 0.1 * heat;
    float flicker = 0.9 + 0.1 * noise(vec2(time * 6.0, 1.0));

    vec3 add = vec3(0.0);
    vec3 col = vec3(0.0);
    float cover = 0.0;

    // The floor keeps a faint reflection of the fire.
    if (p.y < 0.0) {
        float depth = clamp(-p.y * 4.0, 0.0, 1.0);
        float mirror = exp(-p.x * p.x / (width * width * 3.0)) * exp(-depth * 3.0);
        add += orange.rgb * mirror * heat * 0.25 * (0.7 + 0.5 * noise(vec2(p.x * 30.0, time * 3.0)));
    }

    // Flames: noise rising through a tapering column, torn at the tips.
    if (heat > 0.001 && p.y > -0.02) {
        vec2 q = vec2(p.x / width, max(p.y, 0.0) / size);
        float sway = (fbm(vec2(q.y * 2.0 - time * 0.5, 4.0)) - 0.5) * 0.9 * q.y;
        float n = fbm(vec2((q.x + sway) * 1.7, q.y * 1.5 - time * (1.5 + level)));
        float column = max(0.0, 1.0 - abs(q.x + sway * 0.5) * (0.55 + 0.9 * q.y));
        float fade = max(0.0, 1.0 - q.y);
        float body = column * fade + (n - 0.5) * 0.95 * (0.3 + q.y) * step(q.y, 1.2) * smoothstep(1.7, 0.4, abs(q.x));
        float i = smoothstep(0.12, 0.85, body);
        float fill = smoothstep(0.0, 0.25, body);
        cover = fill * 0.92;
        col = flameColour(i * flicker) * cover;
        add += yellow.rgb * pow(i, 4.0) * 0.35;
    }

    // Coals: a glowing bed whose cells breathe with the music.
    float bed = smoothstep(0.1 + width, 0.0, abs(p.x)) * smoothstep(0.04, 0.0, abs(p.y + 0.002));
    float cells = noise(vec2(p.x * 55.0, p.y * 110.0) + floor(time * 0.5));
    float pulse = 0.55 + 0.45 * sin(time * 1.7 + cells * 12.0) * (0.5 + level * 2.0);
    float coal = bed * smoothstep(0.35, 0.8, cells) * pulse * (ember * 0.9 + heat * 0.6);
    add += mix(red.rgb, orange.rgb, cells) * coal * 1.3;

    // Sparks fly while it burns; embers drift up lazily without flames.
    float amount = 0.02 + 0.1 * heat * (0.5 + level) + 0.05 * ember + 0.08 * beat * heat;
    float sp = sparks(p, 0.15 + 0.6 * heat + 0.2 * ember, amount);
    add += mix(orange.rgb, yellow.rgb, 0.5) * sp * 1.4;

    fragColor = vec4(col + add, cover) * qt_Opacity;
}
