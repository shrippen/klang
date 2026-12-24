// What the four lands share. `own[0]`: the clock of the music, metres the gusts have run,
// bass, highs. `own[1]`: beat, swell, mids, beats counted.

fn bend(at: vec3f, c: Corner) -> vec3f { return at; }
fn surface(p: Point) -> Stuff {
    let glow = p.tint.rgb * p.stuff.y * (.95 + .1 * frame.own[1].x);
    return Stuff(p.tint.rgb * select(1., .2, p.stuff.y > 0.), p.tint.w, p.stuff.x, glow, p.normal);
}
fn sheet(p: Point) -> vec4f { return vec4f(0.); }

fn gale(way: vec2f, strength: f32) -> Gale {
    let gust = strength * (.35 + .65 * frame.own[0].z);
    return Gale(normalize(way), frame.own[0].y, gust, .25 + .75 * frame.own[0].w, frame.own[0].x);
}

// Soft clouds high up, drifting with the gusts: 0..1 where `way` looks.
fn drifting(way: vec3f, cover: f32) -> f32 {
    let at = way.xz / (max(way.y, 0.) + .12);
    let p = vec3f(at * 1.3 + vec2f(frame.own[0].y * .004, 0.), 0.);
    let n = fbm(p) + .35 * fbm(p * 3.1) - .17;
    return smoothstep(cover, cover + .28, n) * smoothstep(.0, .12, way.y);
}
