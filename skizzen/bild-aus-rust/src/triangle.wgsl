struct Corner {
    @builtin(position) at: vec4f,
    @location(0) colour: vec3f,
}

@vertex
fn corner(@builtin(vertex_index) i: u32) -> Corner {
    let is = vec3f(vec3u(i) == vec3u(0u, 1u, 2u)); // e.g. (0, 1, 0) for corner 1
    let at = is.x * vec2f(0.0, 0.7) + is.y * vec2f(-0.7, -0.6) + is.z * vec2f(0.7, -0.6);
    return Corner(vec4f(at, 0.0, 1.0), is);
}

@fragment
fn colour(c: Corner) -> @location(0) vec4f {
    return vec4f(c.colour, 1.0);
}
