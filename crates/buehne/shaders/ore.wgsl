// The mine's gold: where it lies in the rock at `q`. A seam, broken into pieces of unlike
// thickness, with groups of nuggets beside it, each in a crack of its own:
//
//   seam  ░░▓▓▓░░▒░░░░▓▓░░░░░▓▓▓▓▓▒░░░     ▓ thick  ▒ thin  ░ rock
//   beside    ·  ▪▪ ·            ·▪  ·      nuggets

struct Ore {
    // Bare metal, the dark crack around it, and the wider seam it all lies in (speckled).
    gold: f32,
    crack: f32,
    seam: f32,
    // Lighter and darker facets of the metal, 0..1.
    facet: f32,
}

// Noise of `f` cells a metre (`ringed`), for a pixel `wide` metres: finer than the pixel, only its
// mean is left, which does not glitter.
fn fine(p: vec3f, f: f32, wide: f32) -> f32 {
    return mix(ringed(p, RING * f), .5, saturate(wide * f * 2.5 - .4));
}

fn ore_at(q: vec3f, wide: f32) -> Ore {
    let rich = ringed(q * .2 + 11., RING * .2);
    let here = smoothstep(.62, .74, rich);
    if rich < .38 { return Ore(0., 0., 0., 0.); }

    // Ragged edges, and a thickness that swells and fades.
    let grain = fine(q * 8. + 9., 8., wide);
    let line = abs(ringed(q * vec3f(.3, .7, .3) + 30., RING * .3) - .5) + (grain - .5) * .014;
    let swell = ringed(q * vec3f(2.1, 2.9, 2.1) + 5., RING * 2.1);
    let half_ = .002 + .036 * smoothstep(.45, .85, swell);
    // Edges no sharper than a pixel.
    let soft = wide * .2;
    // Broken where the rock has moved.
    let broken = smoothstep(.49 - soft, .56 + soft, ringed(q * 1.7 + 3., RING * 1.7));
    let vein = smoothstep(half_ + soft, half_ * .45 - soft, line) * broken;
    let near = smoothstep(.075, .02, line);
    let clumps = ringed(q * 5.5 + 17., RING * 5.5);
    let blur = wide * 5.;
    let nugget = smoothstep(.68 - blur * .5, .76 + blur, clumps) * near;
    let gold = max(vein, nugget) * here;

    let around = max(smoothstep(half_ * 2.6 + .008 + soft, half_ - soft, line) * broken,
        smoothstep(.6 - blur * .5, .7 + blur, clumps) * near);
    let crack = saturate(around * here - gold);
    let speckle = smoothstep(.45 - blur, .7 + blur, grain);
    let seam = smoothstep(.11, 0., line) * smoothstep(.38, .62, rich) * (.3 + 1.4 * speckle) * (.4 + .8 * broken);
    let facet = smoothstep(.3, .7, fine(q * 7. + 1., 7., wide));
    return Ore(gold, crack, seam, facet);
}
