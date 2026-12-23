// What the four pictures share. own[0]: the sky overhead, own[1]: at the horizon,
// own[2]: x how far the wind has blown, y how loud of late; own[3..]: the picture's own.
fn bend(at: vec3f, c: Corner) -> vec3f { return at; }
fn sheet(p: Point) -> vec4f { return vec4f(0.); }
fn glance(way: vec3f) -> vec3f { return sky(way); }
fn spark(i: u32) -> Spark { return Spark(vec3f(0.), 0., vec3f(0.)); }
fn surface(p: Point) -> Stuff {
    var colour = p.tint.rgb * p.paint;
    // What does not shine by itself is grainy.
    if p.stuff.y == 0. { colour *= .65 + .7 * noise(p.at * 7.); }
    return Stuff(colour, p.tint.w, p.stuff.x, p.tint.rgb * p.stuff.y, p.normal);
}
fn gradient(way: vec3f) -> vec3f { return mix(frame.own[1].rgb, frame.own[0].rgb, saturate(way.y * 2.5)); }
