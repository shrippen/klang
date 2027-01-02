// What grows on a scene's land (`land.wgsl`): every plant of a tile is one instance of its
// kind's mesh. All of its light is worked out at its corners: blades and leaves are small,
// and they overlap many times over.

// As `pass/land.rs`: one kind of plant at one step of distance.
struct Brood {
    colour: vec3f,
    tall: f32,
    stem: vec3f,
    number: u32,
    // Metres from the eye: this mesh comes in over `come`, and goes over `go`.
    come: vec2f,
    go: vec2f,
    // Beyond `thin.x` fewer are drawn, from `thin.y` on only `least` of them.
    thin: vec2f,
    keep: f32,
    least: f32,
    // How far it bends and its leaves tremble, and how much light goes through them.
    sway: f32,
    shiver: f32,
    through: f32,
    gloss: f32,
}
@group(2) @binding(14) var<uniform> brood: Brood;

// `place`: x and z of the foot, a rank (the higher, the sooner it is left out) and a seed.
struct Sprig {
    @location(0) at: vec3f,
    // Half the width of the ribbon here, to the side this corner lies.
    @location(1) side: vec3f,
    @location(2) normal: vec3f,
    // Bends with the wind 0..1, trembles 0..1, 0 stem and 1 leaf, light left after the
    // others have shaded it.
    @location(3) data: vec4f,
    @location(4) place: vec4f,
}

// `data.z` of a bough's middle line (`shape.rs`), and its twigs.
const NEEDLES = 3.;
const TWIGS = 7.;

struct Grown { at: vec3f, normal: vec3f, seed: f32, fade: vec2f, gone: bool }

fn turned_(v: vec3f, turn: vec2f) -> vec3f {
    return vec3f(v.x * turn.x - v.z * turn.y, v.y, v.x * turn.y + v.z * turn.x);
}

// Gusts that run over the land, 0..1.
fn gusts(xz: vec2f, g: Gale) -> f32 {
    let q = xz - g.way * g.travel;
    let n = noise(vec3f(q * .09, 0.)) * .65 + noise(vec3f(q * .27, 3.)) * .35;
    return smoothstep(.38, .72, n);
}

// How much of a movement of `reach` metres at `at` is shown: one of less than a pixel is
// no movement to the eye, only a twinkle.
fn stirred(reach: f32, at: vec3f) -> f32 {
    return saturate(reach / pixel(at) - 1.);
}

// How far the wind has pushed a corner of a plant `size` high, rooted at `root`.
fn blown(i: Sprig, size: f32, seed: f32, normal: vec3f, root: vec3f) -> vec3f {
    let g = wind();
    let push = clamp(g.gust, 0., 1.) * (.2 + gusts(i.place.xy, g));
    let swing = sin(g.clock * (2. + seed) + seed * 40. + dot(i.place.xy, g.way) * .6);
    let bend = push * (.45 + .12 * swing) * brood.sway * i.data.x * i.data.x * size
        * stirred(.45 * brood.sway * size, root);
    let tremble = sin(g.clock * 11. + seed * 50. + dot(i.at, vec3f(31., 17., 23.)))
        * clamp(g.shiver, 0., 1.) * brood.shiver * i.data.y * size
        * stirred(brood.shiver * size, root);
    let way = g.way * bend;
    return vec3f(way.x, -.5 * bend * bend / max(size, .01), way.y) + normal * tremble;
}

// Where the corner of a plant is; one that is not to be seen collapses into a point.
fn grown(i: Sprig) -> Grown {
    // Places are those of the world; what is drawn counts from the pictures' zero.
    let xz = i.place.xy - vec2f(land.off) * land.cell;
    let d = distance(xz, land.head.xz);
    let thinned = mix(1., brood.least, smoothstep(brood.thin.x, brood.thin.y, d));
    let keep = brood.keep * thinned;
    let alive = saturate((keep - i.place.z) / max(.12 * keep, 1e-4));
    let come = saturate((d - brood.come.x) / max(brood.come.y - brood.come.x, 1e-3));
    let go = saturate((d - brood.go.x) / max(brood.go.y - brood.go.x, 1e-3));
    var out: Grown;
    out.seed = i.place.w;
    out.fade = vec2f(1. - come, 1. - go);
    out.gone = alive <= 0. || come <= 0. || go >= 1.;
    if out.gone { return out; }
    let size = brood.tall * (.7 + .6 * hash1(out.seed)) * (.3 + .7 * alive);
    let angle = fract(out.seed * 7.31) * 2. * PI;
    let turn = vec2f(cos(angle), sin(angle));
    let root = vec3f(xz.x, standing(xz) - .03 * size, xz.y);
    var at = root + turned_(i.at, turn) * size;
    // Where fewer stand, each is broader; none is thinner than a pixel can follow. A bough
    // may be: a far tree would else have no tip.
    let least = select(.9, .45, i.data.z > 1.5);
    var side = turned_(i.side, turn) * size / sqrt(clamp(thinned, .25, 1.));
    let wide = length(side);
    if wide > 1e-6 { side *= max(wide, least * pixel(at)) / wide; }
    out.normal = turned_(i.normal, turn);
    at += side;
    out.at = at + blown(i, size, out.seed, out.normal, root);
    return out;
}

// The light a corner sends to the eye, lit from both sides.
fn greenery(g: Grown, i: Sprig) -> vec3f {
    let jitter = hash1(g.seed + 1.7) - .5;
    let leaf = min(i.data.z, 1.);
    let base = mix(brood.stem, brood.colour, leaf)
        * (1. + .45 * jitter) * vec3f(1. + .25 * (hash1(g.seed + 4.1) - .5), 1., 1. - .2 * jitter);
    let v = normalize(frame.at - g.at);
    var n = normalize(g.normal + vec3f(1e-6));
    if dot(n, v) < 0. { n = -n; }
    let shade_ = i.data.w;
    var sum = base * mix(frame.ground, frame.skylight, n.y * .35 + .65) * shade_;
    if any(frame.sunlight > vec3f(0.)) {
        let seen = sunseen(g.at + frame.sun * .18) * landlit(g.at, 7u, 2.1) * (.4 + .6 * shade_);
        let nl = dot(n, frame.sun);
        let glint = brood.gloss * pow(saturate(dot(n, normalize(v + frame.sun + vec3f(1e-6)))), 30.) * step(0., nl);
        // Through the leaf: from behind, and brightest towards the sun.
        let through = brood.through * leaf
            * (saturate(-nl) * .9 + pow(saturate(dot(-v, frame.sun)), 5.) * 1.4);
        sum += frame.sunlight * seen
            * ((base * saturate(nl * .8 + .2 * step(0., nl)) + base * vec3f(1.4, 1.6, .5) * through) / PI + vec3f(glint * .15));
    }
    for (var k = 0u; k < min(frame.lamps, LAMPS); k++) {
        if !reaches(k, g.at) { continue; }
        let l = lamplist[k];
        let to = l.at - g.at;
        let much = arrives(l, to);
        if much > 1e-4 { sum += base * l.colour * much * (abs(dot(n, normalize(to + vec3f(1e-6)))) * .7 + .3) / PI; }
    }
    sum += plant_glow(brood.number, g.at, i.data.x, g.seed) * mix(.15, 1., leaf);
    return plant_seen(brood.number, g.at, g.seed, sum);
}

// Taken where the triangle covers the pixel: at its middle, outside a thin blade, the
// values would run on past the corners into nonsense.
struct Blade {
    @builtin(position) screen: vec4f,
    @location(0) @interpolate(perspective, centroid) colour: vec3f,
    @location(1) @interpolate(perspective, centroid) far: f32,
    @location(2) @interpolate(flat) fade: vec2f,
    // Of a bough: how far out, from its middle line -1..1; z: 1 where it bears needles.
    @location(3) @interpolate(perspective, centroid) bough: vec3f,
}

@vertex fn sprout(i: Sprig) -> Blade {
    let g = grown(i);
    if g.gone { return Blade(vec4f(0., 0., -1., 1.), vec3f(0.), 0., g.fade, vec3f(0.)); }
    let colour = min(hazed(fogged(greenery(g, i), g.at), g.at), vec3f(200.));
    let bough = vec3f(i.data.y * 2., i.data.z - NEEDLES, step(1.5, i.data.z));
    return Blade(placed(g.at), colour, squeeze(distance(g.at, frame.at)), g.fade, bough);
}

struct Sown { @location(0) colour: vec4f, @builtin(sample_mask) mask: u32 }

// The lowest share `w` of the pixel's samples, rounded one way or the other by `turn`.
fn below(w: f32, turn: f32) -> u32 {
    let many = f32(land.samples);
    return (1u << u32(clamp(floor(w * many + turn), 0., many))) - 1u;
}

// How much of a bough there is at `b` (`conifer` in `shape.rs`): twigs to both sides of its
// middle, aslant and with air between, shorter towards its tip.
//
//   ╲╲╲╲╲╲╲
//   ════════►   share
//   ╱╱╱╱╱╱╱
fn needled(b: vec3f) -> f32 {
    let off = abs(b.y);
    let along = b.x * TWIGS - off * 2.2;
    let wide = fwidth(along);
    let comb = abs(fract(along) - .5) * 2.;
    let cover = 1.05 - .75 * off;
    let sharp = saturate((cover - comb) / max(wide * 2., .08) + .5);
    // Finer than the pixels: what is left is dense.
    return max(mix(sharp, 1., smoothstep(.55, 1.3, wide)), 1. - smoothstep(.06, .12, off));
}

// Where one mesh gives way to another, each takes the samples the other leaves.
@fragment fn leaf_paint(b: Blade) -> Sown {
    let turn = dither(b.screen.xy);
    var mask = below(b.fade.y, turn) & ~below(b.fade.x, turn);
    let cover = needled(b.bough);
    if b.bough.z > .5 { mask &= below(cover, turn); }
    return Sown(vec4f(b.colour, b.far), mask);
}

@vertex fn sprout_throw(i: Sprig) -> @builtin(position) vec4f {
    let g = grown(i);
    if g.gone { return vec4f(0., 0., -1., 1.); }
    return light.see * vec4f(g.at, 1.);
}
