// Draft only: the surfaces of the four styles. `home.w` is material + 16 * style.

const studio_wet = 0.;

fn studio_bend(at: vec3f, c: Corner, x: f32, w: f32) -> vec3f { return at; }

// Materials, as `Mat` of `studio/kit.rs`.
const M_PLASTER = 0u;
const M_TIMBER = 1u;
const M_ROOF = 2u;
const M_STONE = 3u;
const M_BARK = 4u;
const M_LEAF = 5u;
const M_METAL = 6u;
const M_GLASS = 7u;

fn fine_surface(p: Point, plain: Stuff, mat: u32) -> Stuff {
    var s = plain;
    let q = p.raw;
    let broad = fbm(q * 1.7 + 3.);
    let grain_ = noise(q * 38.);
    var c = s.colour * (.72 + .56 * broad) * (.88 + .24 * grain_);
    var n = uneven(p.normal, q * 24., 1.2);
    switch mat {
        case M_PLASTER: {
            // Rain streaks and dirt that climbs from the ground.
            let streak = smoothstep(.5, .85, noise(vec3f(q.x * 9., q.y * .7, q.z * 9.)));
            c *= 1. - .25 * streak;
            c = mix(c, c * vec3f(.55, .5, .4), smoothstep(1.3, .3, q.y + (broad - .5)));
        }
        case M_TIMBER: {
            let lines = noise(vec3f(q.x * 46., q.y * 2.5, q.z * 46.));
            c *= .6 + .8 * lines;
            n = uneven(p.normal, vec3f(q.x * 40., q.y * 3., q.z * 40.), 2.);
        }
        case M_STONE: {
            c *= .7 + .6 * noise(q * 9.);
            n = uneven(p.normal, q * 7., 4.);
            let moss = smoothstep(.45, .75, noise(q * 3.) + .5 * p.normal.y - .25);
            c = mix(c, vec3f(.04, .075, .022) * (.6 + grain_), moss * .85);
        }
        case M_BARK: {
            let ridge = noise(vec3f(q.x * 22., q.y * 3.5, q.z * 22.));
            c *= .45 + 1.1 * ridge;
            n = uneven(p.normal, vec3f(q.x * 20., q.y * 3., q.z * 20.), 5.);
        }
        case M_ROOF: {
            let moss = smoothstep(.62, .8, noise(q * 2.4 + 9.));
            c = mix(c, vec3f(.05, .07, .025), moss * .7);
        }
        default: {
            // Cloth and the like: a weave.
            c *= .92 + .16 * noise(q * 90.);
        }
    }
    s.colour = c;
    s.normal = n;
    s.rough = saturate(s.rough + (grain_ - .5) * .3);
    return s;
}

fn diorama_surface(p: Point, plain: Stuff, mat: u32) -> Stuff {
    var s = plain;
    let q = p.raw;
    // Painted by hand: darker towards the foot, brush strokes, the edges and tops brushed
    // lighter.
    let brush = noise(vec3f(q.x * 7., q.y * 16., q.z * 7.)) * .6 + noise(q * 2.3) * .4;
    let up = smoothstep(-.1, 2.6, q.y);
    var c = s.colour * (.62 + .48 * up) * (.8 + .4 * brush);
    let m = max(max(abs(p.normal.x), abs(p.normal.y)), abs(p.normal.z));
    let edge = 1. - smoothstep(.82, .98, m);
    let warm = vec3f(1., .86, .6);
    c = mix(c, c * 1.7 + warm * .045, edge * .65 * step(.3, brush));
    c = mix(c, c * 1.45 + warm * .02, saturate(p.normal.y) * smoothstep(.45, .7, brush));
    // Cool in the shade, as a painter would.
    c = mix(c, c * vec3f(.75, .8, 1.15), saturate(-p.normal.y + .1));
    s.colour = c;
    s.normal = p.normal;
    return s;
}

fn paper_surface(p: Point, plain: Stuff, mat: u32) -> Stuff {
    var s = plain;
    let q = p.raw;
    let fibre = noise(vec3f(q.x * 60., q.y * 140., 0.)) - .5 + noise(vec3f(q.x * 150., q.y * 50., 4.)) - .5;
    var c = s.colour * (1. + fibre * .16) * (.9 + .2 * noise(q * 1.4));
    // The cut edge shows the card's pale core.
    let cut_ = 1. - smoothstep(.3, .7, abs(p.normal.z));
    c = mix(c, vec3f(.62, .55, .42), cut_ * .85);
    s.colour = c;
    s.normal = uneven(p.normal, q * 30., .7);
    return s;
}

fn studio_look(p: Point, plain: Stuff) -> Stuff {
    var s = plain;
    let code = u32(max(p.home.w, 0.) + .5);
    if p.home.w > 254. {
        // The floor.
        let q = vec3f(p.at.x + frame.own[0].y, p.at.y, p.at.z);
        let patchy = smoothstep(.4, .65, ringed(q * .35, RING * .35));
        s.colour = mix(s.colour, vec3f(.07, .095, .03), patchy * .7);
        s.colour *= .75 + .5 * ringed(q * 1.6, RING * 1.6);
        return s;
    }
    let mat = code % 16u;
    let style = code / 16u;
    if mat == M_GLASS {
        s.glow = plain.colour * p.stuff.y * (.55 + .12 * noise(p.raw * 5.) + .1 * frame.sound.x);
        s.colour = plain.colour * .15;
        return s;
    }
    switch style {
        case 0u: { return fine_surface(p, s, mat); }
        case 1u: { return diorama_surface(p, s, mat); }
        case 2u: { s.normal = p.normal; }
        default: { return paper_surface(p, s, mat); }
    }
    return s;
}

fn studio_air(way: vec3f) -> vec3f {
    let y = max(way.y, 0.);
    var c = mix(vec3f(.55, .48, .42), vec3f(.22, .34, .55), smoothstep(0., .18, y));
    return mix(c, vec3f(.06, .12, .3), smoothstep(.15, .55, y));
}

fn studio_sky(way: vec3f) -> vec3f { return studio_air(way); }
fn studio_glance(way: vec3f) -> vec3f { return studio_air(vec3f(way.x, abs(way.y), way.z)); }
fn studio_spark(g: Grain) -> vec3f { return vec3f(0.); }
fn studio_drift(spark_: Spark, g: Grain) -> Spark {
    var s = spark_;
    s.size = 0.;
    return s;
}
