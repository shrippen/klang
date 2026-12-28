// Fog lying on the water, before sunrise.
fn cloud(c: u32, at: vec3f) -> Puff {
    // Long flat banks that drift with the land.
    let q = vec3f(abeam(at.x) * 3. / PERIOD, (at.y - SEA) * .09, at.z * .024);
    let n = tufts(q).x * .7 + tufts(q * 3.).y * .3;
    let floor_ = saturate(1. - (at.y - SEA) / (clouds.body[min(c, 7u)].half.y * 2.));
    let dense = smoothstep(.5, .66, n) * floor_ * floor_ * soft_box(c, at, .25) * .12;
    return Puff(dense, vec3f(.3), vec3f(.62, .45, .56) * dense * .75);
}
