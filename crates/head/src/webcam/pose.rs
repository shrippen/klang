//! How a face stands before the camera, from its points in the picture.
//!
//! ```text
//!  points (pixels, depth) ─▶ the turn that lays the canonical face on them best (Horn 1987)
//!                         ─▶ and the way the camera looks at a face beside its axis
//! ```

use super::shape::FACE;
use crate::turn::{Turn, Vector, dot};

/// The picture's width as a webcam sees it, in radians: from about 60° to 80°. Off by 10°, a
/// head 10 cm aside is taken to be turned by 1° too much or too little.
const VIEW: f32 = 1.2;
/// Rounds of the power iteration; the turn stands to 0.01° after about ten.
const ROUNDS: usize = 40;

/// A point in the picture's pixels, +x right, +y down, and its depth on the same scale, less
/// is nearer.
pub(super) type Point = [f32; 3];

/// How a face stands: its turn, and where the camera is from it.
#[derive(Debug, PartialEq)]
pub(super) struct Pose {
    pub(super) turn: Turn,
    /// The direction from the face to the camera, in the camera's axes.
    pub(super) toward: Vector,
}

/// The pose of the face whose 478 `points` were found in a picture `width` × `height`: it
/// takes the head's directions to those of the camera, whose +y looks back from the face to
/// the camera, so a face that looks into the camera is not turned.
pub(super) fn of(points: &[Point], width: usize, height: usize) -> Option<Pose> {
    let centre = [width as f32 / 2.0, height as f32 / 2.0];
    // The camera's axes as the head's: its right is the picture's left.
    let seen = |point: &Point| [centre[0] - point[0], -point[2], centre[1] - point[1]];
    let pairs: Vec<(f32, Vector, Vector)> = FACE
        .iter()
        .map(|(index, weight, place)| Some((*weight, *place, seen(points.get(*index)?))))
        .collect::<Option<_>>()?;

    let mean = |of: fn(&(f32, Vector, Vector)) -> Vector| {
        let whole: f32 = pairs.iter().map(|pair| pair.0).sum();
        let mut mean = [0.0; 3];
        for pair in &pairs {
            let part = of(pair);
            (0..3).for_each(|axis| mean[axis] += pair.0 * part[axis] / whole);
        }
        mean
    };
    let (model, face) = (mean(|pair| pair.1), mean(|pair| pair.2));

    let mut spread = [[0.0; 3]; 3];
    for (weight, place, seen) in &pairs {
        for (row, line) in spread.iter_mut().enumerate() {
            for (column, sum) in line.iter_mut().enumerate() {
                *sum += weight * (place[row] - model[row]) * (seen[column] - face[column]);
            }
        }
    }
    let facing = fit(spread);

    // The points tell how the face looks from where the camera is: seen from the side, a
    // face that looks past the camera seems to look at it.
    let distance = width as f32 / 2.0 / (VIEW / 2.0).tan();
    let to_camera = [-face[0], distance, -face[2]];
    let length = dot(to_camera, to_camera).sqrt();
    Some(Pose {
        turn: Turn::between([0.0, 1.0, 0.0], to_camera).after(facing),
        toward: to_camera.map(|part| part / length),
    })
}

/// The turn that lays the first points on the second best, from the sums of their products:
/// the largest eigenvector of Horn's matrix.
fn fit([x, y, z]: [[f32; 3]; 3]) -> Turn {
    let matrix = [
        [x[0] + y[1] + z[2], y[2] - z[1], z[0] - x[2], x[1] - y[0]],
        [y[2] - z[1], x[0] - y[1] - z[2], x[1] + y[0], z[0] + x[2]],
        [z[0] - x[2], x[1] + y[0], y[1] - x[0] - z[2], y[2] + z[1]],
        [x[1] - y[0], z[0] + x[2], y[2] + z[1], z[2] - x[0] - y[1]],
    ];
    // Shifted, so the largest eigenvalue is the largest in size too.
    let shift = matrix
        .iter()
        .map(|row| row.iter().map(|part| part.abs()).sum())
        .fold(0.0f32, f32::max);

    let mut best = [1.0, 0.01, 0.01, 0.01];
    for _ in 0..ROUNDS {
        let next: [f32; 4] = std::array::from_fn(|row| {
            let [a, b, c, d] = matrix[row];
            dot([a, b, c], [best[0], best[1], best[2]]) + d * best[3] + shift * best[row]
        });
        let length = next.iter().map(|part| part * part).sum::<f32>().sqrt();
        if length <= f32::EPSILON {
            return Turn::NONE;
        }
        best = next.map(|part| part / length);
    }
    let [w, x, y, z] = best;
    Turn::of(w, x, y, z)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::turn::tests::{degrees, near, turned};

    const WIDTH: usize = 640;
    const HEIGHT: usize = 480;
    /// Pixels a centimetre of the face takes.
    const SCALE: f32 = 12.0;

    /// The points of a face turned so, as the model finds them, its middle at `at`.
    fn face(turn: Turn, at: [f32; 2]) -> Vec<Point> {
        let mut points = vec![[0.0; 3]; 478];
        for (index, _, place) in FACE {
            let [x, y, z] = turn.apply(place).map(|part| part * SCALE);
            points[index] = [at[0] - x, at[1] - z, -y];
        }
        points
    }

    #[test]
    fn a_turned_face_is_read_as_turned() {
        for [yaw, pitch, roll] in [
            [0.0, 0.0, 0.0],
            [35.0, 0.0, 0.0],
            [-50.0, 20.0, 5.0],
            [10.0, -30.0, -40.0],
        ] {
            // The middle of the picture, less what the face's own middle lies off it.
            let points = face(turned(yaw, pitch, roll), [320.0, 240.0]);
            let read = degrees(of(&points, WIDTH, HEIGHT).unwrap().turn.head());
            assert!(
                near(read, [yaw, pitch, roll], 8.0),
                "{yaw} {pitch} {roll} read as {read:?}"
            );
        }
    }

    /// The points alone, without where the face stands.
    #[test]
    fn the_fit_is_exact() {
        let turn = turned(-50.0, 20.0, 5.0);
        let mut spread = [[0.0; 3]; 3];
        for (_, _, place) in FACE {
            let seen = turn.apply(place);
            for (row, line) in spread.iter_mut().enumerate() {
                for (column, sum) in line.iter_mut().enumerate() {
                    *sum += place[row] * seen[column];
                }
            }
        }
        let read = degrees(fit(spread).head());
        assert!(near(read, [-50.0, 20.0, 5.0], 0.1), "{read:?}");
    }

    /// At the picture's right edge, seen straight from the front: the head is turned to
    /// the camera, to its own right.
    #[test]
    fn a_face_beside_the_axis_that_looks_at_the_camera_is_turned_to_it() {
        let points = face(Turn::NONE, [WIDTH as f32, 240.0]);
        let [yaw, ..] = degrees(of(&points, WIDTH, HEIGHT).unwrap().turn.head());
        let half = (VIEW / 2.0).to_degrees();
        assert!((yaw - half).abs() < 2.0, "{yaw}° of {half}°");
    }

    #[test]
    fn too_few_points_are_no_face() {
        assert_eq!(of(&[[0.0; 3]; 10], WIDTH, HEIGHT), None);
    }

    /// A camera 40° aside and 20° above, the head in the middle of the picture: from the front
    /// kept there, a head that only turns reads as turned, hardly raised or tilted.
    #[test]
    fn a_camera_well_aside_reads_a_turn_as_yaw() {
        let camera = turned(0.0, -20.0, 0.0).after(turned(40.0, 0.0, 0.0));
        let read = |turn| of(&face(turn, [320.0, 240.0]), WIDTH, HEIGHT).unwrap().turn;
        let front = read(camera);
        for yaw in [-20.0, 20.0, 30.0] {
            let seen = read(camera.after(turned(yaw, 0.0, 0.0)));
            let got = degrees(front.undone().after(seen).head());
            assert!(near(got, [yaw, 0.0, 0.0], 6.0), "{yaw}°: {got:?}");
        }
    }
}
