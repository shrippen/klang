// The night globe. own[0]: way to the sun, the eye's height in radii. own[1]: way to the
// chosen place, the pulse of its sound. own[2]: its stations, 1 if a region, 1 if there is
// one. own[3]: way to the middle of the picture (the crosshair).
// Everything on the ball is a sheet measured in pixels of a picture 1080 high.
// `shader.rs` writes the numbers shared with Rust before this.
// The share of the way to the eye that lights are drawn at: they are not cut by the ground.
const NEARER = .96;
// Half sizes of the quads of the crosshair and of the rings around the chosen place.
const CROSS_REACH = 30.;
const PULSE_REACH = 96.;

const WARM = vec3f(1., .57, .22);
const COOL = vec3f(.2, .66, 1.);
const COAST_TINT = vec3f(.16, .30, .46);

fn square(x: f32) -> f32 { return x * x; }
fn globe_px() -> f32 { return frame.size.y / 1080.; }
// 0 high up (the whole ball), 1 close over the ground.
fn globe_close() -> f32 { return saturate((log(FAR_OFF) - log(frame.own[0].w)) / (log(FAR_OFF) - log(CLOSE_BY))); }
fn globe_day(out: vec3f) -> f32 { return smoothstep(-.12, .14, dot(out, frame.own[0].xyz)); }
fn globe_right() -> vec3f { return normalize(vec3f(frame.see[0].x, frame.see[1].x, frame.see[2].x)); }
fn globe_up() -> vec3f { return normalize(vec3f(frame.see[0].y, frame.see[1].y, frame.see[2].y)); }

// Radius of a town's light and of an area's ring, in pixels.
fn town_size(n: f32) -> f32 { return (1.0 + .36 * log2(1. + n)) * mix(.95, 2.1, globe_close()); }
fn area_size(n: f32) -> f32 { return (AREA_BASE + AREA_GROW * log2(1. + n)) * mix(AREA_FAR, AREA_NEAR, globe_close()); }

// Where a corner of a flat thing lies: `reach` pixels around `middle`, `shift` pixels off.
fn facing(middle: vec3f, corner: vec2f, reach: vec2f, shift: vec2f) -> vec3f {
    let at = frame.at + (middle - frame.at) * NEARER;
    let px = pixel(at) * globe_px();
    let off = shift + corner * reach;
    return at + (globe_right() * off.x + globe_up() * off.y) * px;
}

// How far from its light the middle of a name's picture lies: right, left, above, below, then
// the corners (`Side` in labels.rs; CORNER there). The picture has 6 pixels of its own to
// each side of the letters.
fn name_shift(side: u32, gap: f32, wide: f32) -> vec2f {
    let aside = gap + wide - 6.;
    let over = gap + TALL * .3;
    if side == 1u { return vec2f(-aside, 0.); }
    if side == 2u { return vec2f(0., over); }
    if side == 3u { return vec2f(0., -over); }
    if side >= 4u {
        let x = select(1., -1., side >= 6u) * (.7 * gap + wide - 6.);
        let y = select(1., -1., side == 5u || side == 7u) * (.7 * gap + TALL * .3);
        return vec2f(x, y);
    }
    return vec2f(aside, 0.);
}

fn bend(at: vec3f, c: Corner) -> vec3f {
    let kind = c.stuff.z;
    if kind == BALL { return at; }
    if kind == COAST || kind == BORDER {
        let half_ = mix(.8, 1.3, globe_close()) + 1.;
        return at + c.normal * c.uv.x * half_ * pixel(at) * globe_px();
    }
    if kind == TOWN { return facing(c.hub, c.uv, vec2f(town_size(c.home.x) * 5.), vec2f(0.)); }
    if kind == AREA { return facing(c.hub, c.uv, vec2f(area_size(c.home.x) + 4.), vec2f(0.)); }
    if kind == NAME {
        let wide = TALL * c.home.x * .5;
        return facing(c.hub, c.uv, vec2f(wide, TALL * .5), name_shift(u32(c.stuff.x), c.home.y, wide));
    }
    if kind == CROSS { return facing(frame.own[3].xyz * R, c.uv, vec2f(CROSS_REACH), vec2f(0.)); }
    let show = frame.own[2].z;
    return facing(frame.own[1].xyz * R, c.uv, vec2f(PULSE_REACH * show), vec2f(0.));
}

// ---- the ball ---------------------------------------------------------------------------

// Uv of `out` on the face that looks along `main`; goes on beyond the face, so that the
// card reads how fast it changes across the whole of it.
fn face_uv(out: vec3f, main: vec3f, right: vec3f, down: vec3f) -> vec2f {
    let m = max(dot(out, main), .2);
    return atan(vec2f(dot(out, right), dot(out, down)) / m) * (2. / PI) + .5;
}

fn srgb(c: vec3f) -> vec3f {
    return select(1.055 * pow(c, vec3f(1. / 2.4)) - .055, c * 12.92, c <= vec3f(.0031308));
}

// The map under `out`: distance to the coast in pixels of the map (land positive), relief.
fn mapped(out: vec3f) -> vec2f {
    let x = vec3f(1, 0, 0);
    let y = vec3f(0, 1, 0);
    let z = vec3f(0, 0, 1);
    let c0 = picture(0u, face_uv(out, x, -z, -y)).rgb;
    let c1 = picture(1u, face_uv(out, -x, z, -y)).rgb;
    let c2 = picture(2u, face_uv(out, y, x, z)).rgb;
    let c3 = picture(3u, face_uv(out, -y, x, -z)).rgb;
    let c4 = picture(4u, face_uv(out, z, x, -y)).rgb;
    let c5 = picture(5u, face_uv(out, -z, -x, -y)).rgb;

    let a = abs(out);
    var c: vec3f;
    if a.x >= a.y && a.x >= a.z { c = select(c1, c0, out.x > 0.); }
    else if a.y >= a.z { c = select(c3, c2, out.y > 0.); }
    else { c = select(c5, c4, out.z > 0.); }
    let v = srgb(c);
    return vec2f((v.r - .5) * 2. * REACH, v.g - .5);
}

fn ball_colour(p: Point) -> vec3f {
    let out = normalize(p.at);
    let map = mapped(out);
    let wide = max(fwidth(map.x), .02);
    let land = smoothstep(-wide, wide, map.x);
    let day = globe_day(out);
    let sun = dot(out, frame.own[0].xyz);

    // The sea is a little lighter along its coasts.
    let shore = exp(min(map.x, 0.) / 5.) * (1. - land);
    let night_sea = vec3f(.0042, .0085, .021) + vec3f(.002, .0075, .014) * shore;
    let night_land = vec3f(.020, .027, .042) * (1. + 1.5 * map.y);
    let day_sea = vec3f(.010, .036, .092) + vec3f(.004, .016, .026) * shore;
    let day_land = vec3f(.062, .074, .076) * (1. + 1.4 * map.y);
    let night = mix(night_sea, night_land, land);
    var colour = mix(night, mix(day_sea, day_land, land), day * (.45 + .55 * saturate(sun * 1.6)));
    // Dusk: a warm seam where the sun stands at the horizon.
    colour += vec3f(.022, .012, .004) * exp(-square((sun - .02) / .05));

    // The air over the rim.
    let slant = 1. - saturate(dot(out, normalize(frame.at - p.at)));
    let air = mix(vec3f(.012, .034, .085), vec3f(.10, .27, .55), day);
    return colour + air * (pow(slant, 3.) + .35 * pow(slant, 12.));
}

fn surface(p: Point) -> Stuff {
    let black = vec3f(0.);
    return Stuff(black, 1., 0., ball_colour(p), p.normal);
}

// ---- what lies on the ball ----------------------------------------------------------------

// 1 where the ball turns its side to the eye, 0 behind the horizon.
fn front(out: vec3f) -> f32 {
    return smoothstep(.0, .36, dot(out, normalize(frame.at - out * R)));
}

fn line_sheet(p: Point) -> vec4f {
    let coast = p.stuff.z == COAST;
    let wide = mix(.8, 1.3, globe_close()) * select(.8, 1., coast);
    let far = abs(p.uv.x) * (mix(.8, 1.3, globe_close()) + 1.);
    let cover = saturate(wide * .5 + .5 - far);
    let out = normalize(p.at);
    let day = globe_day(out);
    let near = globe_close();
    let much = select(mix(.12, .26, near), mix(.36, .66, near) * mix(1., .8, day), coast) * front(out);
    let tint = mix(COAST_TINT, vec3f(.34, .44, .52), day);
    return vec4f(tint, 1.) * cover * much;
}

// Light is added (cover 0): where lights overlap, they are brighter.
fn town_sheet(p: Point) -> vec4f {
    let n = p.home.x;
    let size = town_size(n);
    let r = length(p.uv) * size * 5.;
    let out = p.tint.xyz;
    let core = exp(-square(r / size) * 1.6);
    let halo = exp(-r / (size * 1.5)) * mix(.04, .09, globe_close());
    // Few stations: a faint spark. Many: a bright one that spills.
    let power = (.34 + .21 * log2(1. + n)) * mix(.55, 1.2, globe_close());
    let edge = saturate((5. - length(p.uv) * 5.) * .8);
    let colour = mix(WARM, vec3f(1., .82, .56), core * saturate(log2(n) / 6.));
    return vec4f(colour * (core * 1.7 + halo) * power * edge * front(out), 0.);
}

// An area: a ring with a faint fill and a small diamond, cool where towns are warm.
fn area_sheet(p: Point) -> vec4f {
    let n = p.home.x;
    let size = area_size(n);
    let q = p.uv * (size + 4.);
    let r = length(q);
    let ring = saturate(1.2 - abs(r - size));
    let fill = saturate(size - r) * (.035 + .05 * r / size);
    let diamond = saturate(2.6 + .12 * size - (abs(q.x) + abs(q.y)));
    // Dashes: something is here, but not exactly where.
    let turn = atan2(q.y, q.x) / (2. * PI);
    let count = max(8., floor(size * .8));
    let dash = smoothstep(.0, .12, fract(turn * count) - .30) * smoothstep(.0, .12, .98 - fract(turn * count));
    let power = (.34 + .06 * log2(1. + n)) * mix(.5, 1., smoothstep(0., .6, globe_close()));
    let out = p.tint.xyz;
    let light = COOL * (ring * (.45 + .55 * dash) + fill + diamond * .9) * power;
    return vec4f(light * front(out), 0.);
}

fn name_sheet(p: Point) -> vec4f {
    let id = u32(p.stuff.w);
    let uv = p.uv * vec2f(.5, -.5) + .5;
    let cover = ink(id, uv, 0.);
    let shadow = ink(id, uv, .085);
    let area = p.home.z > .5;
    let colour = select(vec3f(.78, .80, .80), vec3f(.30, .66, .86), area);
    let show = p.home.w * front(p.tint.xyz);
    let under = max(shadow * .72, cover);
    return vec4f(colour * cover, under) * show;
}

fn cross_sheet(p: Point) -> vec4f {
    let q = abs(p.uv * CROSS_REACH);
    let along = max(q.x, q.y);
    let across = min(q.x, q.y);
    let tick = saturate(1.3 - across) * saturate(along - 9.) * saturate(18.5 - along);
    let shade = saturate(2.8 - across) * saturate(along - 8.) * saturate(19.5 - along);
    return vec4f(vec3f(.72, .76, .80) * tick * .85, max(tick * .85, shade * .4));
}

fn band(r: f32, at: f32, wide: f32) -> f32 { return saturate(wide + .5 - abs(r - at)); }

// Around the chosen place: a ring that breathes with the sound, and one that goes out with
// each beat. Nothing flashes: both only move and thin.
fn pulse_sheet(p: Point) -> vec4f {
    if frame.own[2].z < .5 { return vec4f(0.); }
    let n = frame.own[2].x;
    let base = select(town_size(n) * 2.2 + 5., area_size(n) + 5., frame.own[2].y > .5);
    let pulse = frame.own[1].w;
    let r = length(p.uv) * PULSE_REACH;
    let ring = band(r, base + 9. * pulse, 1. + pulse);
    let soft = exp(-square((r - base - 9. * pulse) / 9.)) * .22 * (.4 + pulse);
    let phase = frame.beat.y;
    let echo = band(r, base + 8. + 46. * phase, .7) * square(1. - phase) * .55;
    let warm = vec3f(1., .78, .48);
    let front_ = front(frame.own[1].xyz);
    return vec4f(warm * (ring * 1.25 + soft + echo) * front_, ring * .5 * front_);
}

fn sheet(p: Point) -> vec4f {
    let kind = p.stuff.z;
    let line = line_sheet(p);
    let town = town_sheet(p);
    let area = area_sheet(p);
    let name = name_sheet(p);
    if kind == COAST || kind == BORDER { return line; }
    if kind == TOWN { return town; }
    if kind == AREA { return area; }
    if kind == NAME { return name; }
    if kind == CROSS { return cross_sheet(p); }
    return pulse_sheet(p);
}

// ---- around it -------------------------------------------------------------------------

// A star in each of some cells of a grid on the sky; never smaller than a pixel.
fn stars_at(way: vec3f) -> vec3f {
    let a = abs(way);
    let m = max(a.x, max(a.y, a.z));
    let q = way / m;
    var uv = q.yz;
    var face = select(1., 0., way.x > 0.);
    if a.y == m { uv = q.xz; face = select(3., 2., way.y > 0.); }
    else if a.z == m { uv = q.xy; face = select(5., 4., way.z > 0.); }
    let cells = 150.;
    let cell = floor(uv * cells);
    let h = hash3(vec3f(cell, face * 17.));
    if h < .955 { return vec3f(0.); }
    let at = (cell + .2 + .6 * vec2f(hash3(vec3f(cell, face + 40.)), hash3(vec3f(cell.yx, face + 71.)))) / cells;
    let tall = length(vec3f(frame.see[0].y, frame.see[1].y, frame.see[2].y));
    let px = 2. * frame.size.w / tall;
    let far = length(uv - at) / (px * max(globe_px(), .6));
    let k = hash3(vec3f(cell.yx, face + 5.));
    let power = .05 + .55 * pow(k, 6.);
    let tint = mix(vec3f(.72, .82, 1.), vec3f(1., .88, .72), hash3(vec3f(cell, face + 9.)));
    return tint * power * exp(-far * far * .9);
}

fn sky(way: vec3f) -> vec3f {
    let along = dot(-frame.at, way);
    let near = frame.at + way * max(along, 0.);
    let height = length(near) / R - 1.;
    let out = normalize(near);
    let day = globe_day(out);
    let dusk = exp(-square((dot(out, frame.own[0].xyz) - .02) / .13));
    var air = mix(vec3f(.014, .04, .11), vec3f(.13, .36, .80), day) + vec3f(.07, .035, .008) * dusk;
    let thin = exp(-max(height, 0.) / .011) * .9 + exp(-max(height, 0.) / .045) * .16;
    let glow = air * thin * step(0., along);
    let black = vec3f(.0022, .003, .0075);
    return black + glow + stars_at(way) * saturate(height / .05);
}

fn glance(way: vec3f) -> vec3f { return vec3f(0.); }

fn spark(i: u32) -> Spark { return Spark(vec3f(0.), 0., vec3f(0.)); }
