fn gale(way: vec2f, strength: f32) -> Gale {
    let gust = strength * (.35 + .65 * frame.own[0].z);
    return Gale(normalize(way), frame.own[0].y, gust, .25 + .75 * frame.own[0].w, frame.own[0].x);
}

fn grain(p: vec2f, layer: f32) -> f32 {
    let i = vec3f(floor(p), layer * 17.);
    let share = fract(p);
    let f = share * share * (3. - 2. * share);
    return mix(mix(hash3(i), hash3(i + vec3f(1, 0, 0)), f.x), mix(hash3(i + vec3f(0, 1, 0)), hash3(i + vec3f(1, 1, 0)), f.x), f.y);
}
fn planed(p: Point, plain: Stuff) -> Stuff {
    var s = plain;
    let way = u32(p.uv.x + .5);
    var q = select(select(p.raw, p.raw.zxy, way == 2u), p.raw.yzx, way == 1u);
    q += p.uv.y * vec3f(17., 9., 5.);
    // Along the grain and across it: a board's faces turn about the first.
    let f = vec2f(q.x, q.y + q.z * .8);
    // Years as rings that wander, fibres along them, and pores as fine as the eye can follow.
    let wander = sin(f.x * 1.9 + p.uv.y * 40.) * sin(f.x * 4.3 + f.y * 5.) * .5 + .5;
    let rings = grain(vec2f(f.x * .5, f.y * 13. + wander * 1.6), 1.);
    let fibres = grain(f * vec2f(2.6, 70.), 2.);
    let seen = saturate(1.6 - pixel(p.at) * 700.);
    var pores = .5;
    if seen > 0. { pores = mix(.5, grain(f * vec2f(14., 420.), 3.), seen); }
    s.colour *= .62 + .5 * smoothstep(.3, .8, rings) + .36 * (fibres - .5) + .2 * wander;
    s.colour *= 1. - .3 * smoothstep(.62, .8, pores);
    s.rough = saturate(s.rough + .16 * (fibres - .5) + .1 * (pores - .5));
    // The cup's soft shadow on the table, away from the lamp: the same in every quality.
    if abs(p.at.y - CUP.y) < .004 {
        let off = (p.at.xz - CUP.xz - vec2f(-.11, 0.)) / vec2f(1.8, 1.);
        s.colour *= 1. - .6 * (1. - smoothstep(.03, .13, length(off)));
    }
    return s;
}
fn shown(p: Point) -> vec3f {
    let v = normalize(frame.at - p.at);
    let n = normalize(p.normal);
    return normalize(n - v * min(dot(n, v), 0.));
}
// own[2]: warmth of the light, snow in the air, hush, metres the cup floats
// own[3]: how the lamp and the curtains hang (radians), gallery, in the air, share of the song
// own[4..6]: colour of the sky above, at its rim, of its clouds (w: how closed)
// own[7]: the train's place; own[8..11]: its rows (world to cabin)
const CUP = vec3f(-.5, -.9, -1.55);

fn aboard(p: vec3f) -> vec3f { let q = vec4f(p, 1.); return vec3f(dot(frame.own[8], q), dot(frame.own[9], q), dot(frame.own[10], q)); }
fn outward(p: vec3f) -> vec3f { return frame.own[8].xyz * p.x + frame.own[9].xyz * p.y + frame.own[10].xyz * p.z; }

fn bend(at: vec3f, c: Corner) -> vec3f {
    if c.home.y >= 0. { return at; }
    var off = vec3f(0.);
    if c.stuff.z < .5 && length(c.raw.xz - CUP.xz) < .095 && c.raw.y > CUP.y - .001 && c.raw.y < CUP.y + .12 { off.y = frame.own[2].w; off.x = frame.own[2].w * .25 * sin(frame.own[2].w * 9.); }
    if u32(c.stuff.z + .5) == 2u {
        let down = max(.95 - c.raw.y, 0.);
        off.x += sin(frame.own[3].x) * down * .3;
        off.y += (1. - cos(frame.own[3].x)) * down * .5;
    }
    return at + outward(off);
}

fn surface(p: Point) -> Stuff {
    let base = p.tint.rgb * p.paint;
    var s = Stuff(base, p.tint.w, p.stuff.x, base * p.stuff.y, p.normal);
    let look = u32(p.stuff.z + .5);
    if p.home.y < 0. {
        if look == 13u { s = planed(p, s); }
        if look == 2u { s.colour *= 1.7; }
        if look == 6u { s.glow *= .75 + .5 * frame.sound.x; }
        s.glow *= p.open;
        s.normal = shown(p);
        return s;
    }
    // Stone, timber, steel out there; `seed`: the beat it belongs to.
    if look == 50u { let n = fbm(p.at * 1.3) * .6 + fbm(p.at * 9.) * .4; s.colour *= .45 + 1.1 * n; s.normal = normalize(p.normal + (n - .5) * .5); }
    if look == 51u {
        // A lantern on its beat.
        let ago = frame.own[1].w - p.stuff.w;
        let lit = exp(-max(ago, 0.) * .9) * step(0., ago + .02);
        s.glow = base * (.5 + 9. * lit);
    }
    if look == 52u { s.glow = base * p.stuff.y; }
    return s;
}

fn sheet(p: Point) -> vec4f {
    let u = p.raw.xy;
    let v = normalize(aboard(p.at) - aboard(frame.at));
    let slant = u.x + u.y * .35;
    var g = vec3f(.5, .6, .8) * (smoothstep(.12, 0., abs(slant + .75)) + smoothstep(.04, 0., abs(slant + .5))) * .006;
    return vec4f(g, .012);
}

fn drifting(way: vec3f, cover: f32) -> f32 {
    let at = way.xz / (max(way.y, 0.) + .1);
    let p = vec3f(at * 1.1 + frame.own[7].xz * .0004 + vec2f(frame.own[0].x * .012, 0.), frame.own[0].x * .01);
    let n = fbm(p) + .35 * fbm(p * 3.1) - .17;
    return smoothstep(cover, cover + .28, n) * smoothstep(.0, .14, way.y);
}
// Mountains beyond the land: three rows of them around the horizon.
fn far_rows(way: vec3f, sky_: vec3f) -> vec3f {
    let flat_ = max(length(way.xz), 1e-3);
    let up = way.y / flat_;
    let round_ = way.xz / flat_;
    var c = sky_;
    for (var i = 0; i < 3; i++) {
        let f = f32(i);
        let q = vec3f(round_ * (5. + f * 2.7) + f * 11. + frame.own[7].xz * (.00006 + .00009 * f), f);
        let crest = 1. - abs(noise(q) * 2. - 1.);
        let fine = 1. - abs(noise(q * 3.7) * 2. - 1.);
        let top = .03 + (.13 - .03 * f) * crest * crest + .028 * fine + .012 * noise(q * 13.);
        let here = smoothstep(top + .0016, top - .0016, up);
        let hazed = mix(frame.own[4].rgb * .55, frame.fog, .82 - .2 * f);
        let snow = smoothstep(.055, .12, top + .04 * noise(q * vec3f(9., 9., 1.) + up * 60.) - .04) * smoothstep(top - .09, top, up);
        let day = saturate(dot(normalize(vec3f(round_.x, .4, round_.y)), -frame.sun) * .5 + .6);
        c = mix(c, hazed + snow * (frame.sunlight * .05 + .04) * day, here);
    }
    return mix(c, frame.fog, smoothstep(.02, -.03, up));
}
fn sky(way: vec3f) -> vec3f {
    let up = max(way.y, 0.);
    let s = max(dot(way, frame.sun), 0.);
    var colour = mix(frame.own[5].rgb, frame.own[4].rgb, pow(up, .5));
    colour += frame.sunlight * (pow(s, 6.) * .05 + pow(s, 90.) * .16);
    let cloud = drifting(way, frame.own[6].w);
    colour = mix(colour, frame.own[6].rgb + frame.sunlight * .14 * pow(s, 4.), cloud * .85);
    colour += frame.sunlight * smoothstep(.9994, .9998, s) * 7. * (1. - cloud);
    return far_rows(way, colour);
}
fn glance(way: vec3f) -> vec3f { return mix(frame.own[5].rgb, frame.own[4].rgb, sqrt(max(way.y, 0.))) * .8; }

// Pollen in the valley, snow on the ridge: it stands in the world, the train goes through.
fn spark(i: u32) -> Spark {
    let n = f32(i);
    let r = vec3f(hash1(n), hash1(n + .31), hash1(n + .67));
    let snow = frame.own[2].y;
    let box_ = vec3f(44., 18., 44.);
    let fall = vec3f(frame.own[0].y * .5, -frame.own[0].x * mix(.15, 1.6, snow), frame.own[0].y * .2);
    var at = fract(r + (fall - frame.at) / box_) - .5;
    var s: Spark;
    s.at = frame.at + at * box_;
    let inside = aboard(s.at);
    let there = step(r.x * .999, max(snow, .06)) * select(1., 0., inside.z > -2.4 && inside.z < 2.2 && abs(inside.x) < 14.);
    s.size = mix(.014, .035, snow) * (.6 + .8 * r.y) * there;
    s.colour = (frame.skylight * 1.6 + frame.sunlight * .22) * mix(.5, 1., snow);
    return s;
}

fn ground(s: Soil) -> Stuff {
    let p = s.at;
    let fine = fbm(p * .55);
    let broad = fbm(p * .012);
    let late = frame.own[3].w;
    let lush = mix(vec3f(.07, .15, .025), vec3f(.2, .25, .05), smoothstep(.35, .7, broad + fine * .4 - .2));
    let dry_ = mix(vec3f(.16, .12, .035), vec3f(.3, .2, .06), smoothstep(.3, .7, broad + fine * .4 - .2));
    let turf = mix(lush, dry_, smoothstep(60., 170., p.y + (broad - .5) * 80.));
    var colour = turf * (.75 + .5 * fine) * mix(.5, 1., smoothstep(20., 60., s.far));
    let strata = noise(vec3f(p.y * .16 + fbm(p * .02) * 3., p.x * .006, p.z * .006));
    let rock = mix(vec3f(.085, .08, .08), vec3f(.29, .25, .22), strata) * (.6 + .75 * fine)
        * mix(.55 + .9 * noise(vec3f(p.x * .7, p.y * 2.6 + fine * 3., p.z * .7)), 1., smoothstep(60., 200., s.far));
    let bare = smoothstep(.2, .36, s.slope + (fine - .5) * .2 + smoothstep(170., 330., p.y) * .3);
    colour = mix(colour, rock, bare);
    let snow = smoothstep(165., 235., p.y + (fbm(p * .03) - .5) * 110. + s.hollow * 30.)
        * smoothstep(.6, .33, s.slope + (fine - .5) * .25);
    colour = mix(colour, vec3f(.8, .84, .92), snow);
    let wood = s.cover * smoothstep(600., 900., s.far);
    colour = mix(colour, vec3f(.018, .05, .035) * (.6 + .8 * noise(p * .13)), wood);
    var n = s.normal;
    let near = 1. - smoothstep(150., 700., s.far);
    let rough_ = vec3f(fbm(p * .09 + 7.) - .5, 0., fbm(p * .09 + 19.) - .5) + vec3f(fbm(p * .5 + 7.) - .5, 0., fbm(p * .5 + 19.) - .5) * 1.6 * bare;
    n = normalize(n + rough_ * (bare * 1.5 * near + .22));
    return Stuff(colour, mix(.95, .55, snow), 0., vec3f(0.), n);
}
fn wind() -> Gale { return gale(vec2f(1., .35), .75); }
fn plant_glow(k: u32, at: vec3f, tip: f32, seed: f32) -> vec3f {
    if k != 1u { return vec3f(0.); }
    return vec3f(.3, .26, .3) * frame.own[1].x * step(.85, fract(seed * 13.7 + floor(frame.own[1].w) * .25)) * tip;
}
