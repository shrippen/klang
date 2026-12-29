// Under water: light in threads over the sand, fish going round, bubbles rising.
const FISH = 1.;
const WEED = 2.;

fn bend(at: vec3f, c: Corner) -> vec3f {
    if c.stuff.z == WEED {
        let up = max(at.y - c.home.y, 0.);
        let sway = sin(clock() * 1.4 + c.home.x * 2.1 + up * 1.7) * up * up * (.05 + .08 * frame.own[2].z);
        return at + vec3f(sway, 0., sway * .4);
    }
    if c.stuff.z != FISH { return at; }
    // home: the middle of the way round (xyz), and how far along it (w).
    let turn = c.home.w + clock() * (.22 + .03 * fract(c.home.w * 7.));
    let wide = 1.6 + fract(c.home.w * 3.7) * 1.4;
    let ahead = vec2f(-sin(turn), cos(turn) * .5);
    let way = normalize(ahead);
    var local = at;
    // The tail beats.
    local.z += sin(clock() * 7. + c.home.w * 9. - local.x * 9.) * .06 * smoothstep(.1, -.4, local.x);
    let turned = vec3f(local.x * way.x - local.z * way.y, local.y, local.x * way.y + local.z * way.x);
    let middle = c.home.xyz + vec3f(cos(turn) * wide, sin(turn * 2.3) * .15, sin(turn) * wide * .5);
    return middle + turned;
}

fn sky(way: vec3f) -> vec3f {
    let s = max(dot(way, frame.sun), 0.);
    return gradient(way) + vec3f(1., .96, .85) * (pow(s, 600.) * 12. + pow(s, 12.) * .35);
}

// Bubbles in three columns.
fn spark(i: u32) -> Spark {
    let column = f32(i % 3u);
    let n = f32(i) * 13.7;
    let rise = fract(hash1(n) + clock() * (.09 + .04 * hash1(n + 1.)));
    let foot = vec3f(-2.6 + column * 2.5, -5., -6.5 - column * .7);
    let wobble = vec3f(sin(clock() * 3. + n), 0., cos(clock() * 2.3 + n)) * .08 * rise;
    let size = (.008 + .022 * hash1(n + 2.)) * (.7 + .6 * frame.own[2].w) * (.6 + rise);
    return Spark(foot + wobble + vec3f(0., rise * 4.8, 0.), size, vec3f(.5, .85, 1.) * .5 * (1. - rise));
}

fn liquid(w: u32) -> Liquid {
    var l = Liquid();
    l.waves[0] = roll(vec2f(1., .3), 5., (.07 + .02 * frame.own[2].z));
    l.waves[1] = roll(vec2f(-.4, 1.), 2.6, .035);
    l.waves[2] = roll(vec2f(.8, -.7), 1.3, .014);
    l.ripple = vec2f(.12 + .08 * frame.own[2].w, clock() * .2);
    l.rings = rings();
    l.absorb = vec3f(.3, .085, .055);
    l.murk = vec3f(.001, .024, .048) * (.85 + .3 * frame.own[2].y);
    l.web = vec2f(.95, clock() * (.55 + .2 * frame.own[2].z));
    return l;
}

fn water_shows(w: u32, at: vec3f) -> f32 { return 1.; }
fn foam(w: u32, at: vec3f, deep: f32) -> f32 { return 0.; }
