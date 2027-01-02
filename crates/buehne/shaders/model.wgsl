// Models (`model/`): their corners hang on bones, their colours are their own. Comes after
// the scene's shader, for a scene that has a model; `pass/figures.rs` lays out `model_bones`.

// [0].x: bones a thing has (0: it does not move). Then three rows a bone, thing by thing.
@group(2) @binding(0) var<storage, read> model_bones: array<vec4f>;

struct ModelIn {
    @location(0) at: vec3f,
    @location(1) normal: vec3f,
    @location(2) uv: vec2f,
    @location(3) colour: vec3f,
    @location(4) glow: vec3f,
    // roughness, metal, picture id
    @location(5) surface: vec3f,
    @location(6) bones: vec4u,
    @location(7) weights: vec4f,
    @location(8) x: vec4f,
    @location(9) y: vec4f,
    @location(10) z: vec4f,
    @location(11) tint: vec4f,
    @location(12) stuff: vec4f,
    @location(13) home: vec4f,
}

struct ModelPosed { at: vec3f, normal: vec3f }

// The cofactors of the rows turn normals rightly under any stretching.
fn model_turned(x: vec3f, y: vec3f, z: vec3f, n: vec3f) -> vec3f {
    let out = vec3f(dot(cross(y, z), n), dot(cross(z, x), n), dot(cross(x, y), n));
    return out / max(length(out), 1e-12);
}

// The corner as its thing's bones bend it, then put where the thing stands.
fn model_posed(i: ModelIn, thing: u32) -> ModelPosed {
    var at = i.at;
    var normal = i.normal;
    let count = u32(model_bones[0].x);
    if count > 0u {
        var x = vec4f(0.);
        var y = vec4f(0.);
        var z = vec4f(0.);
        let last = arrayLength(&model_bones) - 3u;
        for (var k = 0u; k < 4u; k++) {
            let bone = thing * count + min(i.bones[k], count - 1u);
            let row = min(1u + bone * 3u, last);
            x += model_bones[row] * i.weights[k];
            y += model_bones[row + 1u] * i.weights[k];
            z += model_bones[row + 2u] * i.weights[k];
        }
        let one = vec4f(at, 1.);
        at = vec3f(dot(x, one), dot(y, one), dot(z, one));
        normal = model_turned(x.xyz, y.xyz, z.xyz, normal);
    }
    let one = vec4f(at, 1.);
    return ModelPosed(vec3f(dot(i.x, one), dot(i.y, one), dot(i.z, one)),
        model_turned(i.x.xyz, i.y.xyz, i.z.xyz, normal));
}

// `Point` as the scene's things have it; here `paint` is the colour, `tint` the glow and
// `stuff` (roughness, picture, metal).
@vertex fn model_stand(i: ModelIn, @builtin(instance_index) thing: u32) -> Point {
    let posed = model_posed(i, thing);
    var p: Point;
    p.at = posed.at;
    p.screen = frame.see * vec4f(p.at, 1.);
    p.normal = posed.normal;
    p.uv = i.uv;
    p.raw = i.at;
    p.paint = i.colour * i.tint.rgb;
    p.tint = vec4f(i.glow * i.tint.rgb + p.paint * i.stuff.y, 0.);
    p.stuff = vec4f(i.surface.x, i.surface.z, i.surface.y, 0.);
    p.home = i.home;
    p.open = 1.;
    return p;
}

@fragment fn model_paint(p: Point, @builtin(front_facing) front: bool) -> @location(0) vec4f {
    let seen = picture(u32(p.stuff.y), p.uv);
    let colour = p.paint * mix(vec3f(1.), seen.rgb, seen.a);
    // A leaf seen from behind shows its back to the light it gets.
    let normal = select(-p.normal, p.normal, front);
    let s = Stuff(colour, p.stuff.x, p.stuff.z, p.tint.rgb, normal);
    return vec4f(min(hazed(fogged(lighted(s, p), p.at), p.at), vec3f(200.)), distance(p.at, frame.at));
}

@vertex fn model_throw(i: ModelIn, @builtin(instance_index) thing: u32) -> @builtin(position) vec4f {
    return light.see * vec4f(model_posed(i, thing).at, 1.);
}
