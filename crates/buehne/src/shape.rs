//! Flat outlines pushed out to solid bodies: a window frame, a car's side.

use glam::{Vec2, Vec3, vec2, vec3};

use crate::mesh::{Mesh, outside};

/// Twice the area; above 0 when the outline runs counter-clockwise.
fn area(outline: &[Vec2]) -> f32 {
    let next = outline.iter().cycle().skip(1);
    outline.iter().zip(next).map(|(a, b)| a.perp_dot(*b)).sum()
}

/// The outline's triangles, by cutting off one ear after another. Counter-clockwise.
fn triangles(outline: &[Vec2]) -> Vec<[usize; 3]> {
    let mut left: Vec<usize> = (0..outline.len()).collect();
    let mut out = Vec::new();
    while left.len() > 2 {
        let n = left.len();
        let ear = (0..n).find(|&i| {
            let [a, b, c] = [left[(i + n - 1) % n], left[i], left[(i + 1) % n]];
            let (pa, pb, pc) = (outline[a], outline[b], outline[c]);
            let inside = |p: Vec2| {
                (pb - pa).perp_dot(p - pa) >= 0.0
                    && (pc - pb).perp_dot(p - pb) >= 0.0
                    && (pa - pc).perp_dot(p - pc) >= 0.0
            };
            (pb - pa).perp_dot(pc - pb) > 0.0
                && !left
                    .iter()
                    .any(|&p| p != a && p != b && p != c && inside(outline[p]))
        });
        // A line folded onto itself has no ear left: nothing more to fill.
        let Some(i) = ear else { break };
        out.push([left[(i + n - 1) % n], left[i], left[(i + 1) % n]]);
        left.remove(i);
    }
    out
}

/// The outline (counter-clockwise, in x and y) as a body from z 0 to `deep`.
pub fn push(outline: &[Vec2], deep: f32) -> Mesh {
    debug_assert!(area(outline) > 0.0, "clockwise outline");
    let mut mesh = Mesh::default();
    for (z, normal) in [(deep, Vec3::Z), (0.0, Vec3::NEG_Z)] {
        let first = mesh.corners.len() as u32;
        for p in outline {
            mesh.corner(p.extend(z), normal, *p);
        }
        for [a, b, c] in triangles(outline) {
            let [a, b, c] = [a, b, c].map(|i| first + i as u32);
            mesh.order
                .extend(if normal.z > 0.0 { [a, b, c] } else { [a, c, b] });
        }
    }
    walls(&mut mesh, outline, deep);
    mesh
}

/// What lies between two outlines of the same number of points (the inner one a hole), as a
/// body from z 0 to `deep`: a frame.
pub fn frame(outer: &[Vec2], inner: &[Vec2], deep: f32) -> Mesh {
    debug_assert_eq!(outer.len(), inner.len());
    let mut mesh = Mesh::default();
    let n = outer.len();
    for i in 0..n {
        let j = (i + 1) % n;
        let [a, b, c, d] = [outer[i], outer[j], inner[j], inner[i]];
        mesh.face([
            a.extend(deep),
            b.extend(deep),
            c.extend(deep),
            d.extend(deep),
        ]);
        mesh.face([b.extend(0.0), a.extend(0.0), d.extend(0.0), c.extend(0.0)]);
    }
    walls(&mut mesh, outer, deep);
    let hole: Vec<Vec2> = inner.iter().rev().copied().collect();
    walls(&mut mesh, &hole, deep);
    // Measured along the wall, so grain and tiles do not turn at the frame's corners.
    for corner in &mut mesh.corners {
        if corner.normal.z.abs() > 0.5 {
            corner.uv = vec2(corner.at.x, corner.at.y);
        }
    }
    mesh
}

fn walls(mesh: &mut Mesh, outline: &[Vec2], deep: f32) {
    for (i, a) in outline.iter().enumerate() {
        let b = outline[(i + 1) % outline.len()];
        mesh.face([a.extend(0.0), b.extend(0.0), b.extend(deep), a.extend(deep)]);
    }
}

/// The line with its inner corners rounded: each by an arc of `steps` pieces that begins
/// `soft` before it, or halfway to the next corner where that is nearer.
pub fn rounded(line: &[Vec2], soft: f32, steps: u32) -> Vec<Vec2> {
    let mut out = vec![line[0]];
    for three in line.windows(3) {
        let [a, b, c] = [three[0], three[1], three[2]];
        let towards = |to: Vec2| b + (to - b).clamp_length_max(soft.min(b.distance(to) * 0.5));
        let (from, to) = (towards(a), towards(c));
        out.extend((0..=steps).map(|i| {
            let t = i as f32 / steps as f32;
            from.lerp(b, t).lerp(b.lerp(to, t), t)
        }));
    }
    out.extend(line.last());
    out.dedup_by(|a, b| a.distance(*b) < 1e-5);
    out
}

/// `rounded` for a closed outline: every corner is.
pub fn softened(outline: &[Vec2], soft: f32, steps: u32) -> Vec<Vec2> {
    let (first, last) = (outline[0], outline[outline.len() - 1]);
    let mut line = vec![last];
    line.extend(outline);
    line.push(first);
    let mut round = rounded(&line, soft, steps);
    round.pop();
    round.remove(0);
    round
}

/// The surface a profile leaves on its way. `ends`, where the way begins and where it stops:
/// a point of the profile put there, and the same as a direction.
fn drawn(mesh: &mut Mesh, profile: &[Vec2], ends: [&dyn Fn(Vec2) -> [Vec3; 2]; 2]) {
    for (i, piece) in profile.windows(2).enumerate() {
        let normals = outside(profile, i);
        let first = mesh.corners.len() as u32;
        for end in ends {
            for (p, normal) in piece.iter().zip(normals) {
                let ([at, _], [_, normal]) = (end(*p), end(normal));
                mesh.corner(at, normal, *p);
            }
        }
        mesh.order
            .extend([0, 2, 3, 0, 3, 1].map(|step| first + step));
    }
}

/// A moulding around `outline` (counter-clockwise, in x and y). `profile`: metres outwards
/// from the outline and height in z, from its outer foot over the top to the inner one. Its
/// `uv`: 1 where a side runs up more than across, 0 else; and the metres outwards.
pub fn moulding(outline: &[Vec2], profile: &[Vec2]) -> Mesh {
    /// Sides that meet at less than about 30 degrees are one round.
    const ROUND: f32 = 0.86;
    debug_assert!(area(outline) > 0.0, "clockwise outline");
    let mut mesh = Mesh::default();
    let n = outline.len();
    let along = |i: usize| (outline[(i + 1) % n] - outline[i % n]).normalize();
    let out = |i: usize| -along(i).perp();
    // Where two sides meet, both are cut at half the angle.
    let mitre = |i: usize| {
        let (a, b) = (out(i + n - 1), out(i));
        (a + b) / (1.0 + a.dot(b))
    };
    let facing = |i: usize, side: Vec2| {
        let (a, b) = (out(i + n - 1), out(i));
        if a.dot(b) > ROUND {
            (a + b).normalize()
        } else {
            side
        }
    };
    for i in 0..n {
        let j = (i + 1) % n;
        let end = |k: usize| {
            let (at, cut, facing) = (outline[k], mitre(k), facing(k, out(i)));
            move |p: Vec2| [(at + cut * p.x).extend(p.y), (facing * p.x).extend(p.y)]
        };
        let (begin, stop) = (end(i), end(j));
        let first = mesh.corners.len();
        drawn(&mut mesh, profile, [&begin, &stop]);
        let up = along(i).y.abs() > along(i).x.abs();
        for corner in &mut mesh.corners[first..] {
            corner.uv.x = f32::from(u8::from(up));
        }
    }
    mesh
}

/// A straight moulding along x, `long` metres, open at its ends. `profile`: how far it
/// stands out (z) and its height (y), from bottom to top.
pub fn rail(profile: &[Vec2], long: f32) -> Mesh {
    let mut mesh = Mesh::default();
    let begin = |p: Vec2| [vec3(-long / 2.0, p.y, p.x), vec3(0.0, p.y, p.x)];
    let end = |p: Vec2| [vec3(long / 2.0, p.y, p.x), vec3(0.0, p.y, p.x)];
    drawn(&mut mesh, profile, [&begin, &end]);
    mesh
}

/// A rectangle around the origin with two opposite corners cut by `cut`: Kante's shape.
pub fn cut_corner(wide: f32, high: f32, cut: f32) -> Vec<Vec2> {
    let (x, y) = (wide / 2.0, high / 2.0);
    vec![
        vec2(-x + cut, -y),
        vec2(x, -y),
        vec2(x, y - cut),
        vec2(x - cut, y),
        vec2(-x, y),
        vec2(-x, -y + cut),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The sum of what each face encloses with the origin: right only for a closed body.
    fn volume(mesh: &Mesh) -> f32 {
        mesh.order
            .as_chunks::<3>()
            .0
            .iter()
            .map(|f| {
                let [a, b, c] = [0, 1, 2].map(|i| mesh.corners[f[i] as usize].at);
                a.dot(b.cross(c)) / 6.0
            })
            .sum()
    }

    /// Every face is wound to the side its normals look to: else the card leaves it out.
    fn sides_agree(mesh: &Mesh) {
        for f in mesh.order.as_chunks::<3>().0 {
            let [a, b, c] = [0, 1, 2].map(|i| mesh.corners[f[i] as usize]);
            let across = (b.at - a.at).cross(c.at - a.at);
            assert!(across.dot(a.normal) >= 0.0, "inside out at {}", a.at);
        }
    }

    #[test]
    fn a_moulding_shows_its_front_and_keeps_its_width_around_corners() {
        let profile = [
            vec2(0.2, 0.0),
            vec2(0.2, 0.1),
            vec2(0.0, 0.1),
            vec2(0.0, 0.0),
        ];
        let around = moulding(&cut_corner(2.0, 1.0, 0.3), &profile);
        sides_agree(&around);

        let along = rail(&profile, 3.0);
        assert!(along.corners.iter().all(|c| c.at.x.abs() == 1.5));
        assert!(around.corners.iter().all(|c| c.at.x.abs() < 1.2 + 1e-4));
    }

    #[test]
    fn a_rounded_line_keeps_its_ends_and_has_no_sharp_corner() {
        let line = [vec2(0.0, 0.0), vec2(1.0, 0.0), vec2(1.0, 1.0)];
        let soft = rounded(&line, 0.2, 4);
        assert_eq!((soft[0], soft.last()), (line[0], line.last()));
        for three in soft.windows(3) {
            let turn = (three[1] - three[0]).angle_to(three[2] - three[1]);
            assert!(turn.abs() < 0.7, "{turn} at {}", three[1]);
        }
    }

    #[test]
    fn a_pushed_outline_has_its_volume() {
        // An L: 3 squares of 1 by 1.
        let l = [
            (0.0, 0.0),
            (2.0, 0.0),
            (2.0, 1.0),
            (1.0, 1.0),
            (1.0, 2.0),
            (0.0, 2.0),
        ];
        let l: Vec<Vec2> = l.map(|(x, y)| vec2(x, y)).into();
        assert!((volume(&push(&l, 0.5)) - 1.5).abs() < 1e-4);
    }

    #[test]
    fn a_frame_is_the_outside_less_the_hole() {
        let (outer, inner) = (cut_corner(4.0, 2.0, 0.0), cut_corner(3.0, 1.0, 0.0));
        assert!((volume(&frame(&outer, &inner, 1.0)) - 5.0).abs() < 1e-4);
    }
}
