// Where the land lets the sun by, once a frame (`airlight.wgsl`).
//
//        sun ╲    ridge
//             ╲  ▲      beam: lit mist above the edge,
//      lit mist╲╱ ╲     dark below it
//       ~~~~~~~/   ╲~~~~~~~~
//
// A scene with land and air has, besides `breath`:
//
//   fn overhead(at: vec3f) -> f32                what the clouds leave of the sun

@group(3) @binding(0) var raised_: texture_storage_2d<rgba16float, write>;
@group(3) @binding(1) var coarser_: texture_2d<f32>;
struct Level { number: u32 }
@group(3) @binding(2) var<uniform> level_: Level;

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
