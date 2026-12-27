// The noise klang's shaders share. No shader of its own: a shader takes it in with
//
//     #extension GL_GOOGLE_include_directive : enable   (below `#version`)
//     #include "noise.glsl"                             (before the first use)

// A number 0..1 that looks random, the same every time for the same input.
float hash(float n) {
    return fract(sin(n * 127.1) * 43758.5453);
}

float hash(vec2 p) {
    return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453);
}

// Value noise 0..1: the hashes at the four grid corners around `p`, blended smoothly.
float noise(vec2 p) {
    vec2 i = floor(p);
    vec2 f = fract(p);
    vec2 u = f * f * (3.0 - 2.0 * f);
    return mix(mix(hash(i), hash(i + vec2(1.0, 0.0)), u.x),
               mix(hash(i + vec2(0.0, 1.0)), hash(i + vec2(1.0, 1.0)), u.x), u.y);
}
