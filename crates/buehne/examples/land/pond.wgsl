// The garden's still pond: a ring on every beat.
fn liquid(w: u32) -> Liquid {
    var l = Liquid();
    l.rings[0] = vec4f(2.2, -9.2, fract(frame.own[1].w) * .9, .006 * frame.own[0].z);
    l.rings[1] = vec4f(3.7, -10.1, fract(frame.own[1].w * .5 + .5) * 1.8, .004 * frame.own[0].w);
    l.ripple = vec2f(.03 + .03 * frame.own[1].z, frame.own[0].x * .1);
    l.absorb = vec3f(1.6, .9, .8);
    l.murk = vec3f(.002, .006, .008);
    return l;
}
fn water_shows(w: u32, at: vec3f) -> f32 { return 1.; }
fn foam(w: u32, at: vec3f, deep: f32) -> f32 { return 0.; }
