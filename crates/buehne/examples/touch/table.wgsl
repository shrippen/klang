// The table of `touch.rs`. Kinds (`stuff.z`): 0 wood, 1 sleeve, 2 die, 3 record.

fn bend(at: vec3f, c: Corner) -> vec3f { return at; }

// The pips of a die on the face that looks along `n`: 1 to 6, opposite faces make 7.
fn pips(raw: vec3f, n: vec3f) -> f32 {
    let a = abs(n);
    var uv = raw.yz;
    var count = select(5u, 2u, n.x > 0.);
    if a.y > max(a.x, a.z) { uv = raw.xz; count = select(6u, 1u, n.y > 0.); }
    if a.z > max(a.x, a.y) { uv = raw.xy; count = select(4u, 3u, n.z > 0.); }
    var near = 1.;
    let g = .24;
    if count % 2u == 1u { near = length(uv); }
    if count >= 2u { near = min(near, min(length(uv - vec2f(g, g)), length(uv + vec2f(g, g)))); }
    if count >= 4u { near = min(near, min(length(uv - vec2f(g, -g)), length(uv + vec2f(g, -g)))); }
    if count == 6u { near = min(near, min(length(uv - vec2f(g, 0.)), length(uv + vec2f(g, 0.)))); }
    return 1. - smoothstep(.075, .095, near);
}

fn surface(p: Point) -> Stuff {
    let kind = p.stuff.z;
    let id = u32(p.stuff.w);
    // Read before any branching: pictures need how their place changes from pixel to pixel.
    let sleeve = picture(id, p.raw.xz + .5);
    let label = picture(id, p.raw.xz * 2.6 + .5);
    var colour = p.tint.rgb * p.paint;
    var rough = p.tint.w;
    var glow = p.tint.rgb * p.stuff.y;
    if kind < .5 {
        let grain = fbm(vec3f(p.at.x * 2.5, p.at.y * 9., p.at.z * 38.));
        colour *= .65 + .8 * grain;
    } else if kind < 1.5 {
        colour = select(vec3f(.03, .03, .035), sleeve.rgb, p.raw.y > .3);
        glow = colour * p.stuff.y + vec3f(.1, .3, .4) * p.stuff.y * f32(max(abs(p.raw.x), abs(p.raw.z)) > .47);
    } else if kind < 2.5 {
        let spot = pips(p.raw, normalize(p.raw * p.raw * p.raw));
        colour = mix(colour, vec3f(.012, .008, .01), spot);
        glow = vec3f(.1, .45, .7) * p.stuff.y * (1. - spot);
    } else {
        let r = length(p.raw.xz);
        let groove = sin(r * 420.) * .5 + .5;
        rough = mix(.14, .4, groove * step(.21, r));
        glow = vec3f(.08, .25, .35) * p.stuff.y * smoothstep(.45, .5, r);
        if r < .19 && p.raw.y > .3 { colour = label.rgb * .9; rough = .6; }
        if r < .012 { colour = vec3f(.01); }
    }
    return Stuff(colour, rough, p.stuff.x, glow, p.normal);
}

fn sheet(p: Point) -> vec4f { return vec4f(0.); }
fn sky(way: vec3f) -> vec3f {
    return mix(vec3f(.02, .012, .016), vec3f(.05, .06, .11), saturate(way.y * 1.5 + .5));
}
fn glance(way: vec3f) -> vec3f { return sky(way) * 2.; }
fn spark(i: u32) -> Spark { return Spark(vec3f(0.), 0., vec3f(0.)); }
