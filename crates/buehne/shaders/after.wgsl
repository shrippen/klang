// What happens to the finished picture: corners, glow, development. Alpha holds the distance.

@group(2) @binding(0) var drawn: texture_2d<f32>;
@group(2) @binding(1) var second: texture_2d<f32>;
@group(2) @binding(2) var third: texture_2d<f32>;
// The distance each of the corners' pixels was drawn for, beside them: `cornered` asks for
// seventeen of them a pixel, and here they lie close together.
@group(2) @binding(3) var fars: texture_2d<f32>;

struct Seen { @builtin(position) screen: vec4f, @location(0) uv: vec2f }

@vertex fn cover(@builtin(vertex_index) i: u32) -> Seen {
    let xy = vec2f(f32((i << 1u) & 2u), f32(i & 2u));
    return Seen(vec4f(xy * 2. - 1., 0., 1.), vec2f(xy.x, 1. - xy.y));
}

fn wayto(uv: vec2f) -> vec3f {
    let q = frame.back * vec4f(uv.x * 2. - 1., 1. - uv.y * 2., 1., 1.);
    return normalize(q.xyz / q.w - frame.at);
}

fn far(uv: vec2f) -> f32 {
    let size = vec2i(textureDimensions(drawn));
    return textureLoad(drawn, clamp(vec2i(uv * vec2f(size)), vec2i(0), size - 1), 0).a;
}

// ---- corners: how open a place is, 1 in the free, at half size --------------------------

// Turns every pixel of the half picture another way. All sixteen lie in each square of four,
// which `cornered` brings together again: no weave is left.
fn turned(p: vec2f) -> f32 {
    let q = vec2u(p) & vec2u(3u);
    return f32(((q.x * 4u + q.y) * 7u) % 16u) / 16.;
}

// Where the pixel of `drawn` under `uv` lies: its distance holds along the ray through its
// middle. Along the ray through `uv`, which is up to half a pixel off (all of it from the half
// picture), a level surface seen flat would come out uneven, and as full of corners.
fn lies(uv: vec2f) -> vec3f {
    let size = vec2f(textureDimensions(drawn));
    let middle = (clamp(floor(uv * size), vec2f(0.), size - 1.) + .5) / size;
    return frame.at + wayto(middle) * far(middle);
}

// The neighbours that give a surface's normal lie this share of the picture's height off
// (1 of so many), at least `NEAREST` pixels: closer, the steps of the distance's numbers
// would tilt it.
const NORMAL = 48.;
const NEAREST = 5.;
// The cosine between the ways from two neighbours above which they count as one line.
const STRAIGHT = .9;
// The looks around a spot spread at most over this share of the height: what is very near
// would else read all over the picture.
const WIDEST = 8.;

// The way along the surface from `here`, the spot under `uv`, `off` over the picture: of the
// two neighbours the nearer one lies on the same surface. w: 1 where neither does, both
// beyond `reach` and not on one straight line through `here`: a thing narrower than the way
// to them, with air behind it. On a floor seen flat the way is as long, but straight.
fn beside(uv: vec2f, off: vec2f, here: vec3f, reach: f32) -> vec4f {
    let after = lies(uv + off) - here;
    let before = here - lies(uv - off);
    let way = select(before, after, dot(after, after) < dot(before, before));
    let bent = dot(after, before) < STRAIGHT * length(after) * length(before);
    return vec4f(way, select(0., 1., bent && dot(way, way) > reach * reach));
}

fn openness(uv: vec2f, end: f32, turn: f32) -> f32 {
    if end > 150. { return 1.; }
    let here = lies(uv);
    // A share of the picture's height, not pixels: a fine picture finds the same corners.
    let size = vec2f(textureDimensions(drawn));
    let step = max(size.y / NORMAL, NEAREST) / size;
    let reach = clamp(end * .07, .16, 2.5);
    let across = beside(uv, vec2f(step.x, 0.), here, reach);
    let along = beside(uv, vec2f(0., -step.y), here, reach);
    if across.w + along.w > 0. { return 1.; }
    let n = normalize(cross(across.xyz, along.xyz) + vec3f(1e-9));

    let wide = min(reach / end / 1.3, 1. / WIDEST) * frame.size.y;
    // Distances are stored coarsely (16 bit): what rises less than that above the surface
    // is not there.
    let rough_ = end * .0015;
    // And what tilts the normal by no more than those steps can: the shorter the way it was
    // taken over, the more.
    let tilt = .04 + end * .004 / max(min(length(across.xyz), length(along.xyz)), 1e-3);
    var closed = 0.;
    for (var i = 0u; i < 8u; i++) {
        // Closer together near the middle: there the contact is.
        let share = (f32(i) + .5 + turn * .5) / 8.5;
        let r = share * (.35 + .65 * share);
        let a = f32(i) * 2.399963 + turn * 2. * PI;
        let to = uv + vec2f(cos(a), sin(a)) * r * wide * frame.size.zw;
        let d = lies(to) - here;
        let l = sqrt(dot(d, d) + 1e-6);
        let rises = saturate((dot(n, d) - rough_) / l - tilt);
        closed += rises * saturate(2. - 2. * l / reach);
    }
    let open = saturate(1. - closed / 8. * 2.8);
    return open * sqrt(open);
}

struct Corners { @location(0) open: f32, @location(1) far: f32 }

@fragment fn corners(s: Seen) -> Corners {
    let end = far(s.uv);
    let turn = turned(s.screen.xy);
    // Asked at the very place `cornered` would: between two texels of `drawn` a hair decides.
    let half = vec2f((textureDimensions(drawn) + 1u) / 2u);
    return Corners(openness(s.uv, end, turn), far(s.screen.xy / half));
}

// ---- glow: smaller and smaller, then added up again --------------------------------------

fn soft13(uv: vec2f) -> vec3f {
    let t = 1. / vec2f(textureDimensions(drawn));
    var sum = textureSampleLevel(drawn, smooth_, uv, 0.).rgb * .25;
    for (var i = 0u; i < 4u; i++) {
        let d = vec2f(f32(i & 1u), f32(i >> 1u)) * 2. - 1.;
        sum += textureSampleLevel(drawn, smooth_, uv + d * t, 0.).rgb * .125;
        sum += textureSampleLevel(drawn, smooth_, uv + select(vec2f(d.x, 0.), vec2f(0., d.x), d.y > 0.) * 2. * t, 0.).rgb * .0625;
    }
    return sum;
}

@fragment fn first(s: Seen) -> @location(0) vec4f {
    let c = min(soft13(s.uv), vec3f(24.));
    let bright = max(c.r, max(c.g, c.b));
    return vec4f(c * smoothstep(.55, 1.8, bright), 1.);
}
@fragment fn down(s: Seen) -> @location(0) vec4f { return vec4f(soft13(s.uv), 1.); }
@fragment fn up(s: Seen) -> @location(0) vec4f { return vec4f(soft13(s.uv), 1.); }

// ---- development ---------------------------------------------------------------------------

// The corners were drawn small: of their pixels nearby count those that are as far away.
fn cornered(uv: vec2f) -> f32 {
    if frame.airsteps == 0u { return 1.; }
    let size = vec2f(textureDimensions(second));
    let end = far(uv);
    let first_ = floor(uv * size - 1.5);
    var sum = 0.;
    var weight = 0.;
    for (var i = 0u; i < 16u; i++) {
        let p = clamp(first_ + vec2f(f32(i & 3u), f32(i >> 2u)), vec2f(0.), size - 1.);
        let d = abs(textureLoad(fars, vec2i(p), 0).r - end);
        let w = 1. / (1e-3 + d / max(end, .1));
        sum += textureLoad(second, vec2i(p), 0).r * w;
        weight += w;
    }
    return sum / weight;
}

// The scene's light as it goes to development: linear, its exposure done.
fn composed(uv: vec2f) -> vec3f {
    let open = cornered(uv);
    var c = textureSampleLevel(drawn, smooth_, uv, 0.).rgb;
    // What shines by itself has no dark corners, and neither has the air before a surface.
    var lent = vec3f(0.);
    if frame.airsteps > 0u && aether.far > 0. && open < 1. { lent = min(airlight(lies(uv)).rgb, c); }
    let own = c - lent;
    c = lent + own * mix(open, 1., saturate(dot(own, vec3f(.333)) * 1.2 - .2));
    c += textureSampleLevel(third, smooth_, uv, 0.).rgb * frame.more.z;
    return c * frame.more.y;
}

fn developed(light: vec3f, s: Seen) -> vec4f {
    var c = saturate((light * (2.51 * light + .03)) / (light * (2.43 * light + .59) + .14));
    c = select(1.055 * pow(c, vec3f(1. / 2.4)) - .055, c * 12.92, c <= vec3f(.0031308));
    let q = s.uv - .5;
    c *= 1. - dot(q, q) * .55;
    // Grain finer than a step of the screen: no bands in a night sky.
    c += (hash3(vec3f(s.screen.xy, fract(frame.time) * 61.)) - .5) * .012;
    return vec4f(c, 1.);
}

@fragment fn develop(s: Seen) -> @location(0) vec4f { return developed(composed(s.uv), s); }
