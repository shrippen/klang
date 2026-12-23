//! Flat outlines pushed out to solid bodies: a window frame, a car's side.

use glam::{Vec2, Vec3, vec2};

use crate::mesh::Mesh;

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
