// What the four pictures share. own[0]: the sky overhead, own[1]: at the horizon; own[2]: x
// the clock that stands in a pause, y how loud of late, z the bass, w the highs; own[4..8]:
// rings on the water (x, z, age, height).
fn sheet(p: Point) -> vec4f {
    let v = normalize(frame.at - p.at);
    let n = normalize(p.normal);
    let edge = pow(1. - saturate(abs(dot(n, v))), 3.);
    let cover = .28 + .5 * edge;
    let shine_ = glance(reflect(-v, n)) * (.3 + edge) + p.tint.rgb * p.stuff.y;
    return vec4f(shine_ * cover + p.tint.rgb * .06, cover);
}
fn glance(way: vec3f) -> vec3f { return sky(way); }
fn surface(p: Point) -> Stuff {
    var colour = p.tint.rgb * p.paint;
    // What does not shine by itself is grainy.
    if p.stuff.y == 0. { colour *= .7 + .6 * fbm(p.at * 3.1); }
    return Stuff(colour, p.tint.w, p.stuff.x, p.tint.rgb * p.stuff.y, p.normal);
}
fn gradient(way: vec3f) -> vec3f {
    return mix(frame.own[1].rgb, frame.own[0].rgb, pow(saturate(way.y * 1.8), .7));
}
fn clock() -> f32 { return frame.own[2].x; }
// A swell of length `long` (m) and height `high`, running towards `to`.
fn roll(to: vec2f, long: f32, high: f32) -> vec4f {
    let k = 2. * PI / long;
    return vec4f(normalize(to) * k, high, -sqrt(9.81 * k) * clock() * .7);
}
fn rings() -> array<vec4f, 4> {
    return array<vec4f, 4>(frame.own[4], frame.own[5], frame.own[6], frame.own[7]);
}
