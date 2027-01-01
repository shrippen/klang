// The alps: the sky, the ground and the wind of the ride's mountain way, and what is built
// along it. The carriage's surfaces are those of the ride (`aboard.wgsl`).
//
//   own[0]  the clock of the music, metres the gusts have run, bass, highs
//   own[1]  beat, swell, mids, beats counted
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

// The rock's colour in its strata.
fn crag(p: vec3f, fine: f32) -> vec3f {
    let strata = noise(vec3f(p.y * .09 + fbm(p * .02) * 3., p.x * .004, p.z * .004));
    // Beds with sharp edges, seen from far too.
    let bed = fract(p.y * .045 + noise(vec3f(p.x * .007, 0., p.z * .007)) * 2.4);
    let edge = smoothstep(.0, .12, bed) * smoothstep(.62, .5, bed);
    return mix(vec3f(.09, .08, .075), vec3f(.27, .23, .2), strata) * (.7 + .6 * fine) * (.89 + .2 * edge);
}

// How much snow lies: high up, and where it is not steep.
fn snowed(p: vec3f, slope: f32, hollow: f32, fine: f32) -> f32 {
    return smoothstep(200., 320., p.y + (fbm(p * .03) - .5) * 190. + hollow * 40.)
        * smoothstep(.62, .35, slope + (fine - .5) * .25);
}

fn ground(s: Soil) -> Stuff {
    let p = s.at;
    let fine = fbm(p * .55);
    let broad = fbm(p * .012);
    let turf = mix(vec3f(.09, .15, .028), vec3f(.22, .24, .06), smoothstep(.35, .7, broad + fine * .4 - .2));
    // Little light comes down between the blades.
    var colour = turf * (.75 + .5 * fine) * mix(.5, 1., smoothstep(20., 60., s.far));
    let bare = smoothstep(.22, .38, s.slope + (fine - .5) * .2 + smoothstep(110., 260., p.y) * .3);
    colour = mix(colour, crag(p, fine), bare);
    let snow = snowed(p, s.slope, s.hollow, fine);
    colour = mix(colour, vec3f(.6, .64, .74), snow);
    // Woods too far off to be drawn tree by tree.
    let wood = s.cover * smoothstep(600., 900., s.far);
    colour = mix(colour, vec3f(.018, .05, .035) * (.6 + .8 * noise(p * .13)), wood);
    var n = s.normal;
    let near = 1. - smoothstep(150., 700., s.far);
    let rough_ = vec3f(fbm(p * .09 + 7.) - .5, 0., fbm(p * .09 + 19.) - .5);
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
            let stones = noise(p.at * 13.);
            s.colour *= .55 + .9 * stones;
            return s;
        }
        case ALPS_STONE: {
            // Courses of squared stones.
            let course = floor(p.at.y / .7);
            let along = (p.at.x + p.at.z) / 1.6 + course * .5;
            let joint = max(smoothstep(.9, 1., abs(fract(p.at.y / .7) * 2. - 1.)), smoothstep(.95, 1., abs(fract(along) * 2. - 1.)));
            s.colour *= (.75 + .45 * hash3(vec3f(floor(along), course, 3.))) * (1. - .4 * joint) * (.85 + .3 * fbm(p.at * 2.));
            return s;
        }
        case ALPS_ROCK: {
            let n = normalize(s.normal);
            let fine = fbm(p.at * .55);
            let lumps = vec3f(fbm(p.at * .4 + 3.), fbm(p.at * .4 + 11.), fbm(p.at * .4 + 23.)) - .5;
            s.normal = normalize(n + lumps * 1.5);
            let turf = vec3f(.1, .15, .035) * (.7 + .6 * fine);
            var colour = mix(crag(p.at, fine), turf, smoothstep(.75, .92, s.normal.y));
            colour = mix(colour, vec3f(.6, .64, .74), snowed(p.at, 1. - n.y, 0., fine));
            s.colour = colour;
            return s;
        }
        case ALPS_LINING: {
            // Rings of the vault and courses of its stones: they flit past the window.
            let along = (p.at.x + p.at.z) / 3.;
            let ring = smoothstep(.9, .97, abs(fract(along) * 2. - 1.));
            let course = smoothstep(.86, .98, abs(fract(p.at.y / .6) * 2. - 1.));
            s.colour *= (.6 + .8 * fbm(p.at * 1.3)) * (1. - .65 * max(ring, course));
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
