// What the four pictures share. own[0]: the sky overhead, own[1]: at the horizon.
fn bend(at: vec3f, c: Corner) -> vec3f { return at; }
fn sheet(p: Point) -> vec4f { return vec4f(0.); }
fn sky(way: vec3f) -> vec3f { return mix(frame.own[1].rgb, frame.own[0].rgb, saturate(way.y * 2.)); }
fn glance(way: vec3f) -> vec3f { return sky(way); }
fn spark(i: u32) -> Spark { return Spark(vec3f(0.), 0., vec3f(0.)); }
