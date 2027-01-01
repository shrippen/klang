// Before an eye's scene: of a sifted group (`Props::sift`) only those it can see are drawn.
// A thing is asked as a ball round its mesh, put where the scene's `bend` puts its middle:
//
//   all_ ──► bend(middle) ──► inside the four sides of the view? ──► kept_, counted in order_

struct Item { x: vec4f, y: vec4f, z: vec4f, tint: vec4f, stuff: vec4f, home: vec4f }
struct Order { indices: u32, count: atomic<u32>, first: u32, base: u32, instance: u32 }
struct About { middle: vec3f, radius: f32, count: u32 }

@group(2) @binding(20) var<storage, read> all_: array<Item>;
@group(2) @binding(21) var<storage, read_write> kept_: array<Item>;
@group(2) @binding(22) var<storage, read_write> order_: Order;
@group(2) @binding(23) var<uniform> about_: About;

// Metres `bend` may sway a corner from where it puts the middle.
const SWAY = 1.;

@compute @workgroup_size(64) fn sift(@builtin(global_invocation_id) id: vec3u) {
    if id.x >= min(about_.count, arrayLength(&all_)) { return; }
    let t = all_[id.x];
    let middle = vec4f(about_.middle, 1.);
    var c: Corner;
    c.at = vec3f(dot(t.x, middle), dot(t.y, middle), dot(t.z, middle));
    c.hub = vec3f(t.x.w, t.y.w, t.z.w);
    c.normal = vec3f(0., 1., 0.);
    c.paint = vec3f(1.);
    c.tint = t.tint;
    c.stuff = t.stuff;
    c.home = t.home;
    c.raw = about_.middle;
    let at = vec4f(bend(c.at, c), 1.);

    // How far its matrix stretches the mesh, at most.
    let wide = sqrt(dot(t.x.xyz, t.x.xyz) + dot(t.y.xyz, t.y.xyz) + dot(t.z.xyz, t.z.xyz));
    let reach = about_.radius * wide + SWAY;
    let m = transpose(frame.see);
    let sides = array<vec4f, 4>(m[3] + m[0], m[3] - m[0], m[3] + m[1], m[3] - m[1]);
    for (var i = 0u; i < 4u; i++) {
        let side = sides[i];
        if dot(side, at) < -reach * length(side.xyz) { return; }
    }
    let slot = atomicAdd(&order_.count, 1u);
    if slot < arrayLength(&kept_) { kept_[slot] = t; }
}
