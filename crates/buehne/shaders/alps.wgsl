// The alps: the sky, the ground and the wind of the ride's mountain way, and what is built
// along it. The carriage's surfaces are those of the ride (`aboard.wgsl`).
//
//   own[0]  the clock of the music, metres the gusts have run, bass, highs
//   own[1]  beat, swell, mids, beats counted
//   own[2]  the picture's zero in the world, x and z: positions count from it, patterns
//           from the world, so that they stay put when it moves
//
// `LOOK_*`, `ALPS_*`, `CUP` and `COVER` are written by `ride/alps/mod.rs`.

fn sky(way: vec3f) -> vec3f {
    let up = max(way.y, 0.);
    let s = max(dot(way, frame.sun), 0.);
    var colour = mix(vec3f(.62, .66, .76), vec3f(.1, .24, .58), pow(up, .55));
    colour += vec3f(1., .6, .32) * (pow(s, 6.) * .35 + pow(s, 80.) * .7);
    let cloud = drifting(way, .52);
    colour = mix(colour, vec3f(1.02, .87, .8) + vec3f(.4, .22, .05) * pow(s, 4.), cloud * .8);
    return colour + vec3f(1., .85, .6) * smoothstep(.9996, .9999, s) * 20.;
}
fn glance(way: vec3f) -> vec3f { return mix(vec3f(.58, .62, .72), vec3f(.14, .28, .6), max(way.y, 0.)); }
fn spark(i: u32) -> Spark { return Spark(vec3f(0.), 0., vec3f(0.)); }

fn gale(way: vec2f, strength: f32) -> Gale {
    let gust = strength * (.35 + .65 * frame.own[0].z);
    return Gale(normalize(way), frame.own[0].y, gust, .25 + .75 * frame.own[0].w, frame.own[0].x);
}
fn wind() -> Gale { return gale(vec2f(1., .35), .75); }

// Soft clouds high up, drifting with the gusts: 0..1 where `way` looks.
fn drifting(way: vec3f, cover: f32) -> f32 {
    let at = way.xz / (max(way.y, 0.) + .12);
    let p = vec3f(at * 1.3 + vec2f(frame.own[0].y * .004, 0.), 0.);
    let n = fbm(p) + .35 * fbm(p * 3.1) - .17;
    return smoothstep(cover, cover + .28, n) * smoothstep(.0, .12, way.y);
}

// Where `at` lies in the world.
fn afar(at: vec3f) -> vec3f { return at + vec3f(frame.own[2].x, 0., frame.own[2].y); }

// ---- rock -----------------------------------------------------------------------------------

struct Crag { colour: vec3f, normal: vec3f }

// How much of a pattern that repeats `often` times a metre still shows at `p`: finer than
// a few pixels it is gone before it flickers.
// `px`: metres a pixel spans there.
fn shows(px: f32, often: f32) -> f32 { return saturate(1.6 - px * often * 3.); }

// A wall broken into blocks: cells around points scattered one to each square. x: from the
// nearest crack, in squares; yzw: what is this block's own, -0.5..0.5 each. One hash a cell,
// for this runs for every pixel of rock.
fn blocks(q: vec2f, layer: f32) -> vec4f {
    let base = floor(q - .5);
    var near = vec2f(9.);
    var own = vec3f(0.);
    for (var c = 0u; c < 4u; c++) {
        let cell = base + vec2f(f32(c & 1u), f32(c >> 1u));
        let roll = fract(hash3(vec3f(cell, layer)) * vec3f(1., 37.3, 1531.7)) - .5;
        let away = cell + .5 + roll.xy * .7 - q;
        let d = dot(away, away);
        if d < near.x {
            near = vec2f(d, near.x);
            own = roll;
        } else if d < near.y {
            near.y = d;
        }
    }
    return vec4f(sqrt(near.y) - sqrt(near.x), own);
}

// The crack around a block seen `often` to a metre: 1 in it. Never thinner than a pixel.
fn cleft(px: f32, edge: f32, often: f32) -> f32 {
    return 1. - smoothstep(0., max(.045, px * often * 1.5), edge);
}

// Bare rock and scree. Beds one above the other, broken into blocks of three sizes with
// dark cracks between; moss, lichen and loose stones where it lies flat.
//
//   ░░░╱╲░░░░│░░╱  <- a bed, its own tone
//   ▁▁╱▁▁╲▁▁▁▁▁╱  <- its shaded foot
//   ▓▓▓▓│▓▓▓╲▓▓▓     cracks cross it: edges of the blocks
fn crag(p: vec3f, n: vec3f, px: f32) -> Crag {
    // Along the wall and up it: seen from the side it faces most. Bent, so no crack is ruled.
    let sideways = abs(n.x) > abs(n.z);
    let level = select(p.x, p.z, sideways);
    let bent = vec2f(level, p.y) + (grain(vec2f(level, p.y) * .7, 20.) - .5) * vec2f(.8, .5);
    let steep = smoothstep(.92, .68, n.y);
    let a = shows(px, .3) * steep;
    let b = shows(px, 1.) * steep;
    var big = vec4f(1., 0., 0., 0.);
    var mid = big;
    if a > 0. { big = blocks(bent * vec2f(.22, .55), 1.); }
    // Smaller in some of the big blocks than in others: one size everywhere is paving.
    if b > 0. { mid = blocks(bent * vec2f(.75, 1.8) * select(.7, 1.6, big.y > 0.), 2.); }
    let wall = vec2f(p.x * .8 + p.z * .6, p.y);
    let high = p.y + grain(wall * vec2f(.03, .02), 1.) * 11. + grain(wall * vec2f(.3, .25), 2.) * 1.7;
    let id = floor(high / 5.);
    let up = fract(high / 5.);
    let beds = shows(px, .2);
    // One bed goes over into the next without a jagged step.
    let soft = max(.1, px * .4);
    var colour = mix(bed(id - 1.), bed(id), smoothstep(0., soft, up));
    colour = mix(vec3f(.17, .148, .128), colour, beds);
    // Broad patches, seen from far off.
    colour *= .72 + .56 * grain(wall * vec2f(.011, .019), 3.);
    let foot = (1. - smoothstep(soft, .34, up)) * smoothstep(0., soft, up) * beds;
    colour *= 1. - .3 * foot;
    // Every block its own tone, dark down in the cracks; grit on its face.
    let fine = shows(px, 2.8);
    colour *= 1. + big.y * .22 * a + mid.y * .22 * b;
    if fine > 0. { colour *= 1. + fine * (.4 * grain(wall * 3.1, 14.) + .25 * grain(wall * 9., 15.) - .33); }
    // No joint runs on for ever: each fades out along its way.
    let long = cleft(px, big.x, .35) * a * smoothstep(.38, .62, grain(wall * .3, 16.));
    let short = cleft(px, mid.x, 1.3) * b * smoothstep(.45, .7, grain(wall * .9, 17.));
    let cracked = max(long, short);
    colour *= 1. - .55 * cracked;
    // Rust and damp in blotches.
    colour = mix(colour, colour * vec3f(1.28, .96, .74), smoothstep(.55, .75, grain(wall * vec2f(.21, .34), 5.)));
    // Each block leans its own way, along the wall and up.
    let lean = big.yz * a * .6 + mid.yz * b * .5;
    let along = select(vec3f(1., 0., 0.), vec3f(0., 0., 1.), sideways);
    let relief = along * lean.x + vec3f(0., lean.y, 0.);
    var normal = normalize(n - (relief - n * dot(relief, n)) + vec3f(0., -foot * .25, 0.));
    // Where it lies flat: scree, then moss and lichen.
    let scree = smoothstep(.07, .15, 1. - n.y) * (1. - smoothstep(.3, .42, 1. - n.y));
    let stones = shows(px, 2.1);
    if scree > 0. && stones > 0. {
        let one = grain(p.xz * 2.1, 8.);
        colour *= 1. + .5 * (one - .5) * scree * stones;
        normal += vec3f(one - .5, 0., grain(p.xz * 2.1 + 17., 8.) - .5) * .6 * scree * stones;
    }
    // Moss sits on the ledges and in the cracks that face up.
    let flat_ = smoothstep(.55, .85, normal.y);
    let moss = flat_ * smoothstep(.45, .68, grain(p.xz * .3, 9.) + .25 * cracked);
    colour = mix(colour, vec3f(.065, .1, .022) * (.7 + .6 * grain(p.xz * 1.3, 10.)), moss);
    let patches = smoothstep(.72, .84, grain(wall * 1.9 + p.xz * .7, 11.)) * shows(px, 1.9);
    colour = mix(colour, vec3f(.25, .24, .13), patches * (.12 + .12 * flat_));
    return Crag(colour, normalize(normal));
}

// The tone of a bed of rock: greys and browns, some of them rusty.
fn bed(id: f32) -> vec3f {
    let tone = mix(vec3f(.1, .094, .09), vec3f(.25, .218, .18), hash1(id));
    if hash1(id + 9.) > .72 { return mix(tone, vec3f(.22, .14, .09), .6); }
    return tone;
}

// How much snow lies: high up, and where it is not steep.
fn snowed(p: vec3f, slope: f32, hollow: f32, fine: f32) -> f32 {
    // No snow down in the valleys, and no noise asked there.
    if p.y + hollow * 40. < 100. { return 0.; }
    return smoothstep(200., 320., p.y + (fbm(p * .03) - .5) * 190. + hollow * 40.)
        * smoothstep(.62, .35, slope + (fine - .5) * .25);
}

fn ground(s: Soil) -> Stuff {
    let p = afar(s.at);
    let px = pixel(s.at);
    let fine = fbm(p * .55);
    let broad = fbm(p * .012);
    let turf = mix(vec3f(.09, .15, .028), vec3f(.22, .24, .06), smoothstep(.35, .7, broad + fine * .4 - .2));
    // Little light comes down between the blades.
    var colour = turf * (.75 + .5 * fine) * mix(.5, 1., smoothstep(20., 60., s.far));
    let bare = smoothstep(.22, .38, s.slope + (fine - .5) * .2 + smoothstep(110., 260., p.y) * .3);
    var face = s.normal;
    if bare > .004 {
        let rock = crag(p, s.normal, px);
        colour = mix(colour, rock.colour, bare);
        face = normalize(mix(s.normal, rock.normal, bare));
    }
    let snow = snowed(p, s.slope, s.hollow, fine);
    colour = mix(colour, vec3f(.6, .64, .74), snow);
    // Woods too far off to be drawn tree by tree.
    let wood = s.cover * smoothstep(600., 900., s.far);
    colour = mix(colour, vec3f(.018, .05, .035) * (.6 + .8 * noise(p * .13)), wood);
    // Snow covers what is under it.
    var n = normalize(mix(face, s.normal, snow));
    let near = 1. - smoothstep(150., 700., s.far);
    let rough_ = vec3f(noise(p * .13 + 7.) - .5, 0., noise(p * .13 + 19.) - .5);
    n = normalize(n + rough_ * (bare * 1.6 * near + .25));
    return Stuff(colour, mix(.95, .55, snow), 0., vec3f(0.), n);
}

fn plant_glow(k: u32, at: vec3f, tip: f32, seed: f32) -> vec3f { return vec3f(0.); }

// What stands far off is drawn nearer than it is, as the ground is (`land.wgsl`).
fn bend(at: vec3f, c: Corner) -> vec3f {
    let way = at - frame.at;
    let d = length(way);
    if d <= NEARBY { return at; }
    return frame.at + way * (squeeze(d) / d);
}

fn lampglow() -> f32 { return .6 + .8 * frame.sound.x + .2 * frame.hits.x; }

fn surface(p: Point) -> Stuff {
    let base = p.tint.rgb * p.paint;
    var s = Stuff(base, p.tint.w, p.stuff.x, base * p.stuff.y, p.normal);
    let at = afar(p.at);
    switch u32(p.stuff.z + .5) {
        case LOOK_PLANED: { s = planed(p, s, p.raw); }
        case LOOK_CLOTH: {
            let v = normalize(frame.at - p.at);
            s.colour *= 1.7;
            s.glow = s.colour * pow(saturate(1. - abs(dot(normalize(s.normal), v))), 3.) * .2;
        }
        case LOOK_LOW: { s.glow *= lampglow(); }
        case LOOK_POSTER: {
            s.colour = vec3f(.5, .42, .3);
            s.glow = s.colour * .05;
        }
        case ALPS_GRAVEL: {
            let stones = noise(at * 13.);
            s.colour *= .55 + .9 * stones;
            return s;
        }
        case ALPS_STONE: {
            // Courses of squared stones.
            let course = floor(at.y / .7);
            let along = (at.x + at.z) / 1.6 + course * .5;
            let joint = max(smoothstep(.9, 1., abs(fract(at.y / .7) * 2. - 1.)), smoothstep(.95, 1., abs(fract(along) * 2. - 1.)));
            s.colour *= (.75 + .45 * hash3(vec3f(floor(along), course, 3.))) * (1. - .4 * joint) * (.85 + .3 * fbm(at * 2.));
            return s;
        }
        case ALPS_ROCK: {
            let n = normalize(s.normal);
            let fine = fbm(at * .55);
            let lumps = vec3f(fbm(at * .4 + 3.), fbm(at * .4 + 11.), fbm(at * .4 + 23.)) - .5;
            let rock = crag(at, n, pixel(p.at));
            s.normal = normalize(rock.normal + lumps * .5);
            let turf = vec3f(.1, .15, .035) * (.7 + .6 * fine);
            var colour = mix(rock.colour, turf, smoothstep(.55, .8, n.y));
            colour = mix(colour, vec3f(.6, .64, .74), snowed(at, 1. - n.y, 0., fine));
            s.colour = colour;
            return s;
        }
        case ALPS_BOULDER: {
            let mottle = fbm(p.raw * 5. + p.stuff.w * 40.);
            s.colour *= .55 + .9 * mottle;
            let moss = smoothstep(.6, .9, s.normal.y) * smoothstep(.45, .65, fbm(at * .8));
            s.colour = mix(s.colour, vec3f(.065, .1, .022), moss);
            return s;
        }
        case ALPS_LINING: {
            // Rings of the vault and courses of its stones: they flit past the window.
            let along = (at.x + at.z) / 3.;
            let ring = smoothstep(.9, .97, abs(fract(along) * 2. - 1.));
            let course = smoothstep(.86, .98, abs(fract(at.y / .6) * 2. - 1.));
            s.colour *= (.6 + .8 * fbm(at * 1.3)) * (1. - .65 * max(ring, course));
            return s;
        }
        case ALPS_GLOW, ALPS_PAINT, ALPS_PLAIN: { return s; }
        default: {}
    }
    // Aboard: light thrown back reaches no crease either.
    s.glow *= p.open;
    s.normal = shown(p);
    return s;
}

// The window pane: a faint mirror of the room's warmth and two streaks.
fn sheet(p: Point) -> vec4f {
    let u = p.raw.xy;
    let slant = u.x + u.y * .35;
    let streak = smoothstep(.12, 0., abs(slant + .75)) + smoothstep(.04, 0., abs(slant + .5));
    return vec4f(vec3f(.5, .6, .8) * streak * .006, .015);
}
