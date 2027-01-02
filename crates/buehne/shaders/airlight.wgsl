// Fills the air (`airlight_kit.wgsl`), once a frame for all eyes:
//
//   heights ─► raise ─► gates: how high the sun's edge lies over each place
//   gates ───► fill  ─► volume: along each ray, what the air up to there lends and leaves
//
//        sun ╲    ridge
//             ╲  ▲      beam: lit mist above the edge,
//      lit mist╲╱ ╲     dark below it
//       ~~~~~~~/   ╲~~~~~~~~
//
// A scene with air has, seeing `frame`:
//
//   fn breath(at: vec3f, high: f32) -> Breath    what hangs in it, `high` metres over ground
//   fn overhead(at: vec3f) -> f32                what the clouds leave of the sun

// `mist`: share of the light taken per metre by drops, white, mostly thrown on forwards;
// `clean`: the same by the air itself, for red, green and blue.
struct Breath { mist: f32, clean: vec3f }

@group(3) @binding(0) var raised_: texture_storage_2d<rgba16float, write>;
@group(3) @binding(1) var coarser_: texture_2d<f32>;
struct Level { number: u32 }
@group(3) @binding(2) var<uniform> level_: Level;
@group(3) @binding(3) var filled_: texture_storage_3d<rgba16float, write>;
@group(3) @binding(4) var<uniform> plan: Aether;

// Cells towards the sun that each square marches itself; the next coarser one goes on from
// there, and the coarsest goes to the end.
const OWN_CELLS = 16u;
const LAST_CELLS = 36u;

@compute @workgroup_size(8, 8) fn raise(@builtin(global_invocation_id) id: vec3u) {
    let side = f32(textureDimensions(raised_).x);
    let l = level_.number;
    let g = plan.gates[l];
    let at = g.xy + (vec2f(id.xy) + .5 - side * .5) * g.z;
    let lod = clamp(log2(g.z / land.cell) - 1., 0., land.levels);
    let flat_ = max(length(frame.sun.xz), 1e-3);
    let way = frame.sun.xz / flat_;
    let rise = frame.sun.y / flat_;
    let floor_ = land_shaded(at, lod);

    var edge = -1e4;
    var far = g.z;
    let last = l + 1u >= GATES;
    let cells = select(OWN_CELLS, LAST_CELLS, last);
    for (var i = 1u; i <= cells; i++) {
        let t = f32(i) * g.z;
        let high = land_shaded(at + way * t, lod) - rise * t;
        if high > edge {
            edge = high;
            far = t;
        }
    }
    var soft = 1. + far * .03;
    if !last {
        let next = plan.gates[l + 1u];
        let t = f32(OWN_CELLS) * g.z;
        let uv = (at + way * t - next.xy) / next.z / side + .5;
        let on = textureSampleLevel(coarser_, smooth_, uv, 0.);
        let high = on.x - rise * t;
        if high > edge {
            edge = high;
            soft = on.y + t * .03;
        }
    }
    let clouds = overhead(vec3f(at.x, floor_, at.y));
    textureStore(raised_, id.xy, vec4f(max(edge, -1e4), soft, clouds, max(floor_, -1e4)));
}

// How drops throw light on: mostly forwards, some of it anywhere. 1 would be evenly.
fn thrown(c: f32) -> f32 {
    let g = .76;
    let on = (1. - g * g) / pow(max(1. + g * g - 2. * g * c, 1e-3), 1.5);
    return .5 * min(on, 9.) + .6;
}

@compute @workgroup_size(8, 8) fn fill(@builtin(global_invocation_id) id: vec3u) {
    let size = textureDimensions(filled_);
    if any(id.xy >= size.xy) { return; }
    let uv = (vec2f(id.xy) + .5) / vec2f(size.xy);
    // The ray through the middle of the column.
    let q = plan.back * vec4f(uv.x * 2. - 1., 1. - uv.y * 2., 1., 1.);
    let way = normalize(q.xyz / q.w - plan.at);
    let c = dot(way, frame.sun);
    let ratio = pow(plan.far / AIR_NEAR, 1. / (f32(size.z) - 1.));
    let drops = frame.sunlight * thrown(c) / (4. * PI);
    let blue = frame.sunlight * vec3f(.8, .95, 1.3) * (1. + c * c) / (4. * PI);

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
        // Beneath the ground there is none: it would shine through thin ridges.
        let b = breath(at, over);
        var sun = passed(g, at.y);
        if t < frame.farreach { sun *= sunseen(at); }
        let mist = b.mist * smoothstep(-long - 2., 0., over);
        let taken = b.clean + mist;
        let lent = (drops * mist + blue * b.clean) * sun
            + frame.skylight * (mist * .6 + b.clean * .8);
        let on = exp(-taken * long);
        sum += left * lent / max(taken, vec3f(1e-9)) * (1. - on);
        left *= on;
        misty *= exp(-mist * long);
        textureStore(filled_, vec3u(id.xy, k), vec4f(min(sum, vec3f(200.)), misty));
        start = end;
        end *= ratio;
    }
}
