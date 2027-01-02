// The passes that draw the scene. Alpha carries the distance to the eye. A scene's own code
// comes after this and has:
//
//   fn bend(at: vec3f, c: Corner) -> vec3f     where a corner stands in the end
//   fn surface(p: Point) -> Stuff              what a solid thing is made of there
//   fn sheet(p: Point) -> vec4f                a thing seen through; colour times cover, cover
//   fn sky(way: vec3f) -> vec3f                behind everything
//   fn glance(way: vec3f) -> vec3f             the same, quick and blurred: for reflections
//   fn spark(i: u32) -> Spark                  the i-th spark, flake or grain of dust

struct Corner {
    at: vec3f, normal: vec3f, uv: vec2f, hub: vec3f, paint: vec3f,
    tint: vec4f, stuff: vec4f, home: vec4f,
    // The mesh corner before it was put into the scene.
    raw: vec3f,
}

struct Point {
    @builtin(position) screen: vec4f,
    @location(0) at: vec3f,
    @location(1) normal: vec3f,
    @location(2) uv: vec2f,
    @location(3) raw: vec3f,
    @location(4) paint: vec3f,
    @location(5) @interpolate(flat) tint: vec4f,
    @location(6) @interpolate(flat) stuff: vec4f,
    @location(7) @interpolate(flat) home: vec4f,
    // How open it lies (`Corner::open`).
    @location(8) open: f32,
}

struct Stuff { colour: vec3f, rough: f32, metal: f32, glow: vec3f, normal: vec3f }
struct Spark { at: vec3f, size: f32, colour: vec3f }

fn shine(s: Stuff, n: vec3f, v: vec3f, l: vec3f) -> vec3f {
    let nl = saturate(dot(n, l));
    if nl <= 0. { return vec3f(0.); }
    let h = normalize(v + l);
    let nv = max(dot(n, v), 1e-3);
    let nh = saturate(dot(n, h));
    let a = max(s.rough * s.rough, .002);
    let a2 = a * a;
    let d = nh * nh * (a2 - 1.) + 1.;
    let k = (s.rough + 1.) * (s.rough + 1.) / 8.;
    let g = 1. / ((nl * (1. - k) + k) * (nv * (1. - k) + k) * 4.);
    let f0 = mix(vec3f(.04), s.colour, s.metal);
    let f = f0 + (1. - f0) * pow(1. - saturate(dot(v, h)), 5.);
    return (s.colour * (1. - s.metal) * (1. - f) / PI + f * min(a2 / (PI * d * d), 60.) * g) * nl;
}

// Metres that one pixel covers at `at`.
fn pixel(at: vec3f) -> f32 {
    let tall = length(vec3f(frame.see[0].y, frame.see[1].y, frame.see[2].y));
    return distance(at, frame.at) * 2. * frame.size.w / tall;
}

// Unevenness finer than the pixels can follow glitters as the eye moves. There the normal
// goes back to the thing's own, and what it spanned is taken as roughness instead. Only
// where the card is fine.
fn steadied(stuff: Stuff, own: vec3f) -> Stuff {
    var s = stuff;
    if frame.airsteps == 0u { return s; }
    let n = normalize(s.normal);
    let dx = dpdx(n);
    let dy = dpdy(n);
    let spread = (dot(dx, dx) + dot(dy, dy)) * .5;
    let smooth_to = normalize(own) * select(-1., 1., dot(own, n) >= 0.);
    s.normal = normalize(mix(n, smooth_to, saturate(spread * 4. - .1)) + vec3f(1e-6));
    s.rough = sqrt(saturate(s.rough * s.rough + min(spread, .2)));
    return s;
}

fn lighted(stuff: Stuff, p: Point) -> vec3f {
    let s = steadied(stuff, p.normal);
    let v = normalize(frame.at - p.at);
    let n = normalize(s.normal);
    let turn = dither(p.screen.xy);
    var sum = s.glow;
    // What of a lamp or the sun arrives: less under water, and gathered into its pattern.
    let wet = dapple(p.at);

    let nl = dot(n, frame.sun);
    if nl > 0. && any(frame.sunlight > vec3f(0.)) {
        let lift = p.at + n * (.02 + .0015 * frame.sunreach);
        sum += shine(s, n, v, frame.sun) * frame.sunlight * sunlit(lift, turn, .12, sunslope(normalize(p.normal))) * wet;
    }
    for (var i = 0u; i < min(frame.lamps, LAMPS); i++) {
        if !reaches(i, p.at) { continue; }
        let l = lamplist[i];
        let to = l.at - p.at;
        let much = arrives(l, to);
        if much > 1e-4 {
            let light = shine(s, n, v, normalize(to));
            // Off the surface by what a step of the map may span there: little on a table.
            let lift = min(.012 + .014 * length(to), .04);
            // A crease gets less of it too: no lamp is a point, few have a map, and a map is
            // too coarse for where things touch.
            if any(light > vec3f(0.)) { sum += light * l.colour * much * p.open * lamplit(l, p.at + n * lift, turn) * wet; }
        }
    }

    // From all around, and what the surface mirrors of it.
    let f0 = mix(vec3f(.04), s.colour, s.metal);
    let round_ = mix(frame.ground, frame.skylight, n.y * .5 + .5);
    let f = f0 + (max(vec3f(1. - s.rough), f0) - f0) * pow(1. - saturate(dot(n, v)), 5.);
    // A rough surface shows next to nothing of a mirror: not worth a look into it.
    var mirror = round_;
    if s.rough < .85 { mirror = mix(glance(reflect(-v, n)), round_, s.rough); }
    sum += (s.colour * (1. - s.metal) * round_ + f * mirror * (1. - s.rough * .55)) * p.open;
    return sum;
}

// ---- entries ----------------------------------------------------------------------------

struct In {
    @location(0) at: vec3f,
    @location(1) normal: vec3f,
    @location(2) uv: vec2f,
    @location(3) hub: vec3f,
    @location(4) paint: vec3f,
    @location(5) x: vec4f,
    @location(6) y: vec4f,
    @location(7) z: vec4f,
    @location(8) tint: vec4f,
    @location(9) stuff: vec4f,
    @location(10) home: vec4f,
    @location(11) open: f32,
}

fn put(i: In) -> Corner {
    var c: Corner;
    let one = vec4f(i.at, 1.);
    c.at = vec3f(dot(i.x, one), dot(i.y, one), dot(i.z, one));
    let hub = vec4f(i.hub, 1.);
    c.hub = vec3f(dot(i.x, hub), dot(i.y, hub), dot(i.z, hub));
    // The matrix' cofactors turn normals rightly under any stretching.
    let n = i.normal;
    c.normal = normalize(vec3f(
        dot(cross(i.y.xyz, i.z.xyz), n), dot(cross(i.z.xyz, i.x.xyz), n), dot(cross(i.x.xyz, i.y.xyz), n)));
    c.uv = i.uv;
    c.paint = i.paint;
    c.tint = i.tint;
    c.stuff = i.stuff;
    c.home = i.home;
    c.raw = i.at;
    return c;
}

@vertex fn stand(i: In) -> Point {
    let c = put(i);
    var p: Point;
    p.at = bend(c.at, c);
    p.screen = frame.see * vec4f(p.at, 1.);
    p.normal = c.normal;
    p.uv = c.uv;
    p.raw = c.raw;
    p.paint = c.paint;
    p.tint = c.tint;
    p.stuff = c.stuff;
    p.home = c.home;
    p.open = i.open;
    return p;
}

@fragment fn solid(seen: Point) -> @location(0) vec4f {
    // At a face's edge the values are guessed a little beyond it.
    var p = seen;
    p.open = saturate(p.open);
    let s = surface(p);
    return vec4f(min(hazed(lighted(s, p), p.at), vec3f(200.)), distance(p.at, frame.at));
}

// Before `solid`, depth only: what lies behind something else is then never shaded. The
// scene's surface runs for what it discards; the rest of it the driver leaves out.
@fragment fn prime(seen: Point) -> @location(0) vec4f {
    var p = seen;
    p.open = saturate(p.open);
    _ = surface(p);
    return vec4f(0.);
}

// A sheet's colour is its own light and `a` what it covers: the air before it likewise.
@fragment fn glass(p: Point) -> @location(0) vec4f {
    let s = sheet(p);
    return vec4f(max(in_air(s.rgb, p.at, s.a), vec3f(0.)), s.a);
}

struct Ray { @builtin(position) screen: vec4f, @location(0) way: vec3f }

@vertex fn whole(@builtin(vertex_index) i: u32) -> Ray {
    let xy = vec2f(f32((i << 1u) & 2u), f32(i & 2u)) * 2. - 1.;
    let q = frame.back * vec4f(xy, 1., 1.);
    var r: Ray;
    r.screen = vec4f(xy, 1., 1.);
    r.way = q.xyz / q.w - frame.at;
    return r;
}

@fragment fn heaven(r: Ray) -> @location(0) vec4f {
    let way = normalize(r.way);
    return vec4f(min(filled_in(sky(way), frame.at + way * aether.far), vec3f(200.)), FAR);
}

struct Dot { @builtin(position) screen: vec4f, @location(0) uv: vec2f, @location(1) @interpolate(flat) colour: vec3f }

@vertex fn fly(@builtin(vertex_index) v: u32, @builtin(instance_index) i: u32) -> Dot {
    let s = spark(i);
    let uv = vec2f(f32(v & 1u), f32(v >> 1u)) * 2. - 1.;
    var d: Dot;
    var at = frame.see * vec4f(s.at, 1.);
    // At least a pixel and a half, dimmed by what that adds: a far spark does not flicker.
    let least = 1.5 * at.w * frame.size.zw;
    let up = length(vec3f(frame.see[0].y, frame.see[1].y, frame.see[2].y));
    let size = vec2f(s.size * up * frame.size.y / frame.size.x, s.size * up);
    let drawn = max(size, least);
    at = vec4f(at.xy + uv * drawn, at.zw);
    d.colour = in_air(s.colour, s.at, 0.) * (size.x * size.y) / (drawn.x * drawn.y);
    d.screen = select(at, vec4f(0., 0., 2., 1.), s.size <= 0.);
    d.uv = uv;
    return d;
}

@fragment fn sparkle(d: Dot) -> @location(0) vec4f {
    let k = saturate(1. - length(d.uv));
    return vec4f(d.colour * k * k, 0.);
}
