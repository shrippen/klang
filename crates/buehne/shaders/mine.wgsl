// Mine.

fn mine_bend(at: vec3f, c: Corner, x: f32, w: f32) -> vec3f {
    var p = at;
    let k = hash1(c.hub.x * 3.7 + c.hub.y * 11.3 + c.hub.z * 5.1);
    let gone = 1. - w;
    if c.home.z == 1. {
        // Rock: pieces shrink, turn and drift away from the tunnel.
        let hub = vec3f(x, c.hub.yz);
        let out = normalize(vec3f((k - .5) * .6, hub.y - 2., hub.z + 7.) + 1e-3);
        let loose = smoothstep(0., .8, gone * (.75 + .5 * k));
        var d = (p - hub) * (1. - smoothstep(.25, 1., loose));
        let a = loose * (k - .5) * 5. + loose * sin(frame.own[0].w * .3 + k * 20.) * .3;
        let xy = turn2(a) * d.xy;
        d = vec3f(xy, d.z);
        // On a deep beat the walls breathe a hand's breadth.
        let push = .10 * heard(.08, abs(hub.z) * .01) * w;
        return hub + d + out * (loose * loose * (7. + 26. * k) + push);
    }
    if c.home.z == 2. {
        // A lantern swings from its beam.
        let top = 4.4;
        let a = .10 * sin(frame.own[0].w * 1.7 + c.home.w) * (.4 + frame.sound.y);
        let xy = turn2(a) * vec2f(p.x - x, p.y - top);
        p = vec3f(x + xy.x, top + xy.y, p.z);
    }
    // No timber or lantern inside a station's hall.
    let two = frame.own[7];
    let hall = min(abs(x - two.x), abs(x - two.y)) < 24. && at.z > -8.5 && at.y > -1.5;
    let sunk = select(smoothstep(.1, .75, gone), 1., hall);
    p.y -= sunk * sunk * (14. + 20. * k);
    return p;
}

// The beat's glimmer in veins and crystals, `along` metres of the track. Moving: crests run
// along the tunnel, 12 m on per beat. Standing: every second stretch of 12 m on each beat.
//
//   crystal ··~~##~~··············~~##~~·· crystal      ## crest, 24 m apart, ->
fn glimmer(along: f32) -> f32 {
    let wave = .5 + .5 * cos(2. * PI * (frame.beat.z * .5 - along / 24.));
    let crest = wave * wave * wave * saturate(frame.sound.w * 2. + frame.beat.x * 4.);
    return mix(pulse(along / 12.), crest, moves());
}

fn rock(p: Point, plain: Stuff) -> Stuff {
    var s = plain;
    let q = vec3f(p.at.x + frame.own[0].y, p.at.yz);
    let layers = noise(vec3f(q.x * .25, q.y * 2.4 + noise(q * .6) * 2., q.z * .25));
    let big = fbm(q * .8);
    // Cracks between the stones: dark lines where the noise crosses its middle.
    let crack = smoothstep(.0, .09, abs(noise(q * vec3f(1.7, 3.1, 1.7) + 7.) - .5));
    // Beds of brown stone, grey slate and rust, tilted through the rock.
    let bed = noise(vec3f(q.x * .07, q.y * .55 + q.x * .12, q.z * .07) + 5.);
    var stone = mix(vec3f(.22, .17, .12), vec3f(.15, .19, .23), smoothstep(.34, .48, bed));
    stone = mix(stone, vec3f(.28, .13, .07), smoothstep(.6, .7, bed));
    s.colour = stone * (.4 + 1.4 * big * big + .6 * smoothstep(.45, .6, layers)) * (.72 + .28 * crack);
    s.normal = uneven(uneven(uneven(p.normal, q * .8, 1.6), q * 2.6, 1.1), q * 9., .4);
    // Wet where water runs down.
    let water = smoothstep(.56, .68, noise(vec3f(q.x * .7, q.y * .12, q.z * .7)));
    s.colour *= 1. - .35 * water;
    s.rough = mix(.8, .2, water);
    // A vein of ore, only here and there.
    let ore = abs(noise(q * vec3f(.3, .7, .3) + 30.) - .5);
    let rich = noise(q * .2 + 11.);
    let vein = smoothstep(.014, .002, ore) * smoothstep(.64, .76, rich);
    s.colour = mix(s.colour, vec3f(.8, .55, .18), vein);
    s.metal = vein * .9;
    s.rough = mix(s.rough, .25, vein);

    // A faint light from above and the side, whatever lamps the quality leaves: the rock
    // keeps its shape.
    let slope = saturate(dot(s.normal, vec3f(-.4, .65, .65)));
    s.glow = s.colour * slope * slope * slope * .16;
    // A rough sound: a harsher grain. A drop: the whole rock shows.
    s.colour *= mix(1., .4 + 1.2 * big, .7 * frame.course.w);
    s.glow += s.colour * glory() * .12;
    // The ore answers the middle of the sound.
    s.glow += vec3f(1., .5, .1) * vein * (.03 + .2 * heard(.45, length(p.at) * .012));
    // The beat glimmers through the veins and their wider seams.
    let seam = smoothstep(.11, 0., ore) * smoothstep(.38, .62, rich);
    s.glow += vec3f(1., .55, .18) * (vein * .45 + seam * .22) * glimmer(q.x);
    // Highs: the wet rock glints in single grains, other ones on each beat.
    let cell = q * 5.;
    let grain = step(.95, hash3(floor(cell) + counted())) * smoothstep(.55, .2, length(fract(cell) - .5));
    s.glow += vec3f(.5, .7, .9) * grain * water * (.12 * frame.sound.z + .65 * frame.hits.z);
    return s;
}

fn crystal(p: Point, plain: Stuff) -> Stuff {
    var s = plain;
    let v = normalize(frame.at - p.at);
    let edge = pow(1. - saturate(dot(p.normal, v)), 2.);
    // Every cluster sings one band; the light climbs in it.
    let much = heard(.25 + .6 * p.stuff.w, length(p.at) * .012);
    let climb = smoothstep(much * 1.3 + .1, much * 1.3 - .4, p.raw.y + .5);
    var inner = .4 + .6 * noise(p.raw * vec3f(9., 4., 9.) + p.stuff.w * 50.);
    // A rough sound: harder facets.
    inner = mix(inner, inner * inner * 1.8, frame.course.w);
    // Bright sound, colder light.
    let hue = mix(p.tint.rgb, vec3f(.45, .65, .9), .5 * frame.course.z);
    s.glow = hue * (.10 + (1.1 * climb + .8 * edge) * (.12 + 2.8 * much) * inner);
    // A build lights them one after another, from the left.
    let turn = smoothstep(-20., 16., p.at.x);
    let built = smoothstep(turn, turn + .15, frame.course.y * 1.15);
    let beat_ = glimmer(p.at.x + frame.own[0].y);
    s.glow *= (1. - .55 * frame.course.x) * (1. + .7 * beat_ + .4 * frame.hits.y + glory());
    s.glow += hue * (.5 * built + .5 * frame.hits.z * edge) * inner;
    return s;
}
