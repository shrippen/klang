// Before an eye's scene: of a sifted group (`Props::sift`) only those it can see are drawn.
// A thing is asked as a ball round its mesh, put where the scene's `bend` puts its middle:
//
//   sift_all ──► bend(middle) ──► inside the view's four sides? ──► sift_kept, counted in sift_draw

// Names start with `sift`: the module holds the scene's and the swarms' too.
struct SiftItem { x: vec4f, y: vec4f, z: vec4f, tint: vec4f, stuff: vec4f, home: vec4f }
struct SiftDraw { indices: u32, count: atomic<u32>, first: u32, base: u32, instance: u32 }
struct SiftAbout { middle: vec3f, radius: f32, hub: vec3f, count: u32 }

@group(2) @binding(20) var<storage, read> sift_all: array<SiftItem>;
@group(2) @binding(21) var<storage, read_write> sift_kept: array<SiftItem>;
@group(2) @binding(22) var<storage, read_write> sift_draw: SiftDraw;
@group(2) @binding(23) var<uniform> sift_about: SiftAbout;

// Metres `bend` may sway a corner from where it puts the middle.
const SIFT_SWAY = 1.;

@compute @workgroup_size(64) fn sift(@builtin(global_invocation_id) id: vec3u) {
    if id.x >= min(sift_about.count, arrayLength(&sift_all)) { return; }
    let t = sift_all[id.x];
    let middle = vec4f(sift_about.middle, 1.);
    let hub = vec4f(sift_about.hub, 1.);
    var c: Corner;
    c.at = vec3f(dot(t.x, middle), dot(t.y, middle), dot(t.z, middle));
    c.hub = vec3f(dot(t.x, hub), dot(t.y, hub), dot(t.z, hub));
    c.normal = vec3f(0., 1., 0.);
    c.paint = vec3f(1.);
    c.tint = t.tint;
    c.stuff = t.stuff;
    c.home = t.home;
    c.raw = sift_about.middle;
    let at = vec4f(bend(c.at, c), 1.);

    // How far its matrix stretches the mesh, at most.
    let wide = sqrt(dot(t.x.xyz, t.x.xyz) + dot(t.y.xyz, t.y.xyz) + dot(t.z.xyz, t.z.xyz));
    let reach = sift_about.radius * wide + SIFT_SWAY;
    let m = transpose(frame.see);
    let sides = array<vec4f, 4>(m[3] + m[0], m[3] - m[0], m[3] + m[1], m[3] - m[1]);
    for (var i = 0u; i < 4u; i++) {
        let side = sides[i];
        if dot(side, at) < -reach * length(side.xyz) { return; }
    }
    let slot = atomicAdd(&sift_draw.count, 1u);
    if slot < arrayLength(&sift_kept) { sift_kept[slot] = t; }
}
