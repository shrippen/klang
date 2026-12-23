// Shadow maps: only where things stand, as seen from a light.

struct From { see: mat4x4f }
@group(1) @binding(0) var<uniform> light: From;

@vertex fn throw_(i: In) -> @builtin(position) vec4f {
    let c = put(i);
    return light.see * vec4f(bend(c.at, c), 1.);
}
