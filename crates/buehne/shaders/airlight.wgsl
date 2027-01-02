// Fills the air (`airlight_kit.wgsl`), once a frame for all eyes: along each ray of the volume,
// cell by cell, what hangs there and the light it throws to the eye.
//
//   gates (`airgates.wgsl`, with land) ─► sun
//   lamps that the ray comes near ──────► cones ─┐
//   `Air::mists` + noise, `breath` ─────► stuff ─┴► volume: lent (rgb), left (a)
//
// A scene with air may have, seeing `frame` (else none hangs there but its mists):
//
//   fn breath(at: vec3f, high: f32) -> Breath    its own stuff, `high` metres over ground;
//                                                may use `mists(at, high, ..)`

// `mist`: share of the light taken per metre by drops, white, mostly thrown on forwards;
// `clean`: the same by the air itself, for red, green and blue.
struct Breath { mist: f32, clean: vec3f }

@group(3) @binding(3) var filled_: texture_storage_3d<rgba16float, write>;
@group(3) @binding(4) var<uniform> plan: Aether;
@group(3) @binding(5) var kneaded_: texture_3d<f32>;
@group(3) @binding(6) var round_: sampler;

// Metres a layer bends up and down at most: a deep one keeps its place in the land.
const BEND_MOST = 10.;
// A map of noise is so many wisps wide.
const WIDE = 4.;
// Dust a lamp's halo shows per metre, for a bulb and for a spot's cone.
const BULB = .02;
const CONE = .032;
// What of it there is indoors.
const INDOORS = .15;
// Beams of the sun (`Sun::beams`) reach so far.
const BEAMED = 90.;
// How far out lamps' light is still taken apart into cells: nearer they are soft.
const SOFTEST = .06;

// What the mists hold at a place: drops per metre, what they throw on of the light (colour
// times drops), and how much of them lies between here and the sun.
struct Hung { dense: f32, lent: vec3f, shade: f32 }

// The profile of a layer from `low` to `high`, summed up to `y`: a ramp at each edge, Its average over a stretch is then one difference: a thin layer far off does
// not fall between the samples.
fn summed(y: f32, low: f32, ramp: f32) -> f32 {
    let x = y - low;
    if x <= 0. { return 0.; }
    if x < ramp { return x * x / (2. * ramp); }
    return x - ramp * .5;
}
fn upto(m: Mist, y: f32) -> f32 {
    let under = max((m.high - m.low) * .3, 1e-3);
    // A torn layer ends sharply on top: its billows give it its outline.
    let over = max((m.high - m.low) * mix(.3, .08, m.ragged), 1e-3);
    return summed(y, m.low, under) - summed(y, m.high - over, over);
}

// One read of the noise at `p`, a map wide `billow * WIDE`.
fn swirl(p: vec3f, billow: f32) -> vec4f {
    return textureSampleLevel(kneaded_, round_, p / (billow * WIDE), 0.);
}

// Torn: none where the noise is low, dense where it is high, with a short way between; about
// 1 on average.
fn bodied(n: f32) -> f32 { return smoothstep(.5, .61, n); }
const HEAPED = 2.5;

// The rim of a wisp, frayed: a finer noise is taken from the density, the more the thinner it
// is, so that the heart stays whole.
fn frayed(body: f32, world: vec3f, billow: f32, foot: f32) -> f32 {
    let fine = 1. - smoothstep(billow * .04, billow * .14, foot);
    if body <= 0. || body >= 1. || fine <= 0. { return body; }
    let f = swirl(world - plan.drift * 2.2, billow * .13);
    return saturate(body - (smoothstep(.25, .75, f.g) - .25) * (1. - body) * 1.6 * fine);
}

// `high`: over the ground. `half_y`: half the height a cell spans, `foot`: its width.
fn mists(at: vec3f, high: f32, half_y: f32, foot: f32) -> Hung {
    var hung = Hung(0., vec3f(0.), 0.);
    for (var i = 0u; i < min(plan.count, MISTS); i++) {
        let m = plan.mists[i];
        let grounded = (plan.grounded >> i & 1u) != 0u;
        var y = select(at.y, high, grounded);
        let thick = m.high - m.low;
        let half_ = max(half_y, thick * .03);
        // How far its billows go up and down: as a wisp is high, not as the layer is deep.
        let swell = min(thick, m.billow * .5);
        var there = 1.;
        if m.reach > 0. { there = 1. - smoothstep(m.reach, m.reach * 2., distance(at, plan.at)); }
        // How far the whole layer bends up and down from place to place.
        let bend = min(min(thick * 2., m.billow * .6), BEND_MOST) * m.ragged;

        // Nothing of it near: no noise is read.
        let margin = half_ + swell * m.ragged + bend;
        if there <= 0. || y - margin > m.high || y + margin < m.low { continue; }

        // Its top lies higher here and lower there, by a noise far broader than a wisp.
        let broad = 1. - smoothstep(m.billow * 2., m.billow * 8., foot);
        if bend * broad > 0. {
            let lie = (at + plan.origin - plan.drift).xz;
            y += (swirl(vec3f(lie.x, 0., lie.y), m.billow * 3.).b - .5) * 2. * bend * broad;
        }

        // Wisps too small for the cells would flicker as the eye moves: they go over into
        // their mean.
        let seen = m.ragged * (1. - smoothstep(m.billow * .25, m.billow, foot));
        var shape = 1.;
        var towards = 1.;
        if seen > .001 {
            let world = at + plan.origin;
            let a = swirl(world - plan.drift, m.billow);
            // A finer one, drifting at its own pace and stirred by the first: wisps that
            // change as they go.
            let b = swirl(world - plan.drift * 1.6 + (a.bga - .5) * m.billow * 1.4, m.billow * .37);
            // Billows: the top goes up and down.
            y += ((a.g - .45) * 1.5 + (b.g - .45) * .7) * swell * seen;
            let body = frayed(bodied(a.r * .68 + b.r * .32), world, m.billow, foot);
            shape = mix(1., body * HEAPED, seen);
            // The same a step towards the sun: edges that face it stay bright.
            let c = swirl(world - plan.drift + frame.sun * m.billow * .28, m.billow);
            towards = mix(1., bodied(c.r * .68 + b.r * .32) * HEAPED, seen);
        }
        let share = (upto(m, y + half_) - upto(m, y - half_)) / (2. * half_);
        let dense = m.density * share * shape * there;
        hung.dense += dense;
        hung.lent += m.colour * dense;
        // Of the layer above this place, as far as the sun's slant goes through it.
        let above = upto(m, 1e5) - upto(m, y);
        // And through the wisp itself, a step towards the sun: dark hearts, bright rims.
        let within = share * towards * m.billow * .45 * seen;
        hung.shade += m.density * (above * towards / max(frame.sun.y, .3) + within);
    }
    return hung;
}

// How drops throw light on: mostly forwards, some of it anywhere. 1 would be evenly.
fn thrown(c: f32) -> f32 {
    let g = .76;
    let on = (1. - g * g) / pow(max(1. + g * g - 2. * g * c, 1e-3), 1.5);
    return .5 * min(on, 9.) + .6;
}

// Heaps of mist throw less of it forwards than a fine haze: lit from behind they would
// drown all beyond them in white.
fn heaped(c: f32) -> f32 {
    let g = .55;
    let on = (1. - g * g) / pow(1. + g * g - 2. * g * c, 1.5);
    return .6 + .2 * on;
}

// Lamps that this ray comes near enough to: a bit each.
fn near_lamps(way: vec3f) -> u32 {
    var near = 0u;
    for (var i = 0u; i < min(frame.lamps, LAMPS); i++) {
        let to = lamplist[i].at - frame.at;
        let miss = to - way * clamp(dot(to, way), 0., plan.far);
        if dot(miss, miss) < lamplist[i].reach * lamplist[i].reach { near |= 1u << i; }
    }
    return near;
}

// Dust is not even: streaks of it drift through a lamp's cone. About 1 on average; evenly
// where the cells are too coarse for them.
const STREAK = 1.6;
fn motes(at: vec3f, foot: f32) -> f32 {
    let seen = 1. - smoothstep(STREAK * .25, STREAK, foot);
    if seen <= 0. { return 1.; }
    // Drawn out upwards: rising and falling air.
    let p = (at + plan.origin - plan.drift * .5) * vec3f(1., .35, 1.);
    let n = swirl(p, STREAK).b * .6 + swirl(p - plan.drift, STREAK * .3).g * .4;
    return mix(1., smoothstep(.3, .75, n) * 2., seen);
}

// The light lamps throw to the eye from a place, per metre: by the drops there (`drops`,
// coloured) and by the halo each lamp has by itself (`dust` of it).
fn lamps_in(near: u32, at: vec3f, way: vec3f, drops: vec3f, dust: f32, soft: f32, foot: f32) -> vec3f {
    var sum = vec3f(0.);
    // Read for the first halo that arrives: most lamps show none.
    var stirred = -1.;
    var left_ = near;
    while left_ != 0u {
        let i = countTrailingZeros(left_);
        left_ &= left_ - 1u;
        let l = lamplist[i];
        let to = l.at - at;
        let d2 = dot(to, to);
        var much = arrives(l, to);
        if much <= 0. { continue; }
        // Softer than on surfaces near its bulb: a cell is no point.
        much *= (d2 + .25) / (d2 + soft);
        var halo = l.halo * select(BULB, CONE, l.spread > -.99) * dust;
        if halo > 0. {
            if stirred < 0. { stirred = motes(at, foot); }
            halo *= stirred;
        }
        var light = drops * (.55 + .45 * pow(saturate(dot(normalize(to), way)), 4.) * 3.) / (4. * PI) + halo;
        if all(light <= vec3f(0.)) { continue; }
        if l.map.x >= 1. {
            let k = min(u32(l.map.x), SPOTS);
            light *= mix(1., seen_from(k, frame.spotmap[k - 1u] * vec4f(at, 1.)), l.map.y);
        }
        sum += l.colour * much * light;
    }
    return sum;
}

@compute @workgroup_size(8, 8) fn fill(@builtin(global_invocation_id) id: vec3u) {
    let size = textureDimensions(filled_);
    if any(id.xy >= size.xy) { return; }
    let uv = (vec2f(id.xy) + .5) / vec2f(size.xy);
    // The ray through the middle of the column, and how wide the column grows per metre.
    let q = plan.back * vec4f(uv.x * 2. - 1., 1. - uv.y * 2., 1., 1.);
    let way = normalize(q.xyz / q.w - plan.at);
    let next = plan.back * vec4f((uv.x + 1. / f32(size.x)) * 2. - 1., 1. - uv.y * 2., 1., 1.);
    let spread = distance(way, normalize(next.xyz / next.w - plan.at));

    let c = dot(way, frame.sun);
    let ratio = pow(plan.far / AIR_NEAR, 1. / (f32(size.z) - 1.));
    let shines = any(frame.sunlight > vec3f(0.));
    let phase = thrown(c) / (4. * PI);
    let drops = frame.sunlight * phase;
    let clumped = heaped(c) / (4. * PI);
    let blue = frame.sunlight * vec3f(.8, .95, 1.3) * (1. + c * c) / (4. * PI);
    let beams = frame.sunlight * frame.beams * (pow(saturate(c), 6.) * 1.4 + .12) * .008;
    let near = near_lamps(way);

    var start = 0.;
    var end = AIR_NEAR;
    var left = vec3f(1.);
    var misty = 1.;
    var sum = vec3f(0.);
    for (var k = 0u; k < size.z; k++) {
        let long = end - start;
        let t = mix(start, end, .5);
        let at = plan.at + way * t;
        let g = gate(at.xz);
        let over = at.y - g.w;
        let indoors = dot(plan.indoors.xyz, at) + plan.indoors.w > 0.;
        // Beneath the ground there is none: it would shine through thin ridges.
        let floor_ = smoothstep(-long - 2., 0., over);
        var b = breath(at, over);
        var hung = mists(at, select(over, at.y, plan.bare != 0u), abs(way.y) * long * .5, max(spread * t, long * .35));
        if indoors {
            b = Breath(0., vec3f(0.));
            hung = Hung(0., vec3f(0.), 0.);
        }

        var sun = 0.;
        if shines {
            // A cloud's shadow comes down slanted: what it leaves here is what it leaves the
            // ground further from the sun. Else it stands in the air as a straight wall.
            let slant = frame.sun.xz * max(over, 0.) / max(frame.sun.y, .1);
            sun = sunpast(vec4f(g.xy, gate(at.xz - slant).z, g.w), at.y);
            if t < max(frame.farreach, frame.sunreach * 2.) && sun > 0. { sun *= sunseen(at); }
        }

        let white = b.mist * floor_;
        let mist = white + hung.dense * floor_;
        let taken = b.clean + mist;
        var lent = (drops * white + blue * b.clean) * sun
            + frame.skylight * (white * .6 + b.clean * .8);
        if hung.dense > 0. {
            // Mist shades itself; what is scattered many times still gets deep in, so that
            // thick mist glows in the sun instead of going grey.
            let tau = hung.shade;
            let deep = .9 * exp(-tau * .15) * (1. - exp(-tau * 2.));
            let direct = frame.sunlight * sun * (clumped * exp(-tau) + (deep + .06) / (4. * PI));
            // Its belly sees the ground, its top the sky.
            let round_ = frame.skylight * (.2 + .65 * exp(-tau * .8)) + frame.ground * .2;
            lent += hung.lent * floor_ * (direct + round_ * .6);
        }

        let soft = max(SOFTEST, long * long * .25);
        let dust = select(1., INDOORS, indoors);
        let coloured = vec3f(white) + hung.lent * floor_;
        lent += lamps_in(near, at, way, coloured, dust, soft, spread * t);
        if t < BEAMED { lent += beams * sun * dust; }

        let on = exp(-taken * long);
        let sunk = select(vec3f(long), (1. - on) / max(taken, vec3f(1e-9)), taken * long > vec3f(1e-3));
        sum += left * lent * sunk;
        left *= on;
        misty *= exp(-mist * long);
        textureStore(filled_, vec3u(id.xy, k), vec4f(min(sum, vec3f(200.)), misty));
        start = end;
        end *= ratio;
    }
}
