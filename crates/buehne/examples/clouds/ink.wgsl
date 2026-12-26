// Ink dropped into clear water before a bright wall: each few beats a drop, which sinks,
// unfolds into threads and pales. own[3..7]: xyz where each drop is, w its age in seconds.
const DROPS = 4u;

fn sky(way: vec3f) -> vec3f { return vec3f(.8, .84, .86); }

fn cloud(c: u32, at: vec3f) -> Puff {
    let inks = array<vec3f, 4>(
        vec3f(.004, .02, .22), vec3f(.4, .006, .02), vec3f(.002, .06, .07), vec3f(.07, .004, .16));
    var dense = 0.;
    var tint = vec3f(0.);
    for (var k = 0u; k < DROPS; k++) {
        let drop = frame.own[3u + k];
        let age = drop.w;
        if age <= 0. { continue; }
        let grown = .07 + .24 * sqrt(age) * (1. + .2 * frame.sound.y);
        var p = at - drop.xyz;
        // It draws a tail behind it as it sinks.
        p.y *= mix(1., .55, saturate(p.y * 3.));
        let much = threads(p, grown, frame.own[2].x + f32(k) * 3.7) / (1. + .05 * age * age)
            * smoothstep(0., .25, age) * smoothstep(9., 6., age);
        dense += much;
        tint += inks[u32(drop.x * 17. + 40.) % 4u] * much;
    }
    let colour = tint / max(dense, 1e-4);
    dense *= 26. * soft_box(c, at, .08);
    // Ink is seen by what comes through it: it glows in its own dark colour.
    return Puff(dense, vec3f(0.), colour * dense * 1.1);
}
