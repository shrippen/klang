//! A rotation, as a unit quaternion: turns can be undone and put one after the other
//! without the angles getting in each other's way.

use klang_dsp::Head;

pub(crate) type Vector = [f32; 3];

/// How a head stands in the frame of its source: it takes a direction of the head (+x its
/// right, +y ahead, +z up) to one of the source.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Turn {
    w: f32,
    v: Vector,
}

impl Turn {
    pub const NONE: Turn = Turn {
        w: 1.0,
        v: [0.0; 3],
    };

    /// From any quaternion but zero, which is no turn.
    pub fn of(w: f32, x: f32, y: f32, z: f32) -> Turn {
        let length = (w * w + x * x + y * y + z * z).sqrt();
        if !(length.is_finite() && length > f32::EPSILON) {
            return Turn::NONE;
        }
        Turn {
            w: w / length,
            v: [x / length, y / length, z / length],
        }
    }

    /// A head turned by these angles: what [`Turn::head`] reads back.
    pub fn of_head(head: Head) -> Turn {
        // Yaw to the right is a turn about -z, pitch up about +x, roll to the right about +y.
        let about = |axis: Vector, angle: f32| {
            let (sin, cos) = (angle / 2.0).sin_cos();
            Turn::of(cos, axis[0] * sin, axis[1] * sin, axis[2] * sin)
        };
        about([0.0, 0.0, -1.0], head.yaw)
            .after(about([1.0, 0.0, 0.0], head.pitch))
            .after(about([0.0, 1.0, 0.0], head.roll))
    }

    /// The quaternion [w, x, y, z], for keeping a front; [`Turn::of`] reads it back.
    pub fn parts(self) -> [f32; 4] {
        let [x, y, z] = self.v;
        [self.w, x, y, z]
    }

    /// Where the camera stands as seen from a head turned like this front, which sees it in
    /// the direction `toward` (source's frame): yaw to the right, pitch up, no roll.
    ///
    /// ```text
    ///            front (screen)
    ///   camera ↖   ↑
    ///            \  |   yaw < 0: the camera stands left of the middle
    ///             (head)
    /// ```
    pub fn camera_at(self, toward: [f32; 3]) -> Head {
        let [x, y, z] = self.undone().apply(toward);
        let length = (x * x + y * y + z * z).sqrt().max(f32::EPSILON);
        Head {
            yaw: x.atan2(y),
            pitch: (z / length).clamp(-1.0, 1.0).asin(),
            roll: 0.0,
        }
    }

    /// The shortest turn that takes the direction `from` to `to`.
    pub(crate) fn between(from: Vector, to: Vector) -> Turn {
        let [x, y, z] = cross(from, to);
        let w = (dot(from, from) * dot(to, to)).sqrt() + dot(from, to);
        Turn::of(w, x, y, z)
    }

    /// First `other`, then this.
    pub(crate) fn after(self, other: Turn) -> Turn {
        let [x, y, z] = cross(self.v, other.v);
        let [ax, ay, az] = self.v;
        let [bx, by, bz] = other.v;
        Turn::of(
            self.w * other.w - dot(self.v, other.v),
            self.w * bx + other.w * ax + x,
            self.w * by + other.w * ay + y,
            self.w * bz + other.w * az + z,
        )
    }

    pub(crate) fn undone(self) -> Turn {
        Turn {
            w: self.w,
            v: self.v.map(|part| -part),
        }
    }

    pub(crate) fn apply(self, direction: Vector) -> Vector {
        let twice = cross(self.v, direction).map(|part| part * 2.0);
        let side = cross(self.v, twice);
        std::array::from_fn(|axis| direction[axis] + self.w * twice[axis] + side[axis])
    }

    /// The same as the angles of a head.
    pub(crate) fn head(self) -> Head {
        let [x, y, z] = self.apply([0.0, 1.0, 0.0]);
        let right = self.apply([1.0, 0.0, 0.0]);
        let up = self.apply([0.0, 0.0, 1.0]);
        Head {
            yaw: x.atan2(y),
            pitch: z.clamp(-1.0, 1.0).asin(),
            roll: (-right[2]).atan2(up[2]),
        }
    }
}

pub(crate) fn dot(a: Vector, b: Vector) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: Vector, b: Vector) -> Vector {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// The turn of a head with these angles in degrees.
    pub(crate) fn turned(yaw: f32, pitch: f32, roll: f32) -> Turn {
        let [yaw, pitch, roll] = [yaw, pitch, roll].map(f32::to_radians);
        Turn::of_head(Head { yaw, pitch, roll })
    }

    pub(crate) fn degrees(head: Head) -> [f32; 3] {
        [head.yaw, head.pitch, head.roll].map(f32::to_degrees)
    }

    pub(crate) fn near(a: [f32; 3], b: [f32; 3], within: f32) -> bool {
        a.iter().zip(b).all(|(a, b)| (a - b).abs() < within)
    }

    #[test]
    fn a_turn_has_the_angles_it_was_made_of() {
        for angles in [[30.0, -20.0, 10.0], [-120.0, 40.0, -15.0], [0.0; 3]] {
            let [yaw, pitch, roll] = angles;
            let read = degrees(turned(yaw, pitch, roll).head());
            assert!(near(read, angles, 0.01), "{angles:?} read as {read:?}");
        }
    }

    /// What the engine makes of the angles is the turn they came from.
    #[test]
    fn a_heads_axes_are_the_turns() {
        let turn = turned(40.0, 25.0, -30.0);
        let [right, ahead, up] = turn.head().axes().map(|axis| [axis.x, axis.y, axis.z]);
        assert!(near(right, turn.apply([1.0, 0.0, 0.0]), 1e-4));
        assert!(near(ahead, turn.apply([0.0, 1.0, 0.0]), 1e-4));
        assert!(near(up, turn.apply([0.0, 0.0, 1.0]), 1e-4));
    }

    #[test]
    fn a_turn_undone_is_none() {
        let turn = turned(40.0, 25.0, -30.0);
        let back = degrees(turn.undone().after(turn).head());
        assert!(near(back, [0.0; 3], 0.05), "{back:?}");
    }

    #[test]
    fn between_two_directions_lies_the_shortest_turn() {
        let to = [0.6, 0.8, 0.0];
        let turn = Turn::between([0.0, 2.0, 0.0], to);
        assert!(near(turn.apply([0.0, 1.0, 0.0]), to, 1e-5));
        assert_eq!(Turn::of(0.0, 0.0, 0.0, 0.0), Turn::NONE);
    }

    /// A camera 40° left and 20° above the middle of the screen.
    fn aside() -> Turn {
        turned(0.0, -20.0, 0.0).after(turned(40.0, 0.0, 0.0))
    }

    #[test]
    fn the_camera_is_said_to_stand_where_it_does() {
        // The room's way to the camera, as the camera's frame sees it: straight ahead.
        let place = degrees(aside().camera_at([0.0, 1.0, 0.0]));
        assert!(near(place, [-40.0, 20.0, 0.0], 0.5), "{place:?}");
        let mirrored = turned(-12.0, 0.0, 0.0).camera_at([0.0, 1.0, 0.0]);
        assert!(
            near(degrees(mirrored), [12.0, 0.0, 0.0], 0.1),
            "right of the middle"
        );
    }

    /// However the camera stands, a head turned about its own upright reads as pure yaw.
    #[test]
    fn a_turn_before_a_camera_aside_is_pure_yaw() {
        for yaw in [-35.0, 10.0, 45.0] {
            let seen = aside().after(turned(yaw, 0.0, 0.0));
            let read = degrees(aside().undone().after(seen).head());
            assert!(near(read, [yaw, 0.0, 0.0], 0.05), "{yaw}°: {read:?}");
        }
    }
}
