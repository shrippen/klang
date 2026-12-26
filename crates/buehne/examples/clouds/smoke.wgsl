// A dark stage: a spot from above, haze in the room and a smoke that rises through its cone.
fn sky(way: vec3f) -> vec3f { return gradient(way); }

fn cloud(c: u32, at: vec3f) -> Puff {
    let time = frame.own[2].x;
    if c == 0u {
        // The haze of the room, slowly folding: it makes the beam seen.
        let n = tufts((at + vec3f(time * .25, -time * .1, 0.)) * .28);
        let dense = .11 * (.35 + 1.3 * n.x) * soft_box(c, at, .25);
        return Puff(dense, vec3f(.8), vec3f(0.));
    }
    let smoke = plume(c, at, .2 + .12 * frame.sound.x, time * 1.3);
    return Puff(smoke * (4. + 2. * frame.own[2].y), vec3f(.75, .76, .8), vec3f(0.));
}
