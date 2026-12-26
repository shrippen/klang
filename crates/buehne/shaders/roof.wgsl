// The light on a roof's edge at a drop.

// How bright a house is `under` metres below its roof, `along` metres of its wall: washed
// by lamps under the edge every 3.2 m, whose pools widen and melt into one as they fall.
//
//   ─────────────── roof      the edge itself stays dim
//     ▒▓▒     ▒▓▒             brightest half a metre below
//    ▒▒▓▒▒   ▒▒▓▒▒
//   ░░▒▒▒░░░░░▒▒▒░░           gone after a few metres
fn crown(under: f32, along: f32) -> f32 {
    let down = max(under, 0.);
    let off = (fract(along / 3.2) - .5) * 3.2;
    let pool = .45 + .55 * exp(-off * off * 2.2 / (.4 + down));
    let fall = (.2 + .8 * smoothstep(0., .7, down)) * exp(-down * .8);
    return .8 * pool * fall;
}
