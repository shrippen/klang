// A thunderstorm over hills: lumpy cloud banks, the moon behind them, lightning within.
fn sky(way: vec3f) -> vec3f {
    let moon = max(dot(way, frame.sun), 0.);
    let stars = step(.9975, hash3(floor(way * 260.))) * saturate(way.y * 6.) * .5;
    return gradient(way) + vec3f(.5, .6, .8) * (pow(moon, 2600.) * 3. + pow(moon, 60.) * .08) + stars;
}

fn cloud(c: u32, at: vec3f) -> Puff {
    let q = inside(c, at);
    let h = q.y * .5 + .5;
    let wind = vec3f(frame.own[2].x * (1. + f32(c) * .6), 0., 0.);
    let p = at + wind + vec3f(f32(c) * 7.3, 0., 0.);
    let big = tufts(p * .075);
    let small = tufts((p + wind * .5 + big.zww) * .27);
    // Flat below, heaped above.
    let form = smoothstep(0., .18, h) * (1. - h * h * h) * soft_box(c, at, .3);
    let lumps = big.x * .75 + small.x * .25 - (1. - small.y) * .12;
    let dense = saturate((lumps - .62 + .2 * form + .06 * frame.own[2].y) * 5.) * smoothstep(0., .25, form);
    return Puff(dense * 2.2, vec3f(.62, .67, .8), vec3f(0.));
}
