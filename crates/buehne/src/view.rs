//! Where a picture is seen from. A window has one view, a headset two: each its own place,
//! direction and lens, all in metres. +x is ahead along the track, +y up, -z out of the window.

use glam::{Mat4, Quat, Vec2, Vec3};

use crate::pick::Ray;

/// Nothing nearer is drawn.
pub const NEAR: f32 = 0.05;
/// Nothing farther is drawn; the sky lies behind it.
pub const FAR: f32 = 900.0;

/// How far a lens sees to each side: tangents of the angles, left and down negative. A
/// headset's lenses are not symmetric (OpenXR's `XrFovf`, there as angles).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lens {
    pub left: f32,
    pub right: f32,
    pub up: f32,
    pub down: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct View {
    pub at: Vec3,
    pub turned: Quat,
    pub lens: Lens,
}

impl Lens {
    /// A camera's: `height` radians from top to bottom, `aspect` width by height.
    pub fn even(height: f32, aspect: f32) -> Self {
        let up = (height * 0.5).tan();
        Self {
            left: -up * aspect,
            right: up * aspect,
            up,
            down: -up,
        }
    }

    /// This lens seeing `angle` radians more to every side.
    pub(crate) fn wider(&self, angle: f32) -> Self {
        /// Radians from the middle: beyond, a tangent says nothing any more.
        const MOST: f32 = 1.5;
        let more = |side: f32, by: f32| (side.atan() + by).clamp(-MOST, MOST).tan();
        Self {
            left: more(self.left, -angle),
            right: more(self.right, angle),
            up: more(self.up, angle),
            down: more(self.down, -angle),
        }
    }

    /// Depth 0 at `NEAR`, 1 at `FAR`.
    fn matrix(&self) -> Mat4 {
        let (wide, high) = (self.right - self.left, self.up - self.down);
        let deep = FAR / (NEAR - FAR);
        Mat4::from_cols_array(&[
            2.0 / wide,
            0.0,
            0.0,
            0.0,
            0.0,
            2.0 / high,
            0.0,
            0.0,
            (self.right + self.left) / wide,
            (self.up + self.down) / high,
            deep,
            -1.0,
            0.0,
            0.0,
            deep * NEAR,
            0.0,
        ])
    }
}

impl View {
    pub fn matrix(&self) -> Mat4 {
        self.lens.matrix() * Mat4::from_rotation_translation(self.turned, self.at).inverse()
    }

    /// The ray from the eye through a point of the picture: 0..1 per axis, (0, 0) top left.
    pub fn ray(&self, point: Vec2) -> Ray {
        let Lens {
            left,
            right,
            up,
            down,
        } = self.lens;

        // One metre ahead, where the lens' tangents are lengths.
        let through = Vec3::new(
            left + (right - left) * point.x,
            up + (down - up) * point.y,
            -1.0,
        );
        Ray::new(self.at, self.turned * through)
    }

    /// `head`, told as seen from here, in the scene: a headset's eyes on a seat that glides.
    /// The lens stays the head's.
    pub fn carry(&self, head: &View) -> View {
        View {
            at: self.at + self.turned * head.at,
            turned: self.turned * head.turned,
            lens: head.lens,
        }
    }

    /// The two views of a head here, `apart` metres between the eyes.
    pub fn pair(&self, apart: f32) -> [View; 2] {
        [-0.5, 0.5].map(|side| View {
            at: self.at + self.turned * Vec3::X * (side * apart),
            ..*self
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_even_lens_is_a_camera() {
        let ours = Lens::even(0.9, 1.6).matrix();
        let known = Mat4::perspective_rh(0.9, 1.6, NEAR, FAR);
        assert!(ours.abs_diff_eq(known, 1e-4), "{ours} {known}");
    }

    #[test]
    fn a_near_thing_lies_farther_right_for_the_left_eye() {
        let head = View {
            at: Vec3::ZERO,
            turned: Quat::IDENTITY,
            lens: Lens::even(1.0, 1.0),
        };
        let [left, right] = head.pair(0.064);
        let seen = |v: &View| v.matrix().project_point3(Vec3::new(0.0, 0.0, -1.0)).x;
        assert!(seen(&left) > 0.0 && seen(&right) < 0.0);
    }
}
