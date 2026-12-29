// What a scene's water is made of, and what it says about it (`Scene::waters`). A scene with
// water has, for sheet `w`:
//
//   fn liquid(w: u32) -> Liquid                      how it moves and what it swallows
//   fn foam(w: u32, at: vec3f, deep: f32) -> f32     how much foam at `at`, 0..1; `deep`:
//                                                    metres of water under it
//   fn water_shows(w: u32, at: vec3f) -> f32         how much of the sheet is there at `at`,
//                                                    seen from above: 1 all, 0 none
//
// `Liquid()` is a still, clear mirror. Both see `frame`; only it may move them: give them a
// clock of your own (`own`) that stands in a pause.

struct Liquid {
    // Swells: xy the way they run times their wave number (radians a metre), z their height
    // (m), w their phase (radians; count it down to let them run).
    waves: array<vec4f, 4>,
    // Rings from a drop or a beat: x, z of the middle, z their age (s), w their height (m).
    rings: array<vec4f, 4>,
    // Fine ripples: x how steep (slope), y how far they have drifted (m).
    ripple: vec2f,
    // The pattern of light under water: x how strong (0..1), y its clock (s).
    web: vec2f,
    // Share of the light lost per metre, by colour; and the light of what floats in it.
    absorb: vec3f,
    murk: vec3f,
}

// The pipelines of a scene come with `WATER_N`, `water_at` (xyz the middle) and `water_half`
// (xy half the size along x and z, z the layer of its mirrored picture).

fn water_over(w: u32, at: vec2f) -> bool {
    let i = min(w, 3u);
    return (frame.dry >> i & 1u) == 0u && all(abs(at - water_at[i].xz) <= water_half[i].xy);
}

// A number, or 0: by its bits, so no compiler reasons the test away.
fn tame(v: f32) -> f32 { return select(0., v, (bitcast<u32>(v) & 0x7f800000u) != 0x7f800000u); }
fn tame2(v: vec2f) -> vec2f { return vec2f(tame(v.x), tame(v.y)); }
fn tame3(v: vec3f) -> vec3f { return vec3f(tame(v.x), tame(v.y), tame(v.z)); }
fn tame4(v: vec4f) -> vec4f { return vec4f(tame3(v.xyz), tame(v.w)); }

// The scene's liquid without nonsense.
fn told(w: u32) -> Liquid {
    var l = liquid(w);
    for (var i = 0u; i < 4u; i++) {
        let wave_ = tame4(l.waves[i]);
        l.waves[i] = vec4f(clamp(wave_.xy, vec2f(-60.), vec2f(60.)), clamp(wave_.z, -2., 2.), wave_.w);
        l.rings[i] = tame4(l.rings[i]);
    }
    l.ripple = tame2(l.ripple);
    l.ripple.x = clamp(l.ripple.x, 0., 1.);
    l.web = tame2(l.web);
    l.web.x = clamp(l.web.x, 0., 1.);
    l.absorb = clamp(tame3(l.absorb), vec3f(0.), vec3f(100.));
    l.murk = clamp(tame3(l.murk), vec3f(0.), vec3f(50.));
    return l;
}

// ---- the pattern of light ----------------------------------------------------------------

// Bright threads that meet and part, 0..1, as waves gather light on a floor. `at` in metres;
// it repeats every 2.5 m, bent by a slow noise so it is not seen to.
fn web(at: vec2f, t: f32) -> f32 {
    let bent = at + .35 * vec2f(noise(vec3f(at * .7, 0.)), noise(vec3f(at * .7, 7.)));
    let p = fract(bent * .4) * 2. * PI - 250.;
    var i = p;
    var c = 1.;
    for (var n = 0; n < 4; n++) {
        let tt = t * (1. - 3.5 / f32(n + 1));
        i = p + vec2f(cos(tt - i.x) + sin(tt + i.y), sin(tt - i.y) + cos(tt + i.x));
        c += 1. / max(length(vec2f(sin(i.x + tt), cos(i.y + tt)) / (p * .005)), 1e-3);
    }
    let ridge = 1.17 - pow(abs(c / 4.), 1.4);
    return saturate(pow(abs(ridge), 8.));
}

// What of the light from above arrives at `at`: all of it in the air; under water less with
// the depth, and gathered into threads near the surface.
fn dapple(at: vec3f) -> vec3f {
    for (var w = 0u; w < WATER_N; w++) {
        let deep = water_at[w].y - at.y;
        if deep <= 0. || !water_over(w, at.xz) { continue; }
        let l = told(w);
        var arrives_ = exp(-l.absorb * deep);
        // Fine threads far off would only flicker. A mirrored picture goes without: bent by
        // the waves once more they would crawl like worms.
        let near = (1. - smoothstep(18., 45., distance(at, frame.at))) * (1. - frame.mood.w);
        let strength = l.web.x * smoothstep(0., .3, deep) * exp(-deep * .1) * near;
        if strength > 0. {
            // Where the light that lands here came through the surface.
            let top = at.xz + frame.sun.xz / max(frame.sun.y, .25) * deep;
            arrives_ *= mix(1., .55 + 2.6 * web(top, l.web.y), strength);
        }
        return arrives_;
    }
    return vec3f(1.);
}

// Ragged lace of foam, 0..1, for `foam`: holes that open and close. `at` in metres.
fn lace(at: vec2f, t: f32) -> f32 {
    let a = noise(vec3f(at * 2.3, t * .5));
    let b = noise(vec3f(at * 6.1 + 3., t * .8));
    let ridge = 1. - abs(a + b * .6 - .8) * 2.4;
    return saturate(ridge);
}
